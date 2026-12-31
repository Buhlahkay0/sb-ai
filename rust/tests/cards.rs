//! One test for each card's ability, using the numbers from the card's text
mod common;

use std::collections::HashSet;
use std::fs;

use serde_json::Value;

use common::*;
use stormbound::actions::Action;
use stormbound::belief::determinize;
use stormbound::cards::{Card, CardType, UnitType};
use stormbound::draw::{DeckCard, next_weight, setup_deck};
use stormbound::effects::{Tile, all_tiles, bordering_tiles, spawn_unit, surrounding_tiles};
use stormbound::frontline::frontline;
use stormbound::ismcts::{Budget, IsmctsAgent};
use stormbound::rng::Rng;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::{GameState, PastMove, Unit};

/// Pairs each level with its number, like (3, 6) for the third number being 6
fn levels(numbers: [i32; 5]) -> impl Iterator<Item = (usize, i32)> {
    (1..=5).zip(numbers)
}

fn can_target(state: &GameState, cards: &[Card], tile: Tile) -> bool {
    legal_actions(state, cards).contains(&Action::Play { card: 0, tile: Some(tile) })
}

/// Player 0 starts a turn with the card at (2, 1), so it attacks anything at (1, 1)
fn attack_with(
    name: &str,
    level: usize,
    strength: i32,
    others: &[(usize, usize, i32, i32, i32)],
) -> (GameState, Vec<Card>) {
    let mut units = vec![(0, 0, 2, 1, strength)];
    units.extend(others);
    let (mut state, cards) = board(name, level, 0, &units);
    start_turn_of(&mut state, &cards, 0);
    (state, cards)
}

/// How much damage the card does when it walks into the enemy base with 3 strength
fn base_damage_from(name: &str, level: usize) -> i32 {
    let (mut state, cards) = board(name, level, 0, &[(0, 0, 0, 1, 3)]);
    let health = state.players[1].base_health;
    start_turn_of(&mut state, &cards, 0);
    health - state.players[1].base_health
}

fn tiles_where(state: &GameState, wanted: fn(Unit) -> bool) -> Vec<Tile> {
    all_tiles().into_iter().filter(|&(row, col)| state.board.get(row, col).is_some_and(wanted)).collect()
}

fn frozen(state: &GameState) -> Vec<Tile> {
    tiles_where(state, |unit| unit.frozen)
}

fn poisoned(state: &GameState) -> Vec<Tile> {
    tiles_where(state, |unit| unit.poisoned)
}

fn confused(state: &GameState) -> Vec<Tile> {
    tiles_where(state, |unit| unit.confused)
}

#[test]
fn acid_greenhorns() {
    for (level, count) in levels([2, 3, 4, 5, 6]) {
        let mut units: Vec<_> = [(3, 0), (3, 1), (3, 2), (4, 0)].map(|(row, col)| (0, PLAIN, row, col, 5)).to_vec();
        units.extend([(1, FORT, 4, 2, 5), (0, PLAIN, 4, 3, 5), (1, PLAIN, 0, 0, 5)]);
        let (mut state, cards) = board("acid_greenhorns", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        let poisoned = poisoned(&state);
        assert_eq!(poisoned.len() as i32, 1 + count.min(4));
        assert!(poisoned.contains(&(4, 1)));
        assert!(!poisoned.contains(&(4, 2)) && !poisoned.contains(&(4, 3)) && !poisoned.contains(&(0, 0)));
    }
}

#[test]
fn aged_duskbringers() {
    for (level, strength) in levels([5, 6, 7, 9, 10]) {
        let (mut state, cards) = board("aged_duskbringers", level, 0, &[(0, 0, 3, 1, 10), (0, PLAIN, 4, 0, 1)]);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strengths(&state, &[(3, 1), (4, 0)]), [5, 1 + strength]);
    }
}

#[test]
fn amberhides() {
    for (level, drained) in levels([4, 5, 6, 7, 8]) {
        let units = [(0, PLAIN, 4, 0, 10), (1, PLAIN, 4, 2, 9), (0, PLAIN, 3, 0, 30), (0, PLAIN, 4, 3, 40)];
        let (mut state, cards) = board("amberhides", level, 0, &units);
        for tile in [(4, 0), (4, 2), (4, 3)] {
            state.board.unit_mut(tile.0, tile.1).poisoned = true;
        }
        state.board.unit_mut(4, 2).strength = 11;
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 0), (3, 0), (4, 3)]), [10, 30, 40]);
        // It walks into the enemy it just drained, because that's beside it
        let left = 11 - drained;
        assert_eq!(strength_at(&state, 4, 2), cards[0].strength + drained - left);
    }
}

#[test]
fn angelic_tikas() {
    for level in 1..=5 {
        // Teleports one tile and then takes its normal step
        let (mut state, cards) = board("angelic_tikas", level, 0, &[(0, 0, 3, 1, 3), (1, PLAIN, 3, 2, 5)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((strength_at(&state, 1, 1), confused(&state)), (3, vec![(3, 2)]));

        let (mut state, cards) = board("angelic_tikas", level, 0, &[(0, 0, 3, 1, 3), (1, FORT, 3, 2, 5)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((strength_at(&state, 2, 1), confused(&state)), (3, vec![]));

        // The tile in front is taken, so there's no teleport
        let (mut state, cards) = board("angelic_tikas", level, 0, &[(0, 0, 3, 1, 3), (1, PLAIN, 2, 1, 1)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 2, 1), 2);

        let (mut state, cards) = board("angelic_tikas", level, 0, &[(1, PLAIN, 4, 2, 9)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!((strength_at(&state, 2, 1), confused(&state)), (cards[0].strength, vec![(4, 2)]));
    }
}

#[test]
fn archdruid_earyn() {
    for (level, most) in levels([2, 2, 3, 3, 3]) {
        // How many times Earyn casts Execution when it has this cost
        let casts = |cost: i32| {
            let (mut state, mut cards) = board("archdruid_earyn", level, 0, &[(1, PLAIN, 0, 1, 50)]);
            cards[EXECUTION].cost = cost;
            state.players[0].hand = vec![0, EXECUTION, EXECUTION, EXECUTION];
            play(&mut state, &cards, Some((4, 1)));
            let casts = (50 - strength_at(&state, 0, 1)) / 5;
            // The spells are free, and they go back into the deck like Earyn does
            assert_eq!(state.players[0].mana, 14);
            let me = &state.players[0];
            assert_eq!((me.hand.len() as i32, me.deck.len() as i32), (3 - casts, 1 + casts));
            casts
        };
        assert_eq!([casts(2), casts(3), casts(4), casts(5), casts(6), casts(7)], [most, 2, 2, 1, 1, 0]);

        // Nothing for Execution to target
        let (mut state, cards) = board("archdruid_earyn", level, 0, &[]);
        state.players[0].hand = vec![0, EXECUTION, PLAIN];
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(state.players[0].hand, [EXECUTION, PLAIN]);
    }
}

#[test]
fn avian_stalkers() {
    for (level, amount) in levels([3, 4, 5, 6, 7]) {
        let units = [(0, 0, 2, 1, 1), (1, FORT, 1, 1, amount), (1, PLAIN, 0, 1, amount + 1), (1, PLAIN, 1, 2, 1)];
        let (mut state, cards) = board("avian_stalkers", level, 0, &units);
        execute(&mut state, &cards, 2, 1);
        let after = strengths(&state, &[(1, 1), (0, 1), (1, 2), (2, 1), (3, 1), (4, 1)]);
        assert_eq!(after, [0, amount + 1, 1, 0, amount, amount]);
        assert_eq!(cards[state.board.get(3, 1).unwrap().card].unit_types, [UnitType::Raven]);
    }
}

#[test]
fn azure_hatcher() {
    for (level, count) in levels([2, 3, 4, 5, 6]) {
        let (mut state, cards) = board("azure_hatcher", level, 0, &[(0, 0, 3, 1, 1)]);
        execute(&mut state, &cards, 3, 1);
        let toads = units_of(&state, 0);
        assert_eq!(toads.len() as i32, count);
        assert!(toads.iter().all(|toad| toad.strength == 1 && cards[toad.card].unit_types == [UnitType::Toad]));
        assert_eq!(strength_at(&state, 3, 1), 0);
    }
}

#[test]
fn beards_of_crowglyph() {
    for level in 1..=5 {
        let (mut state, cards) = board("beards_of_crowglyph", level, 0, &[(0, 0, 3, 1, 12)]);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strength_at(&state, 3, 1), 7);
        let bordering = strengths(&state, &[(2, 1), (4, 1), (3, 0), (3, 2)]);
        assert_eq!((bordering.iter().sum::<i32>(), units_of(&state, 0).len()), (7, 2));
    }
}

#[test]
fn beasts_of_terror() {
    for (level, damage) in levels([2, 2, 3, 3, 4]) {
        let units = [
            (1, PLAIN, 1, 1, 20),
            (1, PLAIN, 0, 3, 20),
            (1, DRAGON, 0, 0, 20),
            (1, FORT, 0, 2, 20),
            (0, PLAIN, 4, 3, 9),
        ];
        let (state, _) = attack_with("beasts_of_terror", level, 3, &units);
        let after = strengths(&state, &[(1, 1), (0, 3), (0, 0), (0, 2), (3, 3)]);
        assert_eq!(after, [17, 20 - damage, 20, 20, 9]);

        let (state, _) = attack_with("beasts_of_terror", level, 3, &[(1, DRAGON, 1, 1, 20), (1, DRAGON, 0, 0, 20)]);
        assert_eq!(strengths(&state, &[(1, 1), (0, 0)]), [17, 20]);

        // Every type counts, so a Knight Hero matches Knights and Heroes
        let units = [
            (0, 0, 2, 1, 3),
            (1, FELINE, 1, 1, 20),
            (1, PLAIN, 0, 0, 20),
            (1, SATYR, 0, 2, 20),
            (1, CONSTRUCT, 0, 3, 20),
        ];
        let (mut state, mut cards) = board("beasts_of_terror", level, 0, &units);
        cards[FELINE].unit_types = vec![UnitType::Knight, UnitType::Hero];
        cards[SATYR].unit_types.push(UnitType::Hero);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(0, 0), (0, 2), (0, 3)]), [20 - damage, 20 - damage, 20]);
    }
}

#[test]
fn big_sisters_of_growth() {
    for (level, strength) in levels([1, 2, 3, 4, 4]) {
        let units = [(0, 0, 3, 1, 10), (0, PLAIN, 4, 0, 9), (0, PLAIN, 4, 2, 10), (0, FORT, 4, 3, 1)];
        let (mut state, cards) = board("big_sisters_of_growth", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        // Vitalizing itself doesn't pay off until the turn after
        assert_eq!(strengths(&state, &[(2, 1), (3, 0), (3, 2), (4, 3)]), [10, 9 + strength, 10, 1]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 1, 1), 11);
    }
}

#[test]
fn bigthrust_tigers() {
    for level in 1..=5 {
        let enemies = [(1, PLAIN, 0, 1, 1), (1, PLAIN, 1, 1, 1), (1, FORT, 0, 2, 1), (1, PLAIN, 0, 3, 1)];
        let (mut state, cards) = board("bigthrust_tigers", level, 0, &enemies);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 2, 1), cards[0].strength);
    }
}

#[test]
fn blessed_with_brawn() {
    for (level, (strength, limit)) in (1..=5).zip([(6, 5), (8, 6), (10, 7), (12, 8), (15, 10)]) {
        for target in [PLAIN, FORT] {
            let units = [(0, target, 3, 1, limit), (0, target, 3, 2, limit + 1), (1, target, 0, 1, 1)];
            let (mut state, cards) = board("blessed_with_brawn", level, 0, &units);
            assert!(!can_target(&state, &cards, (3, 2)));
            assert!(!can_target(&state, &cards, (0, 1)));
            play(&mut state, &cards, Some((3, 1)));
            assert_eq!(strengths(&state, &[(3, 1), (3, 2), (0, 1)]), [limit + strength, limit + 1, 1]);
        }
    }
}

#[test]
fn blizzard_bombs() {
    for level in 1..=5 {
        let units = [
            (0, 0, 2, 1, 1),
            (0, PLAIN, 3, 1, 5),
            (1, PLAIN, 1, 0, 5),
            (1, FORT, 2, 2, 5),
            (1, PLAIN, 0, 1, 5),
        ];
        let (mut state, cards) = board("blizzard_bombs", level, 0, &units);
        execute(&mut state, &cards, 2, 1);
        assert_eq!(frozen(&state), [(1, 0), (3, 1)]);
    }
}

#[test]
fn booming_professors() {
    for (level, damage) in levels([2, 2, 3, 4, 5]) {
        for (left, damage) in [(10, damage), (1, 1)] {
            let units = [(0, 0, 3, 1, 5 + left), (1, PLAIN, 1, 1, 20), (1, PLAIN, 0, 1, 20)];
            let (mut state, cards) = board("booming_professors", level, 0, &units);
            execute(&mut state, &cards, 3, 1);
            assert_eq!(strengths(&state, &[(3, 1), (1, 1), (0, 1)]), [left, 20 - damage, 20]);
        }

        let (mut state, cards) = board("booming_professors", level, 0, &[(0, 0, 3, 1, 20)]);
        let health = state.players[1].base_health;
        execute(&mut state, &cards, 3, 1);
        assert_eq!(state.players[1].base_health, health - damage);
    }
}

#[test]
fn boomstick_officers() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        let (mut state, cards) = holding("boomstick_officers", level, 0);
        spawn_unit(&mut state, 0, PLAIN, 1, 3, 1);
        spawn_unit(&mut state, 1, PLAIN, 0, 1, 20);
        spawn_unit(&mut state, 0, PLAIN, 3, 1, 20);
        spawn_unit(&mut state, 1, FORT, 4, 1, 20);
        play(&mut state, &cards, Some((2, 1)));
        assert_eq!(strength_at(&state, 4, 1), 20 - damage);
        assert_eq!(strength_at(&state, 3, 1), 20);
        assert_eq!(strength_at(&state, 0, 1), 20);

        // Only the closest one is hit
        let (mut state, cards) = holding("boomstick_officers", level, 0);
        spawn_unit(&mut state, 0, PLAIN, 1, 3, 1);
        spawn_unit(&mut state, 1, PLAIN, 3, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 4, 1, 20);
        play(&mut state, &cards, Some((2, 1)));
        assert_eq!((strength_at(&state, 3, 1), strength_at(&state, 4, 1)), (20 - damage, 20));
    }
}

#[test]
fn boosting_elixir() {
    for (level, strength) in levels([3, 4, 5, 6, 7]) {
        let units = [
            (0, PLAIN, 2, 1, 5),
            (0, PLAIN, 3, 2, 5),
            (0, PLAIN, 4, 3, 5),
            (0, FORT, 3, 1, 5),
            (1, PLAIN, 1, 1, 5),
        ];
        let (mut state, cards) = board("boosting_elixir", level, 0, &units);
        play(&mut state, &cards, Some((2, 1)));
        let after = strengths(&state, &[(2, 1), (3, 2), (4, 3), (3, 1), (1, 1)]);
        assert_eq!(after, [5 + strength, 5 + strength, 5, 5, 5]);
    }
}

#[test]
fn bounded_daemons() {
    for (level, strength) in levels([2, 2, 3, 3, 4]) {
        let (mut state, cards) = board("bounded_daemons", level, 0, &[(0, 0, 3, 1, 5)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(2, 1), (3, 0), (3, 2)]), [5, strength, strength]);
        assert_eq!(cards[state.board.get(3, 2).unwrap().card].unit_types, [UnitType::Ancient]);
    }
}

#[test]
fn broken_earth_drakes() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        let units = [
            (0, 0, 3, 1, 1),
            (0, PLAIN, 4, 3, 20),
            (1, PLAIN, 0, 0, 20),
            (1, DRAGON, 0, 3, 20),
            (1, FORT, 0, 1, 20),
        ];
        let (mut state, cards) = board("broken_earth_drakes", level, 0, &units);
        execute(&mut state, &cards, 3, 1);
        let after = strengths(&state, &[(4, 3), (0, 0), (0, 3), (0, 1)]);
        assert_eq!(after, [20 - damage, 20 - damage, 20, 20]);
    }
}

#[test]
fn brood_sages() {
    for (level, count) in levels([2, 2, 3, 4, 4]) {
        let (mut state, cards) = board("brood_sages", level, 0, &[(0, PLAIN, 3, 1, 5), (0, PLAIN, 4, 3, 5)]);
        state.board.unit_mut(3, 1).poisoned = true;
        state.board.unit_mut(4, 3).poisoned = true;
        play(&mut state, &cards, Some((4, 1)));
        let mut toads = Vec::new();
        for (row, col) in all_tiles() {
            if state.board.get(row, col).is_some_and(|unit| cards[unit.card].card_id == "token_toads") {
                toads.push((row, col));
            }
        }
        assert_eq!(toads.len() as i32, count);
        let nearby = if level < 3 { bordering_tiles(3, 1) } else { surrounding_tiles(3, 1) };
        assert!(toads.iter().all(|tile| nearby.contains(tile)));
    }

    // Each poisoned unit gets its own Toads, whoever it belongs to
    let (mut state, cards) = board("brood_sages", 1, 0, &[(0, PLAIN, 3, 0, 5), (1, PLAIN, 3, 2, 5)]);
    state.board.unit_mut(3, 0).poisoned = true;
    state.board.unit_mut(3, 2).poisoned = true;
    play(&mut state, &cards, Some((4, 1)));
    assert_eq!(units_of(&state, 0).iter().filter(|unit| unit.strength == 1).count(), 4);
}

#[test]
fn brothers_in_arms() {
    for (level, strength) in levels([1, 2, 2, 3, 3]) {
        let (mut state, cards) = holding("brothers_in_arms", level, 0);
        spawn_unit(&mut state, 0, PLAIN, 2, 3, 1);
        play(&mut state, &cards, Some((3, 1)));
        let knight = state.board.get(4, 1).unwrap();
        assert_eq!((knight.owner, knight.strength), (0, strength));
        assert_eq!(cards[knight.card].unit_types, [UnitType::Knight]);
        assert_eq!(units_of(&state, 0).len(), 3);

        // Something is already behind it
        let (mut state, cards) = holding("brothers_in_arms", level, 0);
        spawn_unit(&mut state, 0, PLAIN, 2, 3, 1);
        spawn_unit(&mut state, 1, PLAIN, 4, 1, 20);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strength_at(&state, 4, 1), 20);
        assert_eq!(units_of(&state, 0).len(), 2);

        // There is no tile behind it
        let (mut state, cards) = holding("brothers_in_arms", level, 0);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(units_of(&state, 0).len(), 1);
    }
}

#[test]
fn call_for_aid() {
    for (level, strength) in levels([4, 5, 6, 8, 9]) {
        let (mut state, cards) = holding("call_for_aid", level, 0);
        spawn_unit(&mut state, 0, PLAIN, 2, 1, 7);
        spawn_unit(&mut state, 1, PLAIN, 1, 1, 20);
        spawn_unit(&mut state, 0, FORT, 4, 3, 5);
        assert!(can_target(&state, &cards, (2, 1)));
        assert!(!can_target(&state, &cards, (1, 1)));
        assert!(!can_target(&state, &cards, (4, 3)));

        play(&mut state, &cards, Some((2, 1)));
        for (row, col) in [(3, 1), (2, 0), (2, 2)] {
            let knight = state.board.get(row, col).unwrap();
            assert_eq!((knight.owner, knight.strength), (0, strength));
            assert_eq!(cards[knight.card].unit_types, [UnitType::Knight]);
        }
        assert_eq!((strength_at(&state, 2, 1), strength_at(&state, 1, 1)), (7, 20));
        assert_eq!(units_of(&state, 0).len(), 5);
    }
}

#[test]
fn catnips_charm() {
    for (level, strength) in levels([1, 2, 3, 4, 5]) {
        for target in [(0, 0), (4, 0)] {
            let units = [
                (1, PLAIN, 0, 0, 5),
                (0, PLAIN, 4, 0, 1),
                (0, FELINE, 4, 1, 5),
                (0, FELINE, 4, 2, 6),
                (1, FELINE, 0, 1, 1),
            ];
            let (mut state, cards) = board("catnips_charm", level, 0, &units);
            play(&mut state, &cards, Some(target));
            assert_eq!(confused(&state), [target]);
            assert_eq!(strengths(&state, &[(4, 0), (4, 1), (4, 2), (0, 1)]), [1, 5 + strength, 6, 1]);
        }
        let (mut state, cards) = board("catnips_charm", level, 0, &[(1, PLAIN, 0, 0, 5)]);
        play(&mut state, &cards, Some((0, 0)));
        assert_eq!(confused(&state), [(0, 0)]);
    }
}

#[test]
fn celestial_summoners() {
    for (level, (count, strength)) in (1..=5).zip([(3, 2), (3, 2), (3, 3), (4, 3), (4, 4)]) {
        let (mut state, cards) = board("celestial_summoners", level, 0, &[(0, 0, 3, 1, 9)]);
        start_turn_of(&mut state, &cards, 0);
        let spawned: Vec<Unit> = units_of(&state, 0).into_iter().filter(|unit| unit.card != 0).collect();
        assert_eq!(spawned.len(), count);
        assert!(spawned.iter().all(|unit| unit.strength == strength));
        assert_eq!(cards[spawned[0].card].unit_types, [UnitType::Ancient]);
    }
}

#[test]
fn chaotic_pupil() {
    for (level, damage) in levels([4, 5, 6, 7, 8]) {
        let units = [
            (0, 0, 2, 1, 1),
            (1, PLAIN, 1, 1, 20),
            (1, FORT, 2, 2, 20),
            (0, PLAIN, 3, 1, 20),
            (1, PLAIN, 1, 0, 20),
        ];
        let (mut state, cards) = board("chaotic_pupil", level, 0, &units);
        let health = state.players[1].base_health;
        execute(&mut state, &cards, 2, 1);
        assert_eq!(strength_at(&state, 1, 1) + strength_at(&state, 2, 2), 40 - damage);
        assert_eq!(strengths(&state, &[(3, 1), (1, 0)]), [20, 20]);
        assert_eq!(state.players[1].base_health, health);

        // On the enemy's back row, their base takes whatever the one weak enemy can't
        let (mut state, cards) = board("chaotic_pupil", level, 0, &[(0, 0, 0, 1, 1), (1, PLAIN, 0, 0, 1)]);
        execute(&mut state, &cards, 0, 1);
        let base_damage = health - state.players[1].base_health;
        assert_eq!(base_damage, damage - 1 + strength_at(&state, 0, 0));
    }
}

#[test]
fn chateau_de_cardboard() {
    for level in 1..=5 {
        let units = [(0, 0, 4, 3, 5), (1, PLAIN, 0, 0, 5), (1, PLAIN, 2, 1, 5), (1, FORT, 3, 2, 5)];
        let (mut state, cards) = board("chateau_de_cardboard", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(confused(&state), [(2, 1)]);
    }
}

#[test]
fn chillbeards() {
    for (level, strength) in levels([4, 5, 6, 7, 8]) {
        for target in [PLAIN, FORT] {
            let (state, _) = attack_with("chillbeards", level, 3, &[(1, target, 1, 1, 20)]);
            assert_eq!(strength_at(&state, 1, 1), 17 - strength);
        }
        assert_eq!(base_damage_from("chillbeards", level), 3);
    }
}

#[test]
fn chilled_stonedames() {
    for level in 1..=5 {
        let units = [
            (0, 0, 3, 1, 10),
            (0, PLAIN, 2, 1, 5),
            (1, PLAIN, 1, 1, 20),
            (1, FORT, 0, 1, 20),
            (1, PLAIN, 1, 2, 20),
        ];
        let (mut state, cards) = board("chilled_stonedames", level, 0, &units);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strengths(&state, &[(3, 1), (2, 1), (1, 1), (0, 1), (1, 2)]), [5, 5, 0, 20, 20]);
    }
}

#[test]
fn confinement() {
    for (level, strength) in levels([5, 4, 3, 2, 1]) {
        let units = [(1, PLAIN, 1, 1, 20), (1, FORT, 1, 2, 20), (0, PLAIN, 3, 1, 20)];
        let (mut state, cards) = board("confinement", level, 0, &units);
        assert!(!can_target(&state, &cards, (1, 2)) && !can_target(&state, &cards, (3, 1)));
        play(&mut state, &cards, Some((1, 1)));
        assert_eq!(strength_at(&state, 1, 1), strength);

        let (mut state, cards) = board("confinement", level, 0, &[(1, PLAIN, 1, 1, 1)]);
        play(&mut state, &cards, Some((1, 1)));
        assert_eq!(strength_at(&state, 1, 1), 1);
    }

    // It counts as damage, so Earthfathers survive it and gain 2
    let (mut state, _) = holding("confinement", 1, 0);
    let cards = load(&["confinement:1", "earthfathers:1"].map(String::from));
    spawn_unit(&mut state, 1, 1, 1, 1, 20);
    play(&mut state, &cards, Some((1, 1)));
    assert_eq!(strength_at(&state, 1, 1), 5 + 2);
}

#[test]
fn conflicted_drakes() {
    for (level, damage) in levels([2, 2, 3, 3, 4]) {
        let (mut state, cards) = holding("conflicted_drakes", level, 0);
        spawn_unit(&mut state, 0, PLAIN, 3, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 2, 1, 20);
        spawn_unit(&mut state, 1, DRAGON, 1, 1, 20);
        spawn_unit(&mut state, 1, FORT, 0, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 3, 2, 20);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!((strength_at(&state, 3, 1), strength_at(&state, 2, 1)), (20 - damage, 20 - damage));
        assert_eq!((strength_at(&state, 1, 1), strength_at(&state, 0, 1)), (20, 20));
        assert_eq!(strength_at(&state, 3, 2), 20);
    }
}

#[test]
fn copperskin_ranger() {
    for (level, count) in levels([1, 1, 2, 2, 3]) {
        let units = [
            (1, PLAIN, 0, 0, 5),
            (1, PLAIN, 0, 1, 5),
            (1, PLAIN, 0, 2, 5),
            (1, FORT, 0, 3, 5),
            (0, PLAIN, 4, 0, 5),
        ];
        let (mut state, cards) = board("copperskin_ranger", level, 0, &units);
        state.board.unit_mut(0, 0).vitalized = true;
        play(&mut state, &cards, Some((4, 1)));
        let poisoned = poisoned(&state);
        assert_eq!(poisoned.len() as i32, count);
        assert!(poisoned.iter().all(|tile| [(0, 0), (0, 1), (0, 2)].contains(tile)));
        assert!(state.board.get(0, 0).unwrap().vitalized != poisoned.contains(&(0, 0)));
    }
}

#[test]
fn crazy_bombers() {
    for (level, damage) in levels([7, 8, 10, 12, 15]) {
        let units = [(0, FORT, 3, 1, 9), (1, PLAIN, 3, 0, 20), (1, FORT, 3, 2, 20), (1, PLAIN, 2, 1, 20)];
        let (mut state, cards) = board("crazy_bombers", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        let after = strengths(&state, &[(3, 0), (3, 2), (2, 1), (3, 1)]);
        assert_eq!((after[0] + after[1], after[2], after[3]), (40 - damage, 20, 9));
        assert!(after[0] < 20 && after[1] < 20);

        // More damage than there is strength left
        let (mut state, cards) = board("crazy_bombers", level, 0, &[(1, PLAIN, 3, 0, 1), (1, PLAIN, 3, 2, 5)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!((units_of(&state, 1).len(), state.players[1].base_health), (0, 20));
    }
}

#[test]
fn crimson_sentry() {
    for (level, damage) in levels([1, 2, 3, 4, 5]) {
        let units = [
            (0, 0, 2, 1, 1),
            (0, PLAIN, 3, 1, 10),
            (1, PLAIN, 1, 1, 10),
            (1, FORT, 2, 2, 10),
            (1, PLAIN, 1, 0, 10),
        ];
        let (mut state, cards) = board("crimson_sentry", level, 0, &units);
        execute(&mut state, &cards, 2, 1);
        assert_eq!(strengths(&state, &[(3, 1), (1, 1), (2, 2), (1, 0)]), [10 - damage, 10 - damage, 10, 10]);
        assert_eq!(poisoned(&state), [(1, 1), (3, 1)]);
    }
}

#[test]
fn cursed_cemetery() {
    for (level, strength) in levels([1, 2, 2, 3, 3]) {
        // The new units move right away
        let (mut state, cards) = board("cursed_cemetery", level, 0, &[(0, 0, 3, 1, 5)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(2, 0), (3, 1), (2, 2)]), [strength, 5, strength]);
        assert_eq!(cards[state.board.get(2, 0).unwrap().card].unit_types, [UnitType::Undead]);
        assert_eq!(units_of(&state, 0).len(), 3);

        let (mut state, cards) = board("cursed_cemetery", level, 0, &[(0, 0, 3, 0, 5)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(units_of(&state, 0).len(), 2);
    }
}

#[test]
fn dangerous_suitors() {
    for (level, strength) in levels([2, 2, 3, 3, 4]) {
        let units = [(0, DRAGON, 4, 3, 1), (1, DRAGON, 0, 0, 1), (1, PLAIN, 0, 3, 1)];
        let (mut state, cards) = board("dangerous_suitors", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength + 2 * strength);
    }
}

#[test]
fn dark_harvest() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        // The enemy at (1, 2) surrounds two units but is only hit once
        let units = [
            (0, PLAIN, 2, 1, 5),
            (0, PLAIN, 2, 3, 5),
            (0, FORT, 4, 3, 5),
            (1, PLAIN, 1, 2, 20),
            (1, FORT, 3, 0, 20),
            (1, PLAIN, 0, 1, 20),
            (1, PLAIN, 4, 2, 20),
        ];
        let (mut state, cards) = board("dark_harvest", level, 0, &units);
        play(&mut state, &cards, None);
        let after = strengths(&state, &[(1, 2), (3, 0), (0, 1), (4, 2), (2, 1)]);
        assert_eq!(after, [20 - damage, 20 - damage, 20, 20, 5]);
        assert_eq!(state.players[1].base_health, 20);

        let (mut state, cards) = board("dark_harvest", level, 0, &[(0, PLAIN, 0, 1, 5), (0, PLAIN, 0, 3, 5)]);
        play(&mut state, &cards, None);
        assert_eq!(state.players[1].base_health, 20 - damage);
    }
}

#[test]
fn debug_loggers() {
    for (level, strength) in levels([1, 1, 2, 3, 4]) {
        let units = [(1, PLAIN, 1, 1, 1), (0, PLAIN, 2, 0, 1), (0, PLAIN, 4, 3, 1)];
        let (state, _) = attack_with("debug_loggers", level, 5, &units);
        assert_eq!(strengths(&state, &[(1, 1), (1, 0), (3, 3)]), [4 + strength, 1 + strength, 1]);
    }
}

#[test]
fn destructobots() {
    let mut seen = HashSet::new();
    for seed in 0..100 {
        let level = seed as usize % 5 + 1;
        let units = [(0, PLAIN, 2, 2, 20), (0, FORT, 4, 3, 20), (1, PLAIN, 0, 0, 20)];
        let (mut state, cards) = board("destructobots", level, seed, &units);
        play(&mut state, &cards, Some((4, 0)));
        assert_eq!(strengths(&state, &[(3, 0), (0, 0)]), [cards[0].strength, 20]);
        seen.insert(strengths(&state, &[(2, 2), (4, 3)]));
    }
    assert_eq!(seen, HashSet::from([vec![18, 20], vec![20, 18]]));
}

#[test]
fn devastators() {
    for (level, damage) in levels([3, 3, 4, 5, 6]) {
        for (target, damage) in [(FORT, damage), (PLAIN, 0)] {
            let (state, _) = attack_with("devastators", level, 3, &[(1, target, 1, 1, 20)]);
            assert_eq!(strength_at(&state, 1, 1), 17 - damage);
        }
        assert_eq!(base_damage_from("devastators", level), 3 + damage);
    }
}

#[test]
fn divine_reptiles() {
    for (level, amount) in levels([2, 3, 4, 5, 6]) {
        let others = [(0, 0, 3, 1, 10), (1, DRAGON, 2, 1, 20), (1, FORT, 2, 0, 20), (1, PLAIN, 1, 1, 20)];
        for (player, strength) in [(1, 20), (1, amount), (0, amount)] {
            let (mut state, cards) = board("divine_reptiles", level, 0, &others);
            spawn_unit(&mut state, player, PLAIN, 4, 2, strength);
            execute(&mut state, &cards, 3, 1);
            assert_eq!(strengths(&state, &[(3, 1), (2, 1), (2, 0), (1, 1)]), [5, 20, 20, 20]);
            let unit = state.board.get(4, 2).unwrap();
            if strength == 20 {
                assert_eq!((unit.owner, unit.strength), (1, 20 - amount));
            } else {
                assert_eq!((unit.owner, unit.strength), (0, amount));
                assert_eq!(cards[unit.card].unit_types, [UnitType::Dragon]);
            }
        }
    }
}

#[test]
fn doctor_mia() {
    for (level, count) in levels([1, 2, 2, 3, 3]) {
        // The enemy's structure beside her doesn't go off
        let cards = load(&[format!("doctor_mia:{level}"), "siege_assembly:1".to_string()]);
        let mut state = GameState::new(0, Rng::new(0));
        state.players[0].mana = 20;
        state.players[0].hand = vec![0];
        for (player, row, col) in [(0, 3, 1), (0, 3, 2), (0, 3, 3), (1, 4, 0)] {
            spawn_unit(&mut state, player, 1, row, col, 5);
        }
        let health = state.players[1].base_health;
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(health - state.players[1].base_health, count * cards[1].amount.low);
        assert_eq!(state.players[0].base_health, health);
    }
}

#[test]
fn draconic_roamers() {
    for level in 1..=5 {
        let (state, cards) = attack_with("draconic_roamers", level, 3, &[(1, PLAIN, 1, 1, 20)]);
        assert_eq!(strengths(&state, &[(0, 1), (1, 0), (1, 2)]).iter().sum::<i32>(), 2);
        assert_eq!(cards[units_of(&state, 0)[0].card].unit_types, [UnitType::Dragon]);
        let (state, _) = attack_with("draconic_roamers", level, 3, &[(1, FORT, 1, 1, 20)]);
        assert!(units_of(&state, 0).is_empty());
    }
}

#[test]
fn dreadfauns() {
    for (level, strength) in levels([2, 3, 4, 4, 5]) {
        let (mut state, cards) = board("dreadfauns", level, 0, &[]);
        play(&mut state, &cards, Some((4, 1)));
        let mut satyrs = strengths(&state, &[(3, 1), (4, 0), (4, 2)]);
        satyrs.sort();
        assert_eq!(satyrs, [0, strength, strength]);

        // Only one tile is free
        let (mut state, cards) = board("dreadfauns", level, 0, &[(0, FORT, 3, 1, 9), (0, FORT, 4, 0, 9)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 1), (4, 0), (4, 2)]), [9, 9, strength]);
    }
}

#[test]
fn dreadful_keepers() {
    for (level, strength) in levels([3, 4, 6, 7, 8]) {
        let (mut state, cards) = board("dreadful_keepers", level, 0, &[(0, 0, 2, 3, 1), (0, DRAGON, 4, 1, 1)]);
        execute(&mut state, &cards, 2, 3);
        assert_eq!(strengths(&state, &[(3, 1), (4, 0), (4, 2)]).iter().sum::<i32>(), strength);

        let (mut state, cards) = board("dreadful_keepers", level, 0, &[(0, 0, 2, 3, 1), (1, DRAGON, 0, 1, 1)]);
        execute(&mut state, &cards, 2, 3);
        assert!(units_of(&state, 0).is_empty());

        // The only free tile next to the Dragon is the one the Keepers died on
        let units = [(0, 0, 2, 0, 1), (0, DRAGON, 3, 0, 1), (0, PLAIN, 4, 0, 1), (0, PLAIN, 3, 1, 1)];
        let (mut state, cards) = board("dreadful_keepers", level, 0, &units);
        execute(&mut state, &cards, 2, 0);
        assert_eq!(strength_at(&state, 2, 0), strength);
    }
}

#[test]
fn dubious_hags() {
    for level in 1..=5 {
        // They die walking into a stronger unit, so this is on their owner's turn
        let (mut state, cards) = board("dubious_hags", level, 3, &[(0, 0, 2, 1, 1), (1, FORT, 1, 1, 20)]);
        start_turn_of(&mut state, &cards, 0);
        let raven = [(2, 0), (2, 2), (3, 1)].into_iter().find(|&(row, col)| strength_at(&state, row, col) == 1);
        let (row, col) = raven.unwrap();
        let unit = state.board.get(row, col).unwrap();
        assert_eq!((unit.owner, &cards[unit.card].unit_types), (1, &vec![UnitType::Raven]));
        assert!(units_of(&state, 0).is_empty());
        assert_eq!(frontline(&state, 1), row);
    }
}

#[test]
fn earthfathers() {
    for (level, strength) in levels([2, 3, 4, 5, 6]) {
        let (mut state, cards) = board("earthfathers", level, 0, &[(0, 0, 3, 1, 10)]);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strength_at(&state, 3, 1), 5 + strength);
    }
}

#[test]
fn edrik_the_fierce() {
    for (level, strength) in levels([2, 3, 4, 5, 6]) {
        let units = [
            (0, PLAIN, 2, 3, 9),
            (1, PLAIN, 2, 0, 20),
            (1, PLAIN, 2, 1, 20),
            (1, PLAIN, 2, 2, 20),
            (1, PLAIN, 4, 0, 20),
            (1, FORT, 4, 2, 20),
        ];
        let (mut state, cards) = board("edrik_the_fierce", level, 0, &units);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strengths(&state, &[(3, 0), (3, 1), (3, 2)]), [strength, cards[0].strength, strength]);
        assert_eq!(units_of(&state, 0).len(), 4);
    }
}

#[test]
fn eloth_the_ignited() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        let (mut state, cards) = board("eloth_the_ignited", level, 0, &[(1, PLAIN, 2, 1, 20)]);
        play(&mut state, &cards, Some((4, 1)));
        let eloth = cards[0].strength;
        assert_eq!(strengths(&state, &[(4, 1), (3, 1), (2, 1), (0, 1)]), [0, eloth, 0, 20 - damage]);

        // It dies after being pushed to the back row, so Eloth takes a step
        let (mut state, cards) = board("eloth_the_ignited", level, 0, &[(1, PLAIN, 2, 1, damage)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 1), (2, 1), (0, 1)]), [0, eloth, 0]);

        // The enemy is stuck, and Eloth flies over the structure
        let units = [(1, FORT, 3, 1, 9), (1, PLAIN, 1, 1, 20), (0, PLAIN, 0, 1, 9)];
        let (mut state, cards) = board("eloth_the_ignited", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 1), (3, 1), (2, 1), (1, 1), (0, 1)]), [0, 9, eloth, 20 - damage, 9]);

        // Nowhere to land, but the push still happens
        let (mut state, cards) = board("eloth_the_ignited", level, 0, &[(0, FORT, 3, 1, 9), (1, PLAIN, 2, 1, 20)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 1), (3, 1), (0, 1)]), [eloth, 9, 20 - damage]);

        let (mut state, cards) = board("eloth_the_ignited", level, 0, &[(1, FORT, 2, 1, 9)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 1), (2, 1)]), [eloth, 9]);
    }
}

#[test]
fn embers_of_chaos() {
    for (level, strength) in levels([6, 7, 9, 11, 13]) {
        let mut landed = HashSet::new();
        for seed in 0..40 {
            let (mut state, cards) = board("embers_of_chaos", level, seed, &[(0, 0, 0, 1, 1), (1, PLAIN, 0, 3, 1)]);
            execute(&mut state, &cards, 0, 1);
            assert_eq!(units_of(&state, 0).len(), 1);
            landed.extend((0..3).filter(|&col| strength_at(&state, 0, col) == strength));
        }
        assert_eq!(landed, HashSet::from([0, 1, 2]));

        let (mut state, cards) = board("embers_of_chaos", level, 0, &[(0, 0, 1, 1, 1)]);
        execute(&mut state, &cards, 1, 1);
        assert!(units_of(&state, 0).is_empty());
    }
}

#[test]
fn emerald_towers() {
    for (level, strength) in levels([2, 3, 4, 5, 6]) {
        let (mut state, cards) = holding("emerald_towers", level, 0);
        spawn_unit(&mut state, 0, 0, 4, 1, 5);
        spawn_unit(&mut state, 0, PLAIN, 3, 1, 5);
        spawn_unit(&mut state, 0, PLAIN, 2, 1, 5);
        // The fort keeps everything behind it from moving
        spawn_unit(&mut state, 0, FORT, 1, 1, 5);
        spawn_unit(&mut state, 1, PLAIN, 0, 1, 5);
        spawn_unit(&mut state, 0, PLAIN, 3, 3, 5);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((strength_at(&state, 3, 1), strength_at(&state, 2, 1)), (5 + strength, 5 + strength));
        assert_eq!((strength_at(&state, 4, 1), strength_at(&state, 1, 1), strength_at(&state, 0, 1)), (5, 5, 5));
        assert_eq!(strength_at(&state, 2, 3), 5);
    }
}

#[test]
fn enraged_cowards() {
    for (level, strength) in levels([1, 1, 2, 2, 2]) {
        let units = [
            (0, PLAIN, 4, 3, 1),
            (0, PLAIN, 2, 3, 1),
            (0, SATYR, 2, 0, 1),
            (0, FORT, 4, 0, 1),
            (1, DRAGON, 0, 0, 1),
        ];
        let (mut state, mut cards) = board("enraged_cowards", level, 0, &units);
        cards[SATYR].unit_types = vec![UnitType::Satyr, UnitType::Hero];
        play(&mut state, &cards, Some((4, 1)));
        // Primal, Knight, Satyr and Hero
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength + 4 * strength);
    }
}

#[test]
fn erratic_neglects() {
    for level in 1..=5 {
        let mut seen = [0; 5];
        for seed in 0..500 {
            let (mut state, cards) = board("erratic_neglects", level, seed, &[(0, 0, 3, 1, 5)]);
            start_turn_of(&mut state, &cards, 0);
            let unit = units_of(&state, 0)[0];
            assert!(!unit.frozen && !unit.confused);
            let outcome = if state.board.get(3, 1).is_some() {
                0
            } else if state.board.get(2, 1).is_none() {
                1
            } else if unit.poisoned {
                2
            } else if unit.vitalized {
                3
            } else {
                assert!(unit.disabled);
                4
            };
            assert_eq!(unit.strength, 5);
            seen[outcome] += 1;
        }
        assert!(seen.iter().all(|&count| (70..130).contains(&count)), "{seen:?}");
    }
}

#[test]
fn excited_mousers() {
    for level in 1..=5 {
        for friends in 0..3 {
            let mut units = vec![(1, FORT, 1, 0, 5), (0, FORT, 4, 3, 5)];
            units.extend((0..4).map(|col| (1, PLAIN, 0, col, 5)));
            units.extend((0..friends).map(|i| (0, PLAIN, 3, 2 + i as i32, 5)));
            let (mut state, cards) = board("excited_mousers", level, 0, &units);
            play(&mut state, &cards, Some((4, 1)));
            let confused = confused(&state);
            assert_eq!(confused.len(), 1 + friends);
            assert!(confused.iter().all(|&(row, _)| row == 0));
        }
    }
}

#[test]
fn execution() {
    for (level, damage) in levels([5, 6, 7, 8, 9]) {
        for target in [PLAIN, FORT] {
            let (mut state, cards) = holding("execution", level, 0);
            spawn_unit(&mut state, 1, target, 1, 1, 20);
            spawn_unit(&mut state, 1, PLAIN, 1, 2, 20);
            spawn_unit(&mut state, 0, PLAIN, 3, 1, 20);
            assert!(!can_target(&state, &cards, (3, 1)));
            play(&mut state, &cards, Some((1, 1)));
            assert_eq!((strength_at(&state, 1, 1), strength_at(&state, 1, 2)), (20 - damage, 20));
        }
    }
}

#[test]
fn faun_companions() {
    for (level, strength) in levels([3, 4, 4, 5, 6]) {
        let units = [(0, SATYR, 4, 0, 5), (0, SATYR, 3, 0, 5), (0, PLAIN, 4, 2, 5)];
        let (mut state, cards) = board("faun_companions", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 0), (3, 0), (4, 2)]), [5 + strength, 5, 5]);
    }
}

#[test]
fn felflares() {
    for (level, damage) in levels([4, 5, 6, 7, 8]) {
        let mut hit = HashSet::new();
        for seed in 0..100 {
            let (mut state, cards) = holding("felflares", level, seed);
            let close = [(3, 0), (3, 2), (4, 2)];
            spawn_unit(&mut state, 1, PLAIN, 3, 0, 20);
            spawn_unit(&mut state, 1, FORT, 3, 2, 20);
            spawn_unit(&mut state, 1, PLAIN, 4, 2, 20);
            spawn_unit(&mut state, 1, PLAIN, 2, 1, 20);
            spawn_unit(&mut state, 0, PLAIN, 3, 1, 20);
            play(&mut state, &cards, Some((4, 1)));
            let hurt: Vec<Tile> = close.into_iter().filter(|&(row, col)| strength_at(&state, row, col) < 20).collect();
            assert_eq!(hurt.len(), 1);
            assert_eq!(strength_at(&state, hurt[0].0, hurt[0].1), 20 - damage);
            assert_eq!((strength_at(&state, 2, 1), strength_at(&state, 3, 1)), (20, 20));
            hit.insert(hurt[0]);
        }
        assert_eq!(hit.len(), 3);
    }
}

#[test]
fn feral_shamans() {
    for (level, drained) in levels([2, 3, 3, 4, 5]) {
        let (state, _) = attack_with("feral_shamans", level, 3, &[(1, PLAIN, 1, 1, 20)]);
        assert_eq!(strength_at(&state, 1, 1), 20 - drained - (3 + drained));
        let (state, _) = attack_with("feral_shamans", level, 3, &[(1, PLAIN, 1, 1, 2)]);
        assert_eq!((strength_at(&state, 1, 1), units_of(&state, 0).len()), (1, 1));
    }
}

#[test]
fn finite_loopers() {
    for (level, strength) in levels([1, 2, 3, 3, 4]) {
        let (mut state, cards) = board("finite_loopers", level, 0, &[(0, 0, 3, 1, 1)]);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strengths(&state, &[(2, 1), (4, 1), (3, 0), (3, 2)]).iter().sum::<i32>(), strength);
        let left = units_of(&state, 0);
        assert_eq!((left.len(), &cards[left[0].card].unit_types), (1, &vec![UnitType::Construct]));
    }
}

#[test]
fn first_mutineer() {
    for (level, strength) in levels([1, 2, 3, 4, 5]) {
        let mut discarded = HashSet::new();
        for seed in 0..20 {
            // The second First Mutineer is a Pirate, so it's safe
            let (mut state, cards) = holding("first_mutineer", level, seed);
            state.players[0].hand = vec![0, PLAIN, 0, FORT];
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strength_at(&state, 2, 1), strength);
            let me = &state.players[0];
            let card = if me.hand == [PLAIN, 0] { FORT } else { PLAIN };
            assert_eq!(me.hand, if card == FORT { [PLAIN, 0] } else { [0, FORT] });
            // It goes back into the deck like a cycled card, but we can still cycle
            let deck: Vec<(usize, f64)> = me.deck.iter().map(|entry| (entry.card, entry.weight)).collect();
            assert_eq!(deck, [(0, next_weight(1.0)), (card, 1.0)]);
            assert!(!me.cycled_this_turn);
            assert!(matches!(me.history[..], [PastMove::Play(0), PastMove::Discard(old)] if old == card));
            discarded.insert(card);
        }
        assert_eq!(discarded, HashSet::from([PLAIN, FORT]));

        let (mut state, cards) = holding("first_mutineer", level, 0);
        state.players[0].hand = vec![0, 0];
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!((state.players[0].hand.len(), state.players[0].history.len()), (1, 1));
    }
}

#[test]
fn fleshmenders() {
    for (level, strength) in levels([6, 7, 8, 10, 12]) {
        let mut seen = HashSet::new();
        for seed in 0..50 {
            let units = [(0, FORT, 4, 0, 5), (0, PLAIN, 3, 1, 5), (0, PLAIN, 3, 0, 5)];
            let (mut state, cards) = board("fleshmenders", level, seed, &units);
            play(&mut state, &cards, Some((4, 1)));
            seen.insert(strengths(&state, &[(4, 0), (3, 1), (3, 0)]));
        }
        assert_eq!(seen, HashSet::from([vec![5 + strength, 5, 5], vec![5, 5 + strength, 5]]));
    }
}

#[test]
fn flooding_the_gates() {
    for (level, damage) in levels([5, 6, 7, 8, 10]) {
        let units = [(1, PLAIN, 4, 0, 20), (1, PLAIN, 4, 3, 20), (1, FORT, 4, 1, 20), (1, PLAIN, 3, 1, 20)];
        let (mut state, cards) = board("flooding_the_gates", level, 0, &units);
        play(&mut state, &cards, None);
        let after = strengths(&state, &[(4, 0), (4, 3), (4, 1), (3, 1)]);
        assert_eq!(after, [20 - damage, 20 - damage, 20, 20]);
    }
}

#[test]
fn fluffy_badboxers() {
    for (level, limit) in levels([4, 5, 6, 7, 9]) {
        let units = [
            (1, PLAIN, 1, 1, 1),
            (1, PLAIN, 0, 0, limit),
            (1, PLAIN, 0, 3, limit + 1),
            (1, FORT, 0, 2, 1),
            (0, PLAIN, 4, 3, 1),
        ];
        let (state, _) = attack_with("fluffy_badboxers", level, 5, &units);
        assert_eq!(confused(&state), [(0, 0)]);
    }
}

#[test]
fn fortification_tonic() {
    for (level, strength) in levels([3, 4, 5, 6, 7]) {
        // The unit at (2, 2) surrounds both forts but only gains once
        let units = [
            (0, FORT, 3, 1, 5),
            (0, FORT, 3, 3, 5),
            (0, PLAIN, 2, 2, 5),
            (0, PLAIN, 4, 0, 5),
            (0, PLAIN, 1, 0, 5),
            (1, PLAIN, 2, 0, 5),
        ];
        let (mut state, cards) = board("fortification_tonic", level, 0, &units);
        play(&mut state, &cards, None);
        let after = strengths(&state, &[(2, 2), (4, 0), (1, 0), (2, 0), (3, 1)]);
        assert_eq!(after, [5 + strength, 5 + strength, 5, 5, 5]);
    }
}

#[test]
fn froglet_strays() {
    for (level, start) in levels([4, 5, 6, 7, 8]) {
        let (mut state, cards) = holding("froglet_strays", level, 0);
        // The friendly unit in front keeps them from moving
        spawn_unit(&mut state, 0, PLAIN, 2, 1, 20);
        for (row, col) in [(2, 0), (4, 0), (4, 2), (0, 3)] {
            spawn_unit(&mut state, 1, PLAIN, row, col, 20);
        }
        spawn_unit(&mut state, 1, FORT, 2, 2, 20);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strength_at(&state, 3, 1), start + 2 * 3);
    }
}

#[test]
fn frontline_engineers() {
    for (level, strength) in levels([2, 2, 3, 4, 4]) {
        let units = [(0, FORT, 4, 3, 5), (0, FORT, 2, 3, 5), (0, PLAIN, 2, 0, 5), (1, FORT, 0, 0, 5)];
        let (mut state, cards) = board("frontline_engineers", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength + 2 * strength);
    }
}

#[test]
fn frosthexers() {
    for level in 1..=5 {
        let units = [(1, PLAIN, 3, 1, 5), (1, FORT, 4, 0, 5), (0, PLAIN, 4, 2, 5), (1, PLAIN, 3, 0, 5)];
        let (mut state, cards) = board("frosthexers", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(frozen(&state), [(3, 1)]);
    }
}

#[test]
fn function_wilds() {
    for (level, count) in levels([1, 1, 2, 2, 2]) {
        let units = [
            (0, PLAIN, 4, 0, 1),
            (0, PLAIN, 4, 2, 1),
            (0, PLAIN, 3, 0, 1),
            (0, PLAIN, 4, 3, 1),
            (0, FORT, 3, 2, 1),
            (1, PLAIN, 0, 1, 1),
        ];
        let (mut state, cards) = board("function_wilds", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        let vitalized = |row, col| state.board.get(row, col).unwrap().vitalized;
        assert!(vitalized(3, 1));
        assert!(!vitalized(4, 3) && !vitalized(3, 2) && !vitalized(0, 1));
        assert_eq!([(4, 0), (4, 2), (3, 0)].iter().filter(|tile| vitalized(tile.0, tile.1)).count(), count as usize);
    }
}

#[test]
fn gathering_troupe() {
    for (level, strength) in levels([1, 2, 3, 4, 5]) {
        let (mut state, cards) = board("gathering_troupe", level, 0, &[(0, 0, 3, 1, 9)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 2, 1), 9);
        // The Satyr was spawned while units were moving, so it's still at the base
        assert_eq!(strengths(&state, &[(4, 0), (4, 1), (4, 2), (4, 3)]).iter().sum::<i32>(), strength);
    }
}

#[test]
fn glacier_palace() {
    for level in 1..=5 {
        let units = [(0, 0, 4, 3, 5), (1, PLAIN, 0, 0, 5), (1, PLAIN, 2, 1, 5), (1, FORT, 3, 2, 5)];
        let (mut state, cards) = board("glacier_palace", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(frozen(&state), [(2, 1)]);
    }
}

#[test]
fn gray_the_balancer() {
    for level in 1..=5 {
        let after = |units: &[(usize, usize, i32, i32, i32)]| {
            let (mut state, cards) = board("gray_the_balancer", level, 0, units);
            start_turn_of(&mut state, &cards, 0);
            let mut left: Vec<i32> = units_of(&state, 0).iter().map(|unit| unit.strength).collect();
            left.extend(units_of(&state, 1).iter().map(|unit| -unit.strength));
            left.sort();
            left
        };
        let gray = (0, 0, 3, 1, 4);
        assert_eq!(after(&[gray, (1, PLAIN, 0, 0, 5), (1, PLAIN, 0, 3, 7), (1, FORT, 0, 2, 1)]), [-7, -1, 4]);
        assert_eq!(after(&[gray, (0, PLAIN, 4, 3, 1), (0, PLAIN, 4, 0, 5), (1, PLAIN, 0, 3, 7)]), [-7, 4, 5]);
        assert_eq!(after(&[gray, (0, PLAIN, 4, 3, 5), (1, PLAIN, 0, 3, 7)]), [-7, 5]);
        assert_eq!(after(&[gray, (1, PLAIN, 0, 3, 7)]), [-7, 4]);
    }
}

#[test]
fn greengale_serpents() {
    for (level, strength) in levels([1, 1, 2, 2, 2]) {
        let units = [(1, PLAIN, 1, 1, 20), (0, DRAGON, 3, 2, 1), (0, PLAIN, 3, 0, 1), (0, DRAGON, 4, 3, 1)];
        let (state, _) = attack_with("greengale_serpents", level, 3, &units);
        let after = strengths(&state, &[(1, 1), (2, 2), (2, 0), (3, 3)]);
        assert_eq!(after, [17 - strength, 1 + strength, 1, 1]);
        let (state, _) = attack_with("greengale_serpents", level, 3, &[(1, FORT, 1, 1, 20)]);
        assert_eq!(strength_at(&state, 1, 1), 17);
    }
}

#[test]
fn greenwood_ancients() {
    for (level, strength) in levels([2, 2, 3, 3, 4]) {
        let units = [
            (0, 0, 3, 1, 10),
            (0, PLAIN, 4, 0, 20),
            (1, PLAIN, 0, 0, 6),
            (1, PLAIN, 0, 1, 20),
            (1, PLAIN, 0, 2, 5),
            (1, FORT, 0, 3, 20),
        ];
        let (mut state, cards) = board("greenwood_ancients", level, 0, &units);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strength_at(&state, 3, 1), 5 + 2 * strength);
    }
}

#[test]
fn hair_raising_cats() {
    for level in 1..=5 {
        for seed in 0..10 {
            // (3, 1) is the only confused unit with something to attack
            let units = [
                (1, PLAIN, 3, 1, 5),
                (1, FORT, 2, 1, 2),
                (1, PLAIN, 3, 3, 5),
                (1, FORT, 2, 3, 2),
                (1, PLAIN, 4, 1, 1),
            ];
            let (mut state, cards) = board("hair_raising_cats", level, seed, &units);
            state.board.remove(4, 1);
            state.board.unit_mut(3, 1).confused = true;
            play(&mut state, &cards, Some((4, 2)));
            assert_eq!(strengths(&state, &[(3, 1), (2, 1), (3, 3), (2, 3)]), [0, 3, 5, 2]);
            assert_eq!(confused(&state), [(2, 1)]);

            let (mut state, cards) = board("hair_raising_cats", level, seed, &[(1, PLAIN, 3, 1, 5)]);
            state.board.unit_mut(3, 1).confused = true;
            play(&mut state, &cards, Some((4, 2)));
            assert_eq!(strength_at(&state, 3, 1), 5);
        }
    }
}

#[test]
fn hairy_chestnuts() {
    for (level, amount) in levels([1, 1, 2, 2, 2]) {
        let (mut state, cards) = board("hairy_chestnuts", level, 0, &[(0, 0, 3, 1, 20)]);
        let health = state.players[1].base_health;
        execute(&mut state, &cards, 3, 1);
        assert_eq!((strength_at(&state, 3, 1), state.players[1].base_health), (15 + amount, health - amount));

        // It can't drain more than the 1 damage it took
        let (mut state, cards) = board("hairy_chestnuts", level, 0, &[(0, 0, 2, 1, 20), (1, PLAIN, 1, 1, 1)]);
        start_turn_of(&mut state, &cards, 1);
        assert_eq!((strength_at(&state, 2, 1), state.players[1].base_health), (20, health - 1));
    }
}

#[test]
fn head_start() {
    for (level, strength) in levels([5, 6, 7, 8, 9]) {
        let mut seen = HashSet::new();
        for seed in 0..100 {
            let (mut state, cards) = board("head_start", level, seed, &[(0, PLAIN, 2, 0, 1)]);
            play(&mut state, &cards, None);
            let row = strengths(&state, &[(2, 1), (2, 2), (2, 3)]);
            assert_eq!(row.iter().sum::<i32>(), strength);
            assert_eq!(units_of(&state, 0).len(), 2);
            seen.insert(row);
        }
        assert_eq!(seen.len(), 3);
    }
}

#[test]
fn hearthguards() {
    for (level, strength) in levels([3, 4, 5, 6, 7]) {
        let (mut state, cards) = board("hearthguards", level, 0, &[]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 2, 1), cards[0].strength + strength);

        let (mut state, cards) = board("hearthguards", level, 0, &[(0, PLAIN, 2, 3, 1), (0, FORT, 4, 1, 1)]);
        play(&mut state, &cards, Some((3, 0)));
        assert_eq!(strength_at(&state, 1, 0), cards[0].strength);

        let (mut state, cards) = board("hearthguards", level, 0, &[(0, PLAIN, 2, 3, 1), (0, FORT, 3, 1, 1)]);
        play(&mut state, &cards, Some((3, 0)));
        assert_eq!(strength_at(&state, 1, 0), cards[0].strength + strength);
    }
}

#[test]
fn heliotroopers() {
    for level in 1..=5 {
        let (mut state, cards) = holding("heliotroopers", level, 0);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(poisoned(&state), [(3, 1)]);
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength);
    }
}

#[test]
fn heralds_hymn() {
    for (level, amount) in levels([2, 3, 4, 5, 6]) {
        let units = [
            (0, PLAIN, 3, 0, 5),
            (0, PLAIN, 3, 1, 5),
            (0, PLAIN, 3, 2, 5),
            (0, FORT, 3, 3, 5),
            (0, PLAIN, 4, 0, 5),
            (1, PLAIN, 2, 1, 3),
        ];
        let (mut state, cards) = board("heralds_hymn", level, 0, &units);
        state.board.unit_mut(3, 2).frozen = true;
        assert!(!can_target(&state, &cards, (3, 3)) && !can_target(&state, &cards, (2, 1)));
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strengths(&state, &[(2, 0), (2, 1), (3, 2), (3, 3), (4, 0)]), [5, 2 + amount, 5, 5, 5]);
        assert_eq!(frozen(&state), [(3, 2)]);

        // An enemy on the side doesn't get attacked
        let (mut state, cards) = board("heralds_hymn", level, 0, &[(0, PLAIN, 3, 1, 5), (1, PLAIN, 3, 2, 9)]);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strengths(&state, &[(2, 1), (3, 2)]), [5 + amount, 9]);
    }
}

#[test]
fn high_priestess_klaxi() {
    for (level, strength) in levels([5, 6, 7, 8, 10]) {
        let units = [(0, PLAIN, 4, 3, 2), (1, PLAIN, 0, 3, 2), (1, PLAIN, 0, 0, 3), (1, FORT, 0, 2, 1)];
        let (mut state, cards) = board("high_priestess_klaxi", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        let after = strengths(&state, &[(4, 3), (0, 3), (0, 0), (0, 2), (4, 1)]);
        assert_eq!(after, [strength, strength, 3, 1, cards[0].strength]);
        let raven = state.board.get(0, 3).unwrap();
        assert_eq!((raven.owner, &cards[raven.card].unit_types), (0, &vec![UnitType::Raven]));

        // She doesn't count herself, even when she's the weakest
        let (mut state, cards) = board("high_priestess_klaxi", level, 0, &[(1, PLAIN, 0, 3, 20)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(0, 3), (4, 1)]), [strength, cards[0].strength]);
    }
}

#[test]
fn hunters_vengeance() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        let mut seen = HashSet::new();
        for seed in 0..50 {
            let units = [
                (0, PLAIN, 3, 0, 20),
                (1, PLAIN, 0, 0, 20),
                (1, DRAGON, 0, 1, 20),
                (1, CONSTRUCT, 0, 2, 20),
                (1, FORT, 0, 3, 20),
            ];
            let (mut state, mut cards) = board("hunters_vengeance", level, seed, &units);
            cards[CONSTRUCT].unit_types = vec![UnitType::Ancient, UnitType::Hero];
            play(&mut state, &cards, None);
            assert_eq!(strengths(&state, &[(0, 1), (0, 2), (0, 3)]), [20 - damage, 20, 20]);
            seen.insert(strengths(&state, &[(3, 0), (0, 0)]));
        }
        assert_eq!(seen, HashSet::from([vec![20 - damage, 20], vec![20, 20 - damage]]));
    }
}

#[test]
fn iceflakes() {
    for level in 1..=5 {
        let (mut state, cards) = holding("iceflakes", level, 0);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(frozen(&state), [(4, 1)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 4, 1), cards[0].strength);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength);
    }
}

#[test]
fn icicle_burst() {
    for (level, damage) in levels([6, 7, 8, 10, 12]) {
        let units = [(1, PLAIN, 0, 1, 20), (0, PLAIN, 4, 0, 5), (1, FORT, 0, 2, 5)];
        let (mut state, cards) = board("icicle_burst", level, 0, &units);
        assert!(!can_target(&state, &cards, (4, 0)) && !can_target(&state, &cards, (0, 2)));
        play(&mut state, &cards, Some((0, 1)));
        assert_eq!((strength_at(&state, 0, 1), frozen(&state)), (20, vec![(0, 1)]));

        for (strength, mana) in [(20, 0), (damage, 1)] {
            let (mut state, cards) = board("icicle_burst", level, 0, &[(1, PLAIN, 0, 1, strength)]);
            state.board.unit_mut(0, 1).frozen = true;
            play(&mut state, &cards, Some((0, 1)));
            assert_eq!(strength_at(&state, 0, 1), strength - damage);
            assert_eq!(state.players[0].mana, 20 - cards[0].cost + mana);
        }
    }
}

#[test]
fn insightful_whisperers() {
    for (level, damage) in levels([1, 3, 4, 6, 7]) {
        for (friend, damage) in [(PLAIN, damage), (DRAGON, 0)] {
            let units = [(1, PLAIN, 1, 1, 20), (0, friend, 4, 3, 1)];
            let (state, _) = attack_with("insightful_whisperers", level, 3, &units);
            assert_eq!(strength_at(&state, 1, 1), 17 - damage);
        }
    }
}

#[test]
fn joust_champions() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        for target in [PLAIN, FORT] {
            let (state, _) = attack_with("joust_champions", level, 3, &[(1, target, 1, 1, 20)]);
            assert_eq!(strength_at(&state, 1, 1), 17 - damage);
        }
        assert_eq!(base_damage_from("joust_champions", level), 3);
    }
}

#[test]
fn kindreds_grace() {
    for (level, (strength, other)) in (1..=5).zip([(7, 2), (8, 3), (8, 4), (10, 5), (12, 6)]) {
        let units = [(0, PLAIN, 2, 1, 1), (0, PLAIN, 4, 0, 1), (0, DRAGON, 4, 3, 1), (1, PLAIN, 0, 0, 1)];
        let (mut state, mut cards) = board("kindreds_grace", level, 0, &units);
        // Both being Heroes isn't enough
        cards[PLAIN].unit_types = vec![UnitType::Knight, UnitType::Hero];
        cards[DRAGON].unit_types = vec![UnitType::Dragon, UnitType::Hero];
        play(&mut state, &cards, Some((2, 1)));
        assert_eq!(strengths(&state, &[(2, 1), (4, 0), (4, 3), (0, 0)]), [1 + strength, 1 + other, 1, 1]);
    }
}

#[test]
fn leafpatters() {
    for level in 1..=5 {
        for (friend, bonus) in [(PLAIN, 0), (FORT, 3)] {
            let (mut state, cards) = board("leafpatters", level, 0, &[(0, friend, 4, 0, 1), (0, PLAIN, 2, 3, 1)]);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strength_at(&state, 2, 1), cards[0].strength + bonus);
        }
    }
}

#[test]
fn lich_summoners() {
    for (level, strength) in levels([3, 4, 5, 6, 7]) {
        let (state, cards) = attack_with("lich_summoners", level, 5, &[(1, PLAIN, 1, 1, 1)]);
        assert_eq!(strengths(&state, &[(1, 1), (2, 1)]), [4, strength]);
        assert_eq!(cards[state.board.get(2, 1).unwrap().card].unit_types, [UnitType::Undead]);
        // It has to survive the attack
        let (state, _) = attack_with("lich_summoners", level, 5, &[(1, PLAIN, 1, 1, 20)]);
        assert!(units_of(&state, 0).is_empty());
    }
}

#[test]
fn linked_golems() {
    for (level, strength) in levels([1, 2, 2, 3, 4]) {
        let mut seen = HashSet::new();
        for seed in 0..50 {
            let units = [(0, CONSTRUCT, 3, 1, 5), (0, CONSTRUCT, 4, 0, 5), (0, CONSTRUCT, 3, 0, 5)];
            let (mut state, cards) = board("linked_golems", level, seed, &units);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strength_at(&state, 4, 1), cards[0].strength + strength);
            seen.insert(strengths(&state, &[(3, 1), (4, 0), (3, 0)]));
        }
        assert_eq!(seen, HashSet::from([vec![5 + strength, 5, 5], vec![5, 5 + strength, 5]]));

        let (mut state, cards) = board("linked_golems", level, 0, &[(0, PLAIN, 3, 1, 5)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 1), (3, 1)]), [cards[0].strength, 5]);
    }
}

#[test]
fn ludic_matriarchs() {
    for (level, strength) in levels([1, 1, 2, 2, 3]) {
        let (mut state, cards) = board("ludic_matriarchs", level, 0, &[(0, DRAGON, 3, 1, 9)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 0), (4, 2), (2, 1), (3, 0), (3, 2)]), [strength; 5]);
        assert_eq!(units_of(&state, 0).len(), 7);

        for friend in [(0, DRAGON, 3, 0, 9), (0, PLAIN, 3, 1, 9)] {
            let (mut state, cards) = board("ludic_matriarchs", level, 0, &[friend]);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(units_of(&state, 0).len(), 2);
        }
    }
}

#[test]
fn marked_as_prey() {
    for (level, damage) in levels([6, 7, 8, 9, 11]) {
        for owner in [0, 1] {
            let units = [(owner, PLAIN, 2, 1, damage), (1, PLAIN, 0, 0, 5)];
            let (mut state, cards) = board("marked_as_prey", level, 0, &units);
            state.board.unit_mut(2, 1).poisoned = true;
            assert!(!can_target(&state, &cards, (0, 0)));
            play(&mut state, &cards, Some((2, 1)));
            let raven = state.board.get(2, 1).unwrap();
            assert_eq!((raven.owner, raven.strength), (0, damage));
            assert_eq!(cards[raven.card].unit_types, [UnitType::Raven]);
        }
        let (mut state, cards) = board("marked_as_prey", level, 0, &[(1, PLAIN, 2, 1, damage + 1)]);
        state.board.unit_mut(2, 1).poisoned = true;
        play(&mut state, &cards, Some((2, 1)));
        assert_eq!((strength_at(&state, 2, 1), units_of(&state, 0).len()), (1, 0));
    }
}

#[test]
fn martyr_spongers() {
    for (level, (damage, count)) in (1..=5).zip([(1, 1), (1, 2), (1, 2), (2, 3), (2, 3)]) {
        // The friends are Martyr Spongers too, but they've lost their abilities. The base takes what was really dealt.
        for (friends, strength, total) in [(3, 10, damage * count), (3, 1, count), (1, 10, damage), (0, 0, 0)] {
            let mut units = vec![(0, 0, 3, 1, 10), (0, PLAIN, 3, 3, 10), (0, FORT, 4, 1, 10)];
            units.extend((0..friends).map(|i| (0, 0, 4, [0, 2, 3][i], strength)));
            let (mut state, cards) = board("martyr_spongers", level, 0, &units);
            for col in [0, 2, 3] {
                if state.board.get(4, col).is_some() {
                    state.board.unit_mut(4, col).disabled = true;
                }
            }
            let health = state.players[1].base_health;
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(health - state.players[1].base_health, total);
            let left: i32 = units_of(&state, 0).iter().map(|unit| unit.strength).sum();
            assert_eq!(left, 30 + friends as i32 * strength - total);
            assert_eq!(strengths(&state, &[(2, 1), (2, 3), (4, 1)]), [10, 10, 10]);
        }
    }
}

#[test]
fn mech_workshop() {
    for (level, strength) in levels([2, 3, 4, 5, 6]) {
        // The new unit moves right away
        let (mut state, cards) = board("mech_workshop", level, 0, &[(0, 0, 4, 1, 5)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(4, 1), (3, 1), (2, 1)]), [5, 0, strength]);
        assert_eq!(cards[state.board.get(2, 1).unwrap().card].unit_types, [UnitType::Construct]);
    }
}

#[test]
fn mechanical_workers() {
    for (level, (workshop, construct)) in (1..=5).zip([(5, 2), (5, 3), (6, 4), (7, 5), (8, 6)]) {
        let (mut state, cards) = board("mechanical_workers", level, 0, &[(0, PLAIN, 3, 3, 1)]);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strength_at(&state, 4, 1), workshop);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(4, 1), (2, 1), (1, 1)]), [workshop, construct, cards[0].strength]);

        let (mut state, cards) = board("mechanical_workers", level, 0, &[(0, PLAIN, 3, 3, 1), (0, PLAIN, 4, 1, 1)]);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strength_at(&state, 4, 1), 1);
    }
}

#[test]
fn melodious_sisters() {
    for (level, damage) in levels([4, 5, 6, 7, 8]) {
        for (attacked_confused, damage) in [(true, damage), (false, 0)] {
            // The enemy behind the Sisters is too far from the unit they attack
            let units = [
                (0, 0, 2, 1, 3),
                (1, PLAIN, 1, 1, 20),
                (1, PLAIN, 0, 0, 20),
                (1, FORT, 2, 2, 20),
                (1, PLAIN, 3, 1, 20),
                (0, PLAIN, 2, 0, 20),
            ];
            let (mut state, cards) = board("melodious_sisters", level, 0, &units);
            state.board.unit_mut(1, 1).confused = attacked_confused;
            let health = state.players[1].base_health;
            start_turn_of(&mut state, &cards, 0);
            let after = strengths(&state, &[(1, 1), (0, 0), (2, 2), (3, 1)]);
            assert_eq!(after, [17, 20 - damage, 20 - damage, 20]);
            assert_eq!(state.players[1].base_health, health);
        }

        // The base is hit when the confused unit is next to it
        let (mut state, cards) = board("melodious_sisters", level, 0, &[(0, 0, 1, 1, 3), (1, PLAIN, 0, 1, 20)]);
        state.board.unit_mut(0, 1).confused = true;
        let health = state.players[1].base_health;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((state.players[1].base_health, strength_at(&state, 0, 1)), (health - damage, 17));
    }
}

#[test]
fn midwinter_chaos() {
    for (level, (damage, limit)) in (1..=5).zip([(3, 4), (4, 5), (5, 6), (6, 7), (7, 9)]) {
        let units = [
            (1, PLAIN, 0, 0, 20),
            (1, PLAIN, 0, 1, limit),
            (1, PLAIN, 0, 2, limit + 1),
            (1, FORT, 0, 3, 1),
            (0, PLAIN, 4, 0, 1),
            (0, PLAIN, 4, 1, 20),
        ];
        let (mut state, cards) = board("midwinter_chaos", level, 0, &units);
        state.board.unit_mut(0, 0).frozen = true;
        state.board.unit_mut(4, 1).frozen = true;
        play(&mut state, &cards, None);
        let after = strengths(&state, &[(0, 0), (0, 1), (0, 2), (4, 1)]);
        assert_eq!(after, [20 - damage, limit, limit + 1, 20]);
        assert_eq!(frozen(&state), [(0, 0), (0, 1), (4, 1)]);
    }
}

#[test]
fn minion_launchers() {
    for (level, damage) in levels([1, 2, 2, 3, 3]) {
        // The unit on the other side is a Hero, so it's never picked
        let sides = [(0, PLAIN, 3, 0, 20), (0, CONSTRUCT, 3, 2, 20), (1, PLAIN, 1, 1, 20)];
        for (enemies, base) in [(1, 20), (0, 20 - damage)] {
            let (mut state, mut cards) = board("minion_launchers", level, 0, &sides[..2 + enemies]);
            cards[CONSTRUCT].unit_types.push(UnitType::Hero);
            play(&mut state, &cards, Some((3, 1)));
            assert_eq!(strengths(&state, &[(3, 0), (3, 2)]), [20 - damage, 20]);
            assert_eq!(strength_at(&state, 1, 1), if enemies == 1 { 20 - damage } else { 0 });
            assert_eq!(state.players[1].base_health, base);
        }

        // Two tiles away is too far
        let (mut state, cards) = board("minion_launchers", level, 0, &[(0, PLAIN, 3, 3, 20), (1, PLAIN, 1, 1, 20)]);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strengths(&state, &[(3, 3), (1, 1)]), [20, 20]);
    }
}

#[test]
fn moments_peace() {
    for (level, strength) in levels([4, 5, 6, 7, 8]) {
        for target in [PLAIN, FORT] {
            let units = [
                (0, target, 2, 1, 5),
                (1, PLAIN, 1, 0, 5),
                (1, FORT, 1, 1, 5),
                (0, PLAIN, 3, 1, 5),
                (1, PLAIN, 0, 1, 5),
            ];
            let (mut state, cards) = board("moments_peace", level, 0, &units);
            assert!(!can_target(&state, &cards, (1, 0)));
            play(&mut state, &cards, Some((2, 1)));
            assert_eq!((strength_at(&state, 2, 1), frozen(&state)), (5 + strength, vec![(1, 0)]));
        }
    }
}

#[test]
fn moonlit_aerie() {
    for (level, strength) in levels([1, 1, 2, 2, 3]) {
        let units = [(0, 0, 4, 1, 5), (0, SATYR, 3, 3, 5), (0, PLAIN, 3, 0, 5), (1, SATYR, 0, 0, 5)];
        let (mut state, cards) = board("moonlit_aerie", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(2, 3), (2, 0), (0, 0)]), [5 + strength, 5, 5]);
    }
}

#[test]
fn mystwives() {
    for (level, strength) in levels([4, 5, 6, 7, 8]) {
        for (friend, bonus) in [(3, 0), (4, strength)] {
            let units = [(0, PLAIN, 3, 1, friend), (0, PLAIN, 3, 0, 20), (0, FORT, 4, 0, 20)];
            let (mut state, cards) = board("mystwives", level, 0, &units);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strength_at(&state, 4, 1), 3 + bonus);
        }
    }
}

#[test]
fn needle_blast() {
    for (level, (damage, count)) in (1..=5).zip([(2, 2), (2, 3), (3, 3), (3, 4), (4, 4)]) {
        let mut hit = [0; 5];
        for seed in 0..200 {
            let enemies = [(1, PLAIN, 0, 0, 20), (1, PLAIN, 0, 1, 20), (1, FORT, 0, 2, 20), (1, PLAIN, 3, 3, 20)];
            let (mut state, cards) = board("needle_blast", level, seed, &enemies);
            play(&mut state, &cards, None);
            let mut after = strengths(&state, &[(0, 0), (0, 1), (0, 2), (3, 3)]);
            after.push(state.players[1].base_health);
            assert!(after.iter().all(|&left| left == 20 || left == 20 - damage), "{after:?}");
            assert_eq!(after.iter().filter(|&&left| left < 20).count(), count);
            for i in 0..5 {
                hit[i] += (after[i] < 20) as i32;
            }
        }
        // Every enemy is equally likely, and the base is one of them
        assert!(hit.iter().all(|&times| (times - 40 * count as i32).abs() < 35), "{hit:?}");
    }
}

#[test]
fn noble_vigilantes() {
    for level in 1..=5 {
        for target in [PLAIN, FORT] {
            let units = [(1, target, 1, 1, 20), (0, PLAIN, 4, 3, 4), (0, PLAIN, 4, 0, 6), (0, FORT, 4, 1, 1)];
            let (state, _) = attack_with("noble_vigilantes", level, 3, &units);
            assert_eq!(strength_at(&state, 1, 1), 17 - 4);
            // It doesn't count itself
            let (state, _) = attack_with("noble_vigilantes", level, 3, &units[..1]);
            assert_eq!(strength_at(&state, 1, 1), 17);
        }
    }
}

#[test]
fn obelisk_of_souls() {
    for (level, amounts) in (1..=5).zip([[1, 1], [1, 1], [1, 2], [2, 2], [2, 2]]) {
        let mut seen = HashSet::new();
        for seed in 0..20 {
            let units = [(0, 0, 4, 3, 3), (1, PLAIN, 0, 0, 20), (1, PLAIN, 0, 1, 19), (1, FORT, 0, 2, 30)];
            let (mut state, cards) = board("obelisk_of_souls", level, seed, &units);
            start_turn_of(&mut state, &cards, 0);
            let drained = strength_at(&state, 4, 3) - 3;
            assert_eq!(strengths(&state, &[(0, 0), (0, 1), (0, 2)]), [20 - drained, 19, 30]);
            seen.insert(drained);
        }
        assert_eq!(seen, HashSet::from(amounts));
    }
}

#[test]
fn obsidian_butchers() {
    for level in 1..=5 {
        let units = [(0, PLAIN, 4, 3, 1), (1, PLAIN, 0, 3, 1), (1, PLAIN, 0, 0, 2), (1, FORT, 0, 2, 1)];
        let (mut state, cards) = board("obsidian_butchers", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 3), (0, 3), (0, 0), (0, 2)]), [0, 0, 2, 1]);
        assert_eq!(strength_at(&state, 2, 1), cards[0].strength + 2);
    }
}

#[test]
fn olf_the_hammer() {
    for (level, strength) in levels([3, 3, 4, 4, 5]) {
        for (row, bonus) in [(4, strength), (3, 0)] {
            let (mut state, cards) = board("olf_the_hammer", level, 0, &[(0, PLAIN, 2, 3, 1)]);
            play(&mut state, &cards, Some((row, 1)));
            assert_eq!((state.players[0].base_health, state.players[1].base_health), (20 + bonus, 20));
        }
    }
}

#[test]
fn orgone_leechers() {
    for level in 1..=5 {
        // The helpers are Leechers too, but they've lost their abilities
        for (helpers, lost) in [(0, 3), (1, 1), (2, 0)] {
            let mut units = vec![(0, 0, 2, 1, 3), (1, PLAIN, 1, 1, 20), (1, PLAIN, 0, 1, 20), (0, PLAIN, 4, 0, 1)];
            units.extend((0..helpers).map(|i| (0, 0, 4, 2 + i, 5)));
            let (mut state, cards) = board("orgone_leechers", level, 0, &units);
            for i in 0..helpers {
                state.board.unit_mut(4, 2 + i).disabled = true;
            }
            state.players[0].max_mana = 10;
            start_turn_of(&mut state, &cards, 0);
            assert_eq!((state.players[0].mana, frozen(&state)), (10 - lost, vec![(1, 1)]));
        }

        // It costs mana even with nothing in front, but never goes below 0
        let (mut state, cards) = board("orgone_leechers", level, 0, &[(0, 0, 3, 1, 3)]);
        state.players[0].max_mana = 2;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((state.players[0].mana, strength_at(&state, 2, 1)), (0, 3));
    }
}

#[test]
fn original_blueprints() {
    for (level, strength) in levels([1, 1, 2, 2, 3]) {
        let units = [(0, 0, 3, 1, 4), (0, PLAIN, 4, 1, 1), (0, PLAIN, 4, 3, 1), (0, FORT, 4, 2, 1)];
        let (mut state, cards) = board("original_blueprints", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(2, 1), (3, 1), (3, 3), (4, 2)]), [4, 1 + strength, 1, 1]);
    }
}

#[test]
fn overchargers() {
    for (level, damage) in levels([1, 1, 2, 2, 3]) {
        let (mut state, cards) = holding("overchargers", level, 0);
        spawn_unit(&mut state, 0, FORT, 3, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 2, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 1, 1, 20);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!((strength_at(&state, 2, 1), strength_at(&state, 1, 1)), (20 - damage, 20));
        assert_eq!(strength_at(&state, 3, 1), 20);

        // The damage comes before the move, so this enemy is gone in time
        let (mut state, cards) = holding("overchargers", level, 0);
        spawn_unit(&mut state, 1, PLAIN, 3, 1, damage);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength);

        // With nothing in the way, the enemy base is hit
        let (mut state, cards) = holding("overchargers", level, 0);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(state.players[1].base_health, 20 - damage);
    }
}

#[test]
fn ozone_purifiers() {
    for level in 1..=5 {
        for seed in 0..10 {
            // (4, 0) is already at the edge, so it's always the other one
            let units = [(1, PLAIN, 3, 1, 5), (1, PLAIN, 4, 0, 6), (1, FORT, 4, 2, 7)];
            let (mut state, cards) = board("ozone_purifiers", level, seed, &units);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strengths(&state, &[(0, 1), (4, 0), (4, 2)]), [5, 6, 7]);
        }
        let (mut state, cards) = board("ozone_purifiers", level, 0, &[(1, PLAIN, 4, 1, 5), (0, FORT, 4, 3, 7)]);
        play(&mut state, &cards, Some((4, 0)));
        assert_eq!(strengths(&state, &[(4, 1), (4, 2), (4, 3)]), [0, 5, 7]);
    }
}

#[test]
fn pan_heralds() {
    for (level, strength) in levels([1, 1, 2, 2, 3]) {
        let units = [(0, PLAIN, 3, 0, 5), (0, PLAIN, 4, 2, 5), (0, PLAIN, 2, 3, 5), (0, FORT, 3, 2, 5)];
        let (mut state, cards) = board("pan_heralds", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        let after = strengths(&state, &[(3, 0), (4, 2), (2, 3), (3, 2), (4, 1)]);
        assert_eq!(after, [5 + strength, 5 + strength, 5, 5, cards[0].strength]);
    }
}

#[test]
fn personal_servers() {
    for (level, strength) in levels([3, 3, 3, 4, 5]) {
        let mut lucky = HashSet::new();
        for seed in 0..100 {
            let (mut state, cards) = holding("personal_servers", level, seed);
            spawn_unit(&mut state, 0, PLAIN, 2, 2, 5);
            spawn_unit(&mut state, 0, PLAIN, 4, 3, 5);
            spawn_unit(&mut state, 0, FORT, 4, 2, 5);
            spawn_unit(&mut state, 1, PLAIN, 0, 3, 5);
            play(&mut state, &cards, Some((4, 0)));
            let units = (strength_at(&state, 2, 2), strength_at(&state, 4, 3));
            assert!(units == (5 + strength, 5) || units == (5, 5 + strength), "{units:?}");
            assert_eq!((strength_at(&state, 4, 2), strength_at(&state, 0, 3)), (5, 5));
            assert_eq!(strength_at(&state, 3, 0), cards[0].strength);
            lucky.insert(units);
        }
        assert_eq!(lucky.len(), 2);

        // It can't pick itself
        let (mut state, cards) = holding("personal_servers", level, 0);
        play(&mut state, &cards, Some((4, 0)));
        assert_eq!(strength_at(&state, 3, 0), cards[0].strength);
    }
}

#[test]
fn plague_monarchs() {
    for (level, drained) in levels([1, 2, 2, 3, 3]) {
        // The second one can't use its own ability, but the first one makes it drain
        let units = [
            (0, 0, 3, 0, 5),
            (0, 0, 3, 3, 5),
            (0, PLAIN, 4, 2, 5),
            (1, PLAIN, 2, 1, 20),
            (1, PLAIN, 2, 2, 20),
            (1, PLAIN, 3, 1, 20),
        ];
        let (mut state, cards) = board("plague_monarchs", level, 0, &units);
        state.board.unit_mut(3, 3).disabled = true;
        state.board.unit_mut(2, 1).poisoned = true;
        state.board.unit_mut(2, 2).poisoned = true;
        start_turn_of(&mut state, &cards, 0);
        let after = strengths(&state, &[(2, 0), (2, 3), (2, 1), (2, 2), (3, 1), (3, 2)]);
        assert_eq!(after, [5 + drained, 5 + drained, 20 - drained, 20 - drained, 20, 5]);
    }
}

#[test]
fn potion_of_growth() {
    for (level, strength) in levels([4, 5, 6, 7, 8]) {
        let (mut state, cards) = board("potion_of_growth", level, 0, &[(0, PLAIN, 3, 1, 1), (1, PLAIN, 0, 1, 1)]);
        assert!(!can_target(&state, &cards, (0, 1)));
        play(&mut state, &cards, Some((3, 1)));
        let unit = state.board.get(3, 1).unwrap();
        assert_eq!((unit.strength, unit.vitalized), (1 + strength, true));
    }
}

#[test]
fn powder_tower() {
    for (level, damage) in levels([2, 2, 3, 3, 4]) {
        let units = [(0, 0, 4, 1, 5), (0, FORT, 3, 3, 20), (1, PLAIN, 0, 0, 20), (1, FORT, 2, 2, 20)];
        let (mut state, cards) = board("powder_tower", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        let after = strengths(&state, &[(4, 1), (3, 3), (0, 0), (2, 2)]);
        assert_eq!(after, [0, 20, 20 - damage, 20 - damage]);
        assert_eq!((state.players[0].base_health, state.players[1].base_health), (20, 20 - damage));
    }
}

#[test]
fn pricey_freedom() {
    for (level, limit) in levels([5, 7, 9, 11, 13]) {
        let units = [(0, PLAIN, 4, 1, limit), (0, PLAIN, 4, 0, limit + 1), (0, FORT, 4, 3, 5)];
        let (mut state, cards) = board("pricey_freedom", level, 0, &units);
        assert!(can_target(&state, &cards, (4, 1)));
        assert!(!can_target(&state, &cards, (4, 0)) && !can_target(&state, &cards, (4, 3)));
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 1), (1, 1), (4, 0), (4, 3)]), [0, limit, 0, 5]);

        // The furthest tile is taken, so it lands one short
        let units = [(0, PLAIN, 4, 1, 5), (0, PLAIN, 4, 0, 5), (1, PLAIN, 1, 1, 5), (1, PLAIN, 3, 1, 5)];
        let (mut state, cards) = board("pricey_freedom", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 1), (2, 1), (1, 1), (4, 0)]), [5, 5, 5, 0]);

        // It can't be played without a second unit, or without an empty tile to land on
        let (state, cards) = board("pricey_freedom", level, 0, &[(0, PLAIN, 4, 1, 5), (0, FORT, 4, 0, 5)]);
        assert!(!can_target(&state, &cards, (4, 1)));
        let units = [
            (0, PLAIN, 4, 1, 5),
            (0, PLAIN, 0, 1, 5),
            (1, FORT, 3, 1, 5),
            (1, FORT, 2, 1, 5),
            (1, FORT, 1, 1, 5),
        ];
        let (state, cards) = board("pricey_freedom", level, 0, &units);
        assert!(!can_target(&state, &cards, (4, 1)) && !can_target(&state, &cards, (0, 1)));
    }
}

#[test]
fn prime_oracle_bragda() {
    for (level, count) in (1..=5).zip([3, 3, 4, 4, 4]) {
        let mut units = vec![(0, 0, 3, 1, 10), (0, PLAIN, 2, 3, 9), (0, FORT, 2, 2, 1), (1, PLAIN, 0, 0, 1)];
        units.extend((0..4).map(|col| (0, PLAIN, 4, col, 1)));
        units.push((0, PLAIN, 3, 0, 1));
        let (mut state, cards) = board("prime_oracle_bragda", level, 0, &units);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strengths(&state, &[(3, 1), (2, 3), (2, 2), (0, 0)]), [5, 9, 1, 1]);
        let mut weaker = strengths(&state, &[(4, 0), (4, 1), (4, 2), (4, 3), (3, 0)]);
        weaker.sort();
        assert_eq!(weaker, [vec![1; 5 - count], vec![5; count]].concat());
    }
}

#[test]
fn project_ph03_nix() {
    for (level, strength) in levels([5, 6, 7, 8, 10]) {
        // It dies walking into a stronger unit, comes back, and waits at the base until next turn
        let (mut state, cards) = board("project_ph03_nix", level, 0, &[(0, 0, 2, 1, 3), (1, PLAIN, 1, 1, 20)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(4, 0), (4, 1), (4, 2), (4, 3)]).iter().sum::<i32>(), strength);
        assert_eq!((units_of(&state, 0).len(), strength_at(&state, 1, 1)), (1, 17));
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(3, 0), (3, 1), (3, 2), (3, 3)]).iter().sum::<i32>(), strength);

        // The same goes for dying on the other player's turn
        for row in 1..=3 {
            let (mut state, cards) = board("project_ph03_nix", level, 0, &[(0, 0, row, 1, 1)]);
            execute(&mut state, &cards, row, 1);
            assert_eq!(strengths(&state, &[(4, 0), (4, 1), (4, 2), (4, 3)]).iter().sum::<i32>(), strength);
        }
        for row in [0, 4] {
            let (mut state, cards) = board("project_ph03_nix", level, 0, &[(0, 0, row, 1, 1)]);
            execute(&mut state, &cards, row, 1);
            assert!(units_of(&state, 0).is_empty());
        }
    }
}

#[test]
fn quakefall_of_the_skies() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        let units = [
            (0, FORT, 3, 1, 20),
            (1, FORT, 3, 2, 20),
            (1, PLAIN, 2, 1, 20),
            (0, PLAIN, 4, 1, 20),
            (1, CONSTRUCT, 0, 0, 20),
            (1, PLAIN, 0, 1, 20),
        ];
        let (mut state, mut cards) = board("quakefall_of_the_skies", level, 0, &units);
        cards[CONSTRUCT].card_type = CardType::Structure;
        cards[CONSTRUCT].temple = true;
        play(&mut state, &cards, None);
        // The enemy fort is hit as a structure, and again for being next to the friendly one
        assert_eq!(strengths(&state, &[(3, 1), (3, 2)]), [20 - damage, 20 - 2 * damage]);
        assert_eq!(strengths(&state, &[(2, 1), (4, 1), (0, 0), (0, 1)]), [20 - damage, 20, 20, 20]);
    }
}

#[test]
fn rain_of_frogs() {
    for (level, count) in levels([3, 4, 5, 6, 7]) {
        let (mut state, cards) = board("rain_of_frogs", level, 0, &[(0, FORT, 3, 1, 9)]);
        play(&mut state, &cards, None);
        let toads: Vec<_> = units_of(&state, 0).into_iter().filter(|unit| unit.card != FORT).collect();
        assert_eq!(toads.len() as i32, count);
        assert!(toads.iter().all(|toad| toad.strength == 1 && cards[toad.card].unit_types == [UnitType::Toad]));
        assert_eq!(frontline(&state, 0), 3);

        // There are only four tiles to land on
        let (mut state, cards) = board("rain_of_frogs", level, 0, &[]);
        play(&mut state, &cards, None);
        assert_eq!(units_of(&state, 0).len() as i32, count.min(4));
    }
}

#[test]
fn reckless_rushers() {
    for level in 1..=5 {
        for (row, enemies) in [(2, vec![(1, PLAIN, 1, 1, 20)]), (0, vec![])] {
            let mut units = vec![(0, 0, row, 1, 3)];
            units.extend(enemies);
            let (mut state, cards) = board("reckless_rushers", level, 0, &units);
            let health = state.players[0].base_health;
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(state.players[0].base_health, health - 2);
        }
        let (mut state, cards) = board("reckless_rushers", level, 0, &[(0, 0, 2, 1, 3), (1, PLAIN, 1, 1, 20)]);
        state.players[0].base_health = 2;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(state.winner, Some(1));
    }
}

#[test]
fn restless_goats() {
    for (level, damage) in levels([1, 1, 2, 2, 3]) {
        let (mut state, cards) = holding("restless_goats", level, 0);
        spawn_unit(&mut state, 0, 0, 3, 1, 1);
        execute(&mut state, &cards, 3, 1);
        assert_eq!((state.players[0].base_health, state.players[1].base_health), (20 - damage, 20));

        // Hitting the enemy base destroys them too
        let (mut state, cards) = holding("restless_goats", level, 0);
        spawn_unit(&mut state, 0, 0, 0, 1, 4);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((state.players[0].base_health, state.players[1].base_health), (20 - damage, 20 - 4));

        // They can lose you the game
        let (mut state, cards) = holding("restless_goats", level, 0);
        spawn_unit(&mut state, 0, 0, 3, 1, 1);
        state.players[0].base_health = damage;
        execute(&mut state, &cards, 3, 1);
        assert_eq!(state.winner, Some(1));
    }
}

#[test]
fn retired_commanders() {
    for (level, (strength, most)) in (1..=5).zip([(1, 3), (2, 3), (3, 3), (4, 4), (5, 4)]) {
        let knights = [
            (0, PLAIN, 0, 0, 9),
            (0, PLAIN, 0, 3, 9),
            (0, PLAIN, 4, 0, 9),
            (0, PLAIN, 4, 3, 9),
            (0, PLAIN, 1, 1, 9),
        ];
        for count in [0, 2, 5] {
            let (mut state, cards) = board("retired_commanders", level, 0, &knights[..count]);
            spawn_unit(&mut state, 0, 0, 3, 1, 10);
            spawn_unit(&mut state, 0, DRAGON, 3, 2, 9);
            execute(&mut state, &cards, 3, 1);
            let new_units = units_of(&state, 0).into_iter().filter(|unit| ![0, PLAIN, DRAGON].contains(&unit.card));
            let new_strengths: Vec<i32> = new_units.map(|unit| unit.strength).collect();
            assert_eq!(new_strengths, vec![strength; count.min(most)]);
        }
    }
}

#[test]
fn rockworkers() {
    for (level, strength) in levels([5, 6, 7, 8, 9]) {
        let (mut state, cards) = board("rockworkers", level, 0, &[]);
        play(&mut state, &cards, Some((4, 1)));
        let units = units_of(&state, 0);
        let forts: Vec<_> = units.iter().filter(|unit| cards[unit.card].card_type == CardType::Structure).collect();
        assert_eq!((units.len(), forts.len(), forts[0].strength), (2, 1, strength));
    }
}

#[test]
fn scrapped_planners() {
    for (level, strength) in levels([2, 3, 4, 5, 6]) {
        for before in [6, 20] {
            let (mut state, cards) = board("scrapped_planners", level, 0, &[(0, 0, 3, 1, before)]);
            execute(&mut state, &cards, 3, 1);
            assert_eq!(strength_at(&state, 3, 1), strength);
        }
    }
}

#[test]
fn sharpfist_exiles() {
    for (level, strength) in levels([3, 3, 4, 4, 5]) {
        let (mut state, cards) = holding("sharpfist_exiles", level, 0);
        for (row, col) in [(0, 0), (0, 3), (1, 2)] {
            spawn_unit(&mut state, 1, PLAIN, row, col, 20);
        }
        spawn_unit(&mut state, 1, FORT, 0, 1, 20);
        spawn_unit(&mut state, 0, PLAIN, 4, 3, 20);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 3, 1), cards[0].strength + 3 * strength);
    }
}

#[test]
fn siege_assembly() {
    for (level, damage) in levels([2, 2, 3, 4, 5]) {
        let (mut state, cards) = holding("siege_assembly", level, 0);
        spawn_unit(&mut state, 0, 0, 4, 1, 5);
        spawn_unit(&mut state, 0, FORT, 3, 1, 20);
        spawn_unit(&mut state, 1, FORT, 2, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 1, 1, 20);
        spawn_unit(&mut state, 1, PLAIN, 3, 2, 20);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((strength_at(&state, 2, 1), strength_at(&state, 1, 1)), (20 - damage, 20));
        assert_eq!((strength_at(&state, 3, 1), strength_at(&state, 3, 2)), (20, 20));

        // With nothing in the way, the enemy base is hit
        let (mut state, cards) = holding("siege_assembly", level, 0);
        spawn_unit(&mut state, 0, 0, 4, 1, 5);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(state.players[1].base_health, 20 - damage);
    }
}

#[test]
fn siegebreakers() {
    for (level, damage) in levels([4, 5, 6, 7, 8]) {
        let (mut state, cards) = holding("siegebreakers", level, 0);
        // The friendly unit in front keeps them from moving
        spawn_unit(&mut state, 0, PLAIN, 2, 1, 20);
        spawn_unit(&mut state, 1, FORT, 2, 0, 20);
        spawn_unit(&mut state, 1, FORT, 4, 2, 20);
        spawn_unit(&mut state, 1, FORT, 0, 3, 20);
        spawn_unit(&mut state, 1, PLAIN, 2, 2, 20);
        spawn_unit(&mut state, 0, FORT, 4, 0, 20);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!((strength_at(&state, 2, 0), strength_at(&state, 4, 2)), (20 - damage, 20 - damage));
        assert_eq!((strength_at(&state, 0, 3), strength_at(&state, 2, 2), strength_at(&state, 4, 0)), (20, 20, 20));
    }
}

#[test]
fn siren_of_the_seas() {
    for level in 1..=5 {
        for (target, before, after) in [(PLAIN, 20, 1), (PLAIN, 1, 2), (FORT, 20, 17)] {
            let (state, _) = attack_with("siren_of_the_seas", level, 3, &[(1, target, 1, 1, before)]);
            assert_eq!(strength_at(&state, 1, 1), after);
        }
    }
}

#[test]
fn snowdrifts() {
    for level in 1..=5 {
        let units = [(1, PLAIN, 1, 1, 1), (1, PLAIN, 0, 0, 20), (1, FORT, 0, 1, 20), (1, PLAIN, 0, 2, 20)];
        let (state, _) = attack_with("snowdrifts", level, 6, &units);
        let mut after = strengths(&state, &[(0, 0), (0, 1), (0, 2)]);
        after.sort();
        assert_eq!((after, strength_at(&state, 1, 1)), (vec![15, 15, 20], 5));
    }
}

#[test]
fn snowmasons() {
    for (level, strength) in levels([3, 4, 5, 6, 8]) {
        let mut seen = HashSet::new();
        for seed in 0..50 {
            let units = [
                (0, 0, 3, 1, 1),
                (0, PLAIN, 4, 1, 1),
                (0, PLAIN, 2, 0, 1),
                (0, PLAIN, 1, 1, 1),
                (0, FORT, 3, 0, 1),
                (1, PLAIN, 3, 2, 1),
            ];
            let (mut state, cards) = board("snowmasons", level, seed, &units);
            execute(&mut state, &cards, 3, 1);
            assert_eq!(strength_at(&state, 4, 1) + strength_at(&state, 2, 0), 2 + strength);
            assert_eq!(strengths(&state, &[(1, 1), (3, 0), (3, 2)]), [1, 1, 1]);
            seen.insert(strength_at(&state, 4, 1));
        }
        assert!(seen.len() > 2);
    }
}

#[test]
fn soap_cleanse() {
    for (level, strength) in levels([1, 2, 3, 4, 5]) {
        let units = [(0, PLAIN, 4, 0, 5), (1, PLAIN, 0, 0, 5), (0, PLAIN, 4, 1, 5)];
        let (mut state, cards) = board("soap_cleanse", level, 0, &units);
        state.board.unit_mut(4, 0).poisoned = true;
        state.board.unit_mut(0, 0).poisoned = true;
        play(&mut state, &cards, None);
        assert_eq!(strengths(&state, &[(4, 0), (0, 0), (4, 1)]), [5 + strength, 5 + strength, 5]);
        assert!(poisoned(&state).is_empty());
        assert!(state.board.get(4, 0).unwrap().vitalized && !state.board.get(4, 1).unwrap().vitalized);
    }
}

#[test]
fn soulcrushers() {
    for level in 1..=5 {
        // Destroying the unit first means there's no fight, so nothing is lost
        for (target, before, after) in [(PLAIN, 2, 3), (PLAIN, 3, 0), (FORT, 2, 1)] {
            let (state, _) = attack_with("soulcrushers", level, 3, &[(1, target, 1, 1, before)]);
            assert_eq!(strength_at(&state, 1, 1), after);
        }
    }
}

#[test]
fn spare_dragonling() {
    for (level, strength) in levels([3, 4, 5, 6, 7]) {
        let mut lucky = HashSet::new();
        for seed in 0..100 {
            let (mut state, cards) = holding("spare_dragonling", level, seed);
            spawn_unit(&mut state, 0, 0, 3, 2, 1);
            spawn_unit(&mut state, 0, DRAGON, 2, 1, 5);
            spawn_unit(&mut state, 0, DRAGON, 4, 3, 5);
            spawn_unit(&mut state, 0, PLAIN, 4, 0, 5);
            spawn_unit(&mut state, 1, DRAGON, 0, 0, 5);
            execute(&mut state, &cards, 3, 2);
            let dragons = (strength_at(&state, 2, 1), strength_at(&state, 4, 3));
            assert!(dragons == (5 + strength, 5) || dragons == (5, 5 + strength), "{dragons:?}");
            assert_eq!((strength_at(&state, 4, 0), strength_at(&state, 0, 0)), (5, 5));
            lucky.insert(dragons);
        }
        assert_eq!(lucky.len(), 2);

        // A Dragon Hero is still a Dragon
        let (mut state, mut cards) = holding("spare_dragonling", level, 0);
        cards[PLAIN].unit_types = vec![UnitType::Dragon, UnitType::Hero];
        spawn_unit(&mut state, 0, 0, 3, 2, 1);
        spawn_unit(&mut state, 0, PLAIN, 4, 0, 5);
        execute(&mut state, &cards, 3, 2);
        assert_eq!(strength_at(&state, 4, 0), 5 + strength);
    }
}

#[test]
fn sparkly_kitties() {
    for level in 1..=5 {
        let mut seen = [0; 2];
        for seed in 0..200 {
            let units = [(0, PLAIN, 3, 3, 5), (0, FORT, 4, 3, 5), (1, PLAIN, 0, 3, 5)];
            let (mut state, cards) = board("sparkly_kitties", level, seed, &units);
            play(&mut state, &cards, Some((4, 1)));
            // One step to the side and then one forward
            let side = if state.board.get(3, 0).is_some() { 0 } else { 2 };
            assert_eq!(strength_at(&state, 3, side), cards[0].strength);
            seen[side as usize / 2] += 1;
            assert_eq!(confused(&state), [(3, 3)]);

            start_turn_of(&mut state, &cards, 0);
            assert_eq!(state.board.get(2, side).unwrap().card, 0);
        }
        assert!(seen.iter().all(|&count| (70..130).contains(&count)), "{seen:?}");
    }
}

#[test]
fn spellbinder_zhevana() {
    for (level, damage) in levels([4, 5, 6, 7, 8]) {
        let units = [
            (0, PLAIN, 3, 1, damage),
            (1, PLAIN, 2, 1, damage),
            (1, PLAIN, 1, 1, 20),
            (1, PLAIN, 0, 1, 20),
            (1, PLAIN, 0, 0, 1),
        ];
        let (mut state, cards) = board("spellbinder_zhevana", level, 0, &units);
        for (row, col) in [(3, 1), (2, 1), (1, 1), (0, 0)] {
            state.board.unit_mut(row, col).frozen = true;
        }
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 1), (2, 1), (1, 1), (0, 1), (0, 0)]), [0, 0, 20 - damage, 20, 1]);
        assert_eq!(state.players[0].mana, 20 - cards[0].cost + 8);
    }
}

#[test]
fn stoic_protectors() {
    for (level, count) in levels([1, 2, 2, 3, 4]) {
        let units = [
            (0, 0, 3, 1, 5),
            (1, PLAIN, 2, 0, 5),
            (1, PLAIN, 2, 2, 5),
            (1, PLAIN, 3, 0, 5),
            (1, PLAIN, 3, 2, 5),
            (1, FORT, 4, 0, 5),
            (1, PLAIN, 0, 0, 5),
            (0, PLAIN, 4, 1, 5),
        ];
        let (mut state, cards) = board("stoic_protectors", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        let disabled: Vec<Tile> = tiles_where(&state, |unit| unit.disabled);
        assert_eq!(disabled.len() as i32, count);
        assert!(disabled.iter().all(|tile| [(2, 0), (2, 2), (3, 0), (3, 2)].contains(tile)));
    }
}

#[test]
fn summon_militia() {
    for (level, strength) in levels([1, 2, 3, 4, 5]) {
        let mut seen = HashSet::new();
        for seed in 0..200 {
            let (mut state, cards) = board("summon_militia", level, seed, &[(0, FORT, 3, 1, 9)]);
            play(&mut state, &cards, None);
            for (row, col) in all_tiles() {
                if (row, col) != (3, 1) && state.board.get(row, col).is_some() {
                    assert_eq!(strength_at(&state, row, col), strength);
                    seen.insert((row, col));
                }
            }
            assert_eq!(units_of(&state, 0).len(), 2);
        }
        // Everywhere up to the front line, except the fort's own tile
        assert_eq!(seen.len(), 7);
        assert!(seen.iter().all(|&(row, _)| row >= 3));
    }
}

#[test]
fn sunbeam_serpents() {
    for level in 1..=5 {
        let units = [(0, DRAGON, 4, 0, 4), (0, DRAGON, 4, 3, 9), (0, PLAIN, 3, 3, 15), (1, DRAGON, 0, 3, 20)];
        for (count, gained) in [(4, 9), (0, 0)] {
            let (mut state, cards) = board("sunbeam_serpents", level, 0, &units[..count]);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strength_at(&state, 3, 1), cards[0].strength + gained);
        }
    }
}

#[test]
fn swarmcallers() {
    for (level, strength) in levels([2, 2, 3, 3, 3]) {
        let units = [(0, SATYR, 4, 0, 5), (0, SATYR, 4, 2, 5), (0, SATYR, 3, 0, 5), (0, PLAIN, 3, 1, 5)];
        let (mut state, cards) = board("swarmcallers", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 4, 1), cards[0].strength + 2 * strength);
    }
}

#[test]
fn sweetcap_kittens() {
    for level in 1..=5 {
        let units = [
            (1, PLAIN, 0, 1, 5),
            (1, PLAIN, 3, 1, 5),
            (1, FORT, 2, 1, 5),
            (0, PLAIN, 1, 1, 5),
            (1, PLAIN, 0, 0, 5),
        ];
        let (mut state, cards) = board("sweetcap_kittens", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(confused(&state), [(0, 1), (3, 1)]);
    }
}

#[test]
fn tegor_the_vengeful() {
    for (level, (strength, damage, spawned)) in
        (1..=5).zip([(6, 5, 4), (7, 6, 5), (8, 7, 6), (10, 8, 7), (12, 10, 8)])
    {
        let mut times = [0; 3];
        for seed in 0..300 {
            let units = [(0, 0, 3, 1, 1), (0, PLAIN, 2, 0, 20), (1, PLAIN, 0, 0, 20)];
            let (mut state, cards) = board("tegor_the_vengeful", level, seed, &units);
            execute(&mut state, &cards, 3, 1);
            let after = (strength_at(&state, 2, 0), strength_at(&state, 0, 0), state.players[1].base_health);
            let units = units_of(&state, 0);
            if let Some(dragon) = units.iter().find(|unit| unit.card != PLAIN) {
                assert_eq!((after, dragon.strength), ((20, 20, 20), spawned));
                assert_eq!(cards[dragon.card].unit_types, [UnitType::Dragon]);
                times[0] += 1;
            } else if after == (20 + strength, 20, 20) {
                times[1] += 1;
            } else {
                assert!(after == (20, 20 - damage, 20) || after == (20, 20, 20 - damage), "{after:?}");
                times[2] += 1;
            }
        }
        assert!(times.iter().all(|&count| (70..130).contains(&count)), "{times:?}");
    }
}

#[test]
fn temple_guardians() {
    for (level, strength) in levels([5, 6, 7, 8, 9]) {
        let (mut state, cards) = board("temple_guardians", level, 0, &[]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 0), (4, 2), (4, 3)]), [strength; 3]);
        assert_eq!(units_of(&state, 0).len(), 4);

        for (temple, spawned) in [(true, strength), (false, 0)] {
            let (mut state, mut cards) = board("temple_guardians", level, 0, &[(0, FORT, 2, 1, 9)]);
            cards[FORT].temple = temple;
            play(&mut state, &cards, Some((3, 1)));
            assert_eq!(strengths(&state, &[(1, 1), (2, 0), (2, 2)]), [spawned; 3]);
            assert_eq!(strengths(&state, &[(3, 0), (3, 2), (4, 1)]), [0; 3]);
        }
    }
}

#[test]
fn temple_of_focus() {
    for level in 1..=5 {
        let units = [
            (0, 0, 4, 1, 5),
            (0, PLAIN, 3, 1, 5),
            (0, PLAIN, 4, 0, 5),
            (1, PLAIN, 0, 1, 5),
        ];
        let (mut state, cards) = board("temple_of_focus", level, 0, &units);
        state.board.unit_mut(3, 1).confused = true;
        state.board.unit_mut(0, 1).confused = true;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(1, 1), (3, 0), (0, 1)]), [5, 5, 5]);
        assert_eq!(confused(&state), [(0, 1)]);
    }

    // The extra move only lasts for one turn, and "before moving" abilities go off for each move
    let cards = load(&["temple_of_focus:1", "gathering_troupe:1"].map(String::from));
    let mut state = GameState::new(0, Rng::new(0));
    spawn_unit(&mut state, 0, 0, 4, 1, 5);
    spawn_unit(&mut state, 0, 1, 3, 1, 5);
    let satyrs = |state: &GameState| units_of(state, 0).iter().filter(|unit| unit.card > 1).count();
    start_turn_of(&mut state, &cards, 0);
    assert_eq!((strength_at(&state, 1, 1), satyrs(&state)), (5, 2));

    // Without its Temple, the unit goes back to one move
    let mut state = GameState::new(0, Rng::new(0));
    spawn_unit(&mut state, 0, 1, 4, 1, 5);
    state.board.unit_mut(4, 1).extra_movement = 1;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!((strength_at(&state, 2, 1), satyrs(&state)), (5, 2));
    start_turn_of(&mut state, &cards, 0);
    assert_eq!((strength_at(&state, 1, 1), satyrs(&state)), (5, 3));
}

#[test]
fn temple_of_life() {
    for (level, (count, copy_strength)) in (1..=5).zip([(1, 1), (1, 1), (2, 2), (2, 3), (2, 4)]) {
        let mut landed = HashSet::new();
        for seed in 0..20 {
            let units = [(0, 0, 3, 1, 9), (0, PLAIN, 4, 0, 1), (0, PLAIN, 4, 2, 1), (0, PLAIN, 4, 3, 1)];
            let (mut state, cards) = board("temple_of_life", level, seed, &units);
            start_turn_of(&mut state, &cards, 0);
            // A vitalized unit gains 1 strength as it moves
            assert_eq!(strengths(&state, &[(3, 0), (3, 2), (3, 3)]).iter().sum::<i32>(), 3 + count);

            // Only one copy, because the new Temple waits until next turn
            let temples = units_of(&state, 0).into_iter().filter(|unit| unit.card == 0);
            assert_eq!(temples.map(|unit| unit.strength).sum::<i32>(), 9 + copy_strength);
            if strength_at(&state, 2, 1) > 0 {
                assert_eq!(frontline(&state, 0), 2);
                landed.insert(2);
            } else {
                assert_eq!(strength_at(&state, 4, 1), copy_strength);
                landed.insert(4);
            }

            state.board.remove(3, 1);
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(units_of(&state, 0).into_iter().filter(|unit| unit.card == 0).count(), 2);
        }
        assert_eq!(landed, HashSet::from([2, 4]));
    }
}

#[test]
fn temple_of_space() {
    for (level, count) in levels([2, 3, 4, 6, 8]) {
        // Units of both players surround the old temple at (1, 1), and the new one is 2 rows and 1 column away
        let around = surrounding_tiles(1, 1);
        let mut units = vec![(0, 0, 1, 1, 9)];
        for (i, &(row, col)) in around.iter().enumerate() {
            units.push((i % 2, PLAIN, row, col, 10 + i as i32));
        }
        let (mut state, cards) = board("temple_of_space", level, 0, &units);
        play(&mut state, &cards, Some((3, 2)));
        let mut teleported = 0;
        for (row, col) in all_tiles() {
            let i = strength_at(&state, row, col) - 10;
            if i >= 0 {
                let (old_row, old_col) = around[i as usize];
                assert!([(old_row, old_col), (old_row + 2, old_col + 1)].contains(&(row, col)));
                teleported += i32::from((row, col) != (old_row, old_col));
            }
        }
        assert_eq!((teleported, units_of(&state, 0).len() + units_of(&state, 1).len()), (count, 9));
        assert_eq!(strengths(&state, &[(1, 1), (3, 2)]), [0, cards[0].strength]);
        assert!(state.players[0].hand.is_empty());
        // The front line stays put until the turn ends
        assert_eq!(frontline(&state, 0), 1);

        let units = [(0, 0, 3, 1, 9), (0, FORT, 4, 1, 5), (1, PLAIN, 3, 0, 6)];
        let (mut state, cards) = board("temple_of_space", level, 0, &units);
        play(&mut state, &cards, Some((3, 2)));
        // Structures don't teleport, and the unit's new tile was still taken by the old temple
        assert_eq!(strengths(&state, &[(3, 1), (4, 1), (3, 0)]), [0, 5, 6]);
    }
}

#[test]
fn temple_of_the_heart() {
    for (level, moved) in levels([1, 1, 1, 2, 2]) {
        for (before, after) in [
            ([20, 10], [20 - moved, 10 + moved]),
            ([10, 20], [10 + moved, 20 - moved]),
            ([10, 10], [10, 10]),
            ([1, 2], [2, 1]),
        ] {
            let (mut state, cards) = board("temple_of_the_heart", level, 0, &[(0, 0, 4, 1, 5)]);
            assert!(cards[0].temple);
            state.players[0].base_health = before[0];
            state.players[1].base_health = before[1];
            start_turn_of(&mut state, &cards, 0);
            assert_eq!([state.players[0].base_health, state.players[1].base_health], after);
            assert_eq!(state.winner, None);
        }
    }
}

#[test]
fn terrific_slayers() {
    for (level, damage) in levels([5, 6, 7, 8, 10]) {
        for (target, damage) in [(DRAGON, damage), (PLAIN, 0)] {
            let (state, _) = attack_with("terrific_slayers", level, 3, &[(1, target, 1, 1, 20)]);
            assert_eq!(strength_at(&state, 1, 1), 17 - damage);
        }
    }
}

#[test]
fn terrifying_behemoths() {
    for (level, amount) in levels([1, 1, 2, 2, 2]) {
        // Primal and Knight make two types
        let units = [
            (0, FORT, 3, 1, 9),
            (0, PLAIN, 4, 3, 9),
            (1, PLAIN, 3, 0, 20),
            (1, PLAIN, 3, 2, 2 * amount),
            (1, PLAIN, 2, 0, 20),
        ];
        let (mut state, cards) = board("terrifying_behemoths", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 0), (3, 2), (2, 0)]), [20 - 2 * amount, 0, 20]);
        assert_eq!(units_of(&state, 1).len(), 2);
    }
}

#[test]
fn the_hearth() {
    for (level, strength) in levels([2, 3, 3, 4, 5]) {
        let mut seen = HashSet::new();
        for seed in 0..50 {
            let units = [(0, 0, 4, 1, 5), (0, FORT, 3, 3, 5), (0, PLAIN, 2, 0, 5), (1, PLAIN, 0, 2, 5)];
            let (mut state, cards) = board("the_hearth", level, seed, &units);
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(strengths(&state, &[(4, 1), (0, 2)]), [5, 5]);
            seen.insert(strengths(&state, &[(3, 3), (1, 0)]));
        }
        assert_eq!(seen, HashSet::from([vec![5 + strength, 5], vec![5, 5 + strength]]));
    }
}

#[test]
fn timber_alchemists() {
    for (level, strength) in levels([1, 2, 2, 3, 3]) {
        let units = [
            (0, 0, 2, 1, 5),
            (0, PLAIN, 4, 0, 5),
            (0, PLAIN, 4, 2, 5),
            (0, PLAIN, 4, 3, 5),
            (1, PLAIN, 0, 3, 5),
        ];
        let (mut state, cards) = board("timber_alchemists", level, 0, &units);
        for (row, col) in [(4, 0), (4, 2), (0, 3)] {
            state.board.unit_mut(row, col).poisoned = true;
        }
        state.board.unit_mut(4, 3).disabled = true;
        start_turn_of(&mut state, &cards, 0);
        // Two kinds of status, and nobody else is left with one
        let alchemists = state.board.get(1, 1).unwrap();
        assert_eq!(alchemists.strength, 5 + 2 * strength);
        assert!(alchemists.poisoned && alchemists.disabled);
        assert_eq!(poisoned(&state), [(0, 3), (1, 1)]);
        assert_eq!(strengths(&state, &[(3, 0), (3, 2), (3, 3)]), [5, 5, 5]);
        assert!(!state.board.get(3, 3).unwrap().disabled);

        // Both poison and vitality count, but the last one stolen stays
        let (mut state, cards) = board("timber_alchemists", level, 0, &units);
        state.board.unit_mut(4, 0).poisoned = true;
        state.board.unit_mut(4, 2).vitalized = true;
        start_turn_of(&mut state, &cards, 0);
        let alchemists = state.board.get(1, 1).unwrap();
        assert_eq!(alchemists.strength, 5 + 2 * strength);
        assert!(alchemists.vitalized && !alchemists.poisoned);

        // Stealing freeze uses up its move, and the friend moves instead
        let (mut state, cards) = board("timber_alchemists", level, 0, &units);
        state.board.unit_mut(4, 0).frozen = true;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(2, 1), (3, 0)]), [5 + strength, 5]);
        assert!(frozen(&state).is_empty());
    }
}

#[test]
fn toxic_sacrifice() {
    for (level, damage) in levels([2, 3, 4, 5, 6]) {
        let units = [
            (0, PLAIN, 2, 1, 5),
            (0, PLAIN, 3, 1, 10),
            (1, PLAIN, 1, 0, 10),
            (1, FORT, 1, 1, 10),
            (1, PLAIN, 0, 1, 10),
        ];
        let (mut state, cards) = board("toxic_sacrifice", level, 0, &units);
        assert!(!can_target(&state, &cards, (1, 0)));
        play(&mut state, &cards, Some((2, 1)));
        let after = strengths(&state, &[(2, 1), (3, 1), (1, 0), (1, 1), (0, 1)]);
        assert_eq!(after, [0, 10 - damage, 10 - damage, 10, 10]);
        assert_eq!(poisoned(&state), [(1, 0), (3, 1)]);
    }

    // The Toads from the unit it destroys aren't hit
    let cards = load(&["toxic_sacrifice:5", "azure_hatcher:5"].map(String::from));
    let mut state = GameState::new(0, Rng::new(0));
    state.players[0].mana = 20;
    state.players[0].hand = vec![0];
    spawn_unit(&mut state, 0, 1, 2, 1, 5);
    play(&mut state, &cards, Some((2, 1)));
    assert_eq!((units_of(&state, 0).len(), poisoned(&state).len()), (6, 0));
}

#[test]
fn trekking_aldermen() {
    for level in 1..=5 {
        let units = [(0, 0, 3, 1, 12), (1, PLAIN, 0, 0, 20), (1, PLAIN, 0, 3, 20), (1, FORT, 0, 1, 20)];
        let (mut state, cards) = board("trekking_aldermen", level, 0, &units);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strength_at(&state, 0, 0) + strength_at(&state, 0, 3), 40 - 5);
        assert_eq!((strength_at(&state, 0, 1), state.players[1].base_health), (20, 20));
    }
}

#[test]
fn trueshot_post() {
    for (level, damage) in levels([4, 5, 7, 8, 9]) {
        let mut hit = HashSet::new();
        for seed in 0..100 {
            let (mut state, cards) = holding("trueshot_post", level, seed);
            spawn_unit(&mut state, 0, 0, 4, 1, 5);
            spawn_unit(&mut state, 1, PLAIN, 2, 0, 20);
            spawn_unit(&mut state, 1, FORT, 2, 3, 20);
            spawn_unit(&mut state, 1, PLAIN, 1, 1, 20);
            start_turn_of(&mut state, &cards, 0);
            let tied = (strength_at(&state, 2, 0), strength_at(&state, 2, 3));
            assert!(tied == (20 - damage, 20) || tied == (20, 20 - damage), "{tied:?}");
            assert_eq!(strength_at(&state, 1, 1), 20);
            hit.insert(tied);
        }
        assert_eq!(hit.len(), 2);
    }
}

#[test]
fn trusty_shepherds() {
    for level in 1..=5 {
        let friends = [
            (0, PLAIN, 4, 0, 1),
            (0, PLAIN, 4, 2, 1),
            (0, PLAIN, 3, 0, 1),
            (0, PLAIN, 3, 1, 1),
            (0, PLAIN, 3, 2, 1),
        ];
        for (count, bonus) in [(0, 0), (2, 4), (4, 8), (5, 8)] {
            let (mut state, cards) = board("trusty_shepherds", level, 0, &friends[..count]);
            spawn_unit(&mut state, 0, FORT, 4, 3, 1);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strength_at(&state, 4, 1), cards[0].strength + bonus);
        }
    }
}

#[test]
fn twilight_prowlers() {
    for level in 1..=5 {
        for (start, end) in [(4, 1), (3, 3)] {
            let (mut state, cards) = board("twilight_prowlers", level, 0, &[(0, PLAIN, 2, 3, 1)]);
            play(&mut state, &cards, Some((start, 1)));
            assert_eq!(strength_at(&state, end, 1), cards[0].strength);
        }
    }
}

#[test]
fn ubass_the_hunter() {
    for (level, damage) in levels([1, 1, 2, 2, 2]) {
        let mut base_hits = 0;
        for seed in 0..50 {
            // Knight and Dragon count. Ancient isn't a primary type, and the Satyr is too far away.
            let units = [
                (0, PLAIN, 3, 0, 9),
                (0, CONSTRUCT, 4, 0, 9),
                (0, SATYR, 2, 3, 9),
                (1, PLAIN, 3, 1, 20),
                (1, DRAGON, 3, 2, 20),
            ];
            let (mut state, mut cards) = board("ubass_the_hunter", level, seed, &units);
            cards[CONSTRUCT].unit_types = vec![UnitType::Ancient];
            play(&mut state, &cards, Some((4, 1)));
            let base = state.players[1].base_health;
            assert_eq!(strength_at(&state, 3, 1) + strength_at(&state, 3, 2) + base, 60 - 2 * damage);
            base_hits += (base < 20) as i32;
        }
        assert!(base_hits > 0);
    }
}

#[test]
fn underground_spring() {
    for (level, amounts) in (1..=5).zip([[1, 1], [1, 2], [2, 2], [2, 2], [2, 2]]) {
        let mut seen = HashSet::new();
        for seed in 0..20 {
            let (mut state, cards) = board("underground_spring", level, seed, &[(0, 0, 4, 1, 5)]);
            let health = state.players[0].base_health;
            start_turn_of(&mut state, &cards, 0);
            let moved = state.players[0].base_health - health;
            assert_eq!(strength_at(&state, 4, 1), 5 - moved);
            seen.insert(moved);
        }
        assert_eq!(seen, HashSet::from(amounts));

        let (mut state, cards) = board("underground_spring", level, 0, &[(0, 0, 4, 1, 1)]);
        let health = state.players[0].base_health;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!((state.players[0].base_health, state.board.get(4, 1).is_none()), (health + 1, true));
    }
}

#[test]
fn unhealthy_hysteria() {
    for (level, limit) in levels([4, 5, 6, 7, 8]) {
        let units = [(1, PLAIN, 2, 1, limit), (1, FORT, 2, 2, 1), (0, PLAIN, 3, 1, 9)];
        let (mut state, cards) = board("unhealthy_hysteria", level, 0, &units);
        assert!(can_target(&state, &cards, (2, 1)));
        assert!(!can_target(&state, &cards, (2, 2)) && !can_target(&state, &cards, (3, 1)));
        play(&mut state, &cards, Some((2, 1)));
        assert_eq!(strengths(&state, &[(2, 1), (2, 2), (3, 1)]), [0, limit - 1, 9]);

        // Too strong, or nothing on its own side to attack
        let units = [(1, PLAIN, 2, 1, limit + 1), (1, FORT, 2, 2, 1)];
        let (state, cards) = board("unhealthy_hysteria", level, 0, &units);
        assert!(!can_target(&state, &cards, (2, 1)));
        let (state, cards) = board("unhealthy_hysteria", level, 0, &[(1, PLAIN, 2, 1, 1), (0, PLAIN, 2, 2, 1)]);
        assert!(!can_target(&state, &cards, (2, 1)));

        // On its own back row it hits its own base
        let (mut state, cards) = board("unhealthy_hysteria", level, 0, &[(1, PLAIN, 0, 1, 4)]);
        state.players[1].base_health = 4;
        play(&mut state, &cards, Some((0, 1)));
        assert_eq!((state.winner, state.players[1].base_health), (Some(0), 0));
    }
}

#[test]
fn unstable_build() {
    for level in 1..=5 {
        for (strength, left) in [(5, 2), (3, 0)] {
            let (mut state, cards) = board("unstable_build", level, 0, &[(0, 0, 4, 1, strength)]);
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(units_of(&state, 0).len(), (left > 0) as usize);
            assert_eq!(strength_at(&state, 4, 1), left);
        }
    }
}

#[test]
fn upgrade_point() {
    for (level, strength) in levels([2, 2, 3, 4, 5]) {
        let units = [
            (0, 0, 4, 1, 5),
            (0, CONSTRUCT, 3, 0, 5),
            (0, PLAIN, 3, 2, 5),
            (0, CONSTRUCT, 3, 3, 5),
            (1, CONSTRUCT, 3, 1, 5),
        ];
        let (mut state, cards) = board("upgrade_point", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strengths(&state, &[(2, 0), (2, 2), (2, 3), (3, 1)]), [5 + strength, 5, 5, 5]);
    }
}

#[test]
fn venomfall_spire() {
    for (level, count) in levels([1, 1, 2, 3, 4]) {
        let mut units = vec![(0, 0, 4, 3, 5), (1, FORT, 1, 0, 5), (0, PLAIN, 4, 0, 5)];
        units.extend((0..4).map(|col| (1, PLAIN, 0, col, 5)));
        let (mut state, cards) = board("venomfall_spire", level, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        let poisoned = poisoned(&state);
        assert_eq!(poisoned.len() as i32, count);
        assert!(poisoned.iter().all(|&(row, _)| row == 0));
    }
}

#[test]
fn victors_of_the_melee() {
    for (level, damage) in levels([1, 2, 3, 4, 5]) {
        let units = [(1, PLAIN, 1, 1, 20), (1, FORT, 2, 2, 20), (1, PLAIN, 0, 1, 20), (0, PLAIN, 3, 1, 9)];
        let (state, _) = attack_with("victors_of_the_melee", level, 3, &units);
        assert_eq!(strengths(&state, &[(1, 1), (2, 2), (0, 1), (2, 1)]), [17 - damage, 20 - damage, 20, 9]);

        let (mut state, cards) = board("victors_of_the_melee", level, 0, &[(0, 0, 0, 1, 3), (1, PLAIN, 0, 2, 20)]);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 0, 2), 20 - damage);
    }
}

#[test]
fn vindicators() {
    for (level, damage) in levels([1, 1, 1, 2, 2]) {
        for target in [PLAIN, FORT] {
            let (mut state, cards) = board("vindicators", level, 0, &[(0, 0, 2, 1, 3), (1, target, 1, 1, 20)]);
            let health = state.players[1].base_health;
            start_turn_of(&mut state, &cards, 0);
            assert_eq!((state.players[1].base_health, strength_at(&state, 1, 1)), (health - damage, 17));
        }
        assert_eq!(base_damage_from("vindicators", level), 3);
    }
}

#[test]
fn vindictive_wretches() {
    for (level, limit) in levels([1, 2, 3, 4, 5]) {
        let mut seen = HashSet::new();
        for seed in 0..50 {
            let units = [
                (0, 0, 3, 1, 1),
                (1, PLAIN, 0, 0, limit),
                (1, PLAIN, 0, 3, limit),
                (1, PLAIN, 1, 2, limit + 1),
                (1, FORT, 0, 1, 1),
            ];
            let (mut state, cards) = board("vindictive_wretches", level, seed, &units);
            execute(&mut state, &cards, 3, 1);
            seen.insert(strengths(&state, &[(0, 0), (0, 3), (1, 2), (0, 1)]));
        }
        assert_eq!(seen, HashSet::from([vec![0, limit, limit + 1, 1], vec![limit, 0, limit + 1, 1]]));

        let units = [(0, 0, 3, 1, 1), (1, PLAIN, 0, 0, limit + 1)];
        let (mut state, cards) = board("vindictive_wretches", level, 0, &units);
        execute(&mut state, &cards, 3, 1);
        assert_eq!(strength_at(&state, 0, 0), limit + 1);
    }

    // The destroyed unit still uses its own on-death ability
    let units = [(0, 0, 3, 1, 1), (1, 0, 0, 0, 1), (0, PLAIN, 4, 3, 2)];
    let (mut state, cards) = board("vindictive_wretches", 5, 0, &units);
    execute(&mut state, &cards, 3, 1);
    assert!(units_of(&state, 0).is_empty() && units_of(&state, 1).is_empty());
}

#[test]
fn voidsurgers() {
    for (level, damage) in levels([3, 4, 5, 6, 7]) {
        let enemies = [(1, PLAIN, 0, 1, 20), (1, PLAIN, 3, 0, 20), (1, PLAIN, 3, 1, 20), (1, FORT, 3, 2, 20)];
        for (count, damage) in [(4, damage), (3, 0)] {
            let (mut state, cards) = board("voidsurgers", level, 0, &enemies[..count]);
            play(&mut state, &cards, Some((4, 1)));
            assert_eq!(strengths(&state, &[(0, 1), (3, 0), (3, 1)]), [20, 20 - damage, 20 - damage]);
        }
    }
}

#[test]
fn wandering_wyrms() {
    for (level, damage) in levels([2, 3, 4, 6, 8]) {
        for (friend, damage) in [(DRAGON, damage), (PLAIN, 0)] {
            let units = [(0, friend, 4, 0, 1), (1, PLAIN, 0, 0, 20), (1, PLAIN, 0, 1, 19), (1, FORT, 0, 2, 30)];
            let (mut state, cards) = board("wandering_wyrms", level, 0, &units);
            play(&mut state, &cards, Some((4, 1)));
            let after = strengths(&state, &[(0, 0), (0, 1), (0, 2), (4, 1)]);
            assert_eq!(after, [20 - damage, 19, 30, cards[0].strength]);
        }
    }
}

#[test]
fn wetland_deceivers() {
    for (level, limit) in levels([1, 1, 2, 3, 4]) {
        let units = [
            (0, PLAIN, 3, 0, limit),
            (1, PLAIN, 3, 1, limit),
            (1, PLAIN, 3, 2, limit + 1),
            (1, FORT, 4, 0, 1),
            (1, PLAIN, 2, 1, 1),
        ];
        let (mut state, cards) = board("wetland_deceivers", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 0), (3, 1), (3, 2), (4, 0), (2, 1)]), [0, 0, limit + 1, 1, 1]);
    }
}

#[test]
fn windmakers() {
    for (level, damage) in levels([3, 4, 5, 6, 7]) {
        let (state, _) = attack_with("windmakers", level, 2, &[(1, PLAIN, 1, 1, 20)]);
        assert_eq!(strengths(&state, &[(2, 1), (1, 1), (0, 1)]), [0, 2, 20 - damage]);

        // It can't be pushed, so they fight
        let (state, _) = attack_with("windmakers", level, 2, &[(1, PLAIN, 1, 1, 20), (1, FORT, 0, 1, 5)]);
        assert_eq!(strengths(&state, &[(2, 1), (1, 1), (0, 1)]), [0, 18 - damage, 5]);

        // The damage kills it, so there's no fight
        let (state, _) = attack_with("windmakers", level, 2, &[(1, PLAIN, 1, 1, 3), (1, FORT, 0, 1, 5)]);
        assert_eq!(strengths(&state, &[(2, 1), (1, 1)]), [0, 2]);

        // Only stronger units, not equal ones or structures
        let (state, _) = attack_with("windmakers", level, 2, &[(1, PLAIN, 1, 1, 2)]);
        assert_eq!(strengths(&state, &[(2, 1), (1, 1), (0, 1)]), [0, 0, 0]);
        let (state, _) = attack_with("windmakers", level, 2, &[(1, FORT, 1, 1, 20)]);
        assert_eq!(strengths(&state, &[(2, 1), (1, 1)]), [0, 18]);
    }
}

#[test]
fn wisp_cloud() {
    for (level, damage) in levels([4, 5, 6, 7, 8]) {
        for (attacked_frozen, damage) in [(true, damage), (false, 0)] {
            let units = [
                (0, 0, 2, 1, 3),
                (1, PLAIN, 1, 1, 20),
                (1, PLAIN, 1, 0, 20),
                (1, PLAIN, 1, 2, 20),
                (1, PLAIN, 0, 1, 20),
                (0, PLAIN, 3, 0, 20),
            ];
            let (mut state, cards) = board("wisp_cloud", level, 0, &units);
            for (row, col) in [(1, 0), (0, 1)] {
                state.board.unit_mut(row, col).frozen = true;
            }
            state.board.unit_mut(1, 1).frozen = attacked_frozen;
            start_turn_of(&mut state, &cards, 0);
            let after = strengths(&state, &[(1, 1), (1, 0), (1, 2), (0, 1)]);
            assert_eq!(after, [17 - damage, 20 - damage, 20, 20]);
        }
    }
}

#[test]
fn witches_of_the_wild() {
    for (level, amount) in levels([1, 1, 2, 2, 3]) {
        let units = [(0, PLAIN, 3, 0, 5), (1, PLAIN, 4, 1, 1), (0, FORT, 3, 2, 5), (0, PLAIN, 4, 0, 5)];
        let (mut state, cards) = board("witches_of_the_wild", level, 0, &units);
        play(&mut state, &cards, Some((3, 1)));
        assert_eq!(strengths(&state, &[(3, 0), (4, 1), (3, 2), (4, 0)]), [5 - amount, 0, 5, 5]);
        assert_eq!(strength_at(&state, 2, 1), cards[0].strength + amount + 1);
    }
}

#[test]
fn wolfcloaks() {
    for level in 1..=5 {
        let units = [(0, PLAIN, 4, 0, 1), (0, PLAIN, 4, 3, 1), (0, PLAIN, 2, 3, 1), (0, FORT, 4, 2, 1)];
        let (mut state, cards) = board("wolfcloaks", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strength_at(&state, 2, 1), cards[0].strength - 3);
    }
}

#[test]
fn xuri_lord_of_life() {
    for (level, amount) in levels([2, 3, 4, 5, 6]) {
        let units = [(0, PLAIN, 3, 1, 3), (1, PLAIN, 2, 1, 5), (0, PLAIN, 0, 1, 5), (0, PLAIN, 3, 2, 5)];
        let (mut state, cards) = board("xuri_lord_of_life", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        let xuri = cards[0].strength;
        let after = strengths(&state, &[(4, 1), (3, 1), (2, 1), (1, 1), (0, 1), (3, 2)]);
        assert_eq!(after, [0, 3 + amount, 5, xuri, 5, 5]);
        assert_eq!(tiles_where(&state, |unit| unit.vitalized), [(3, 1)]);

        // Structures don't get anything
        let (mut state, cards) = board("xuri_lord_of_life", level, 0, &[(0, FORT, 3, 1, 3)]);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(3, 1), (2, 1)]), [3, xuri]);

        // Nowhere to land
        let units = [(0, PLAIN, 3, 1, 3), (0, PLAIN, 2, 1, 3), (0, PLAIN, 1, 1, 3), (0, PLAIN, 0, 1, 3)];
        let (mut state, cards) = board("xuri_lord_of_life", level, 0, &units);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(strengths(&state, &[(4, 1), (3, 1), (2, 1), (1, 1), (0, 1)]), [xuri, 3, 3, 3, 3]);
    }
}

#[test]
fn yowling_weavers() {
    for level in 1..=5 {
        let friends = [(0, PLAIN, 4, 3, 1), (0, DRAGON, 4, 0, 1), (0, FORT, 4, 1, 1)];
        for (row, enemies) in [(2, vec![(1, PLAIN, 1, 1, 20)]), (0, vec![])] {
            let mut units = vec![(0, 0, row, 1, 3)];
            units.extend(friends);
            units.extend(enemies);
            let (mut state, cards) = board("yowling_weavers", level, 0, &units);
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(strengths(&state, &[(3, 3), (3, 0), (4, 1)]), [0, 1, 1]);
        }
    }
}

/// Front row first and then left to right, from the side of whoever's turn it is
#[test]
fn structures_go_in_the_same_order_as_units_move() {
    let cards = load(&["cursed_cemetery:1", "cursed_cemetery:5", "mech_workshop:1"].map(String::from));
    // Two structures want the same tile, and only the first one gets it. A level 1 Cemetery makes 1 strength units.
    for (player, first, second, second_card, landed) in [
        (0, (3, 0), (3, 2), 1, (2, 1)),
        (0, (3, 0), (4, 1), 2, (2, 1)),
        (1, (1, 3), (1, 1), 1, (2, 2)),
        (1, (1, 3), (0, 2), 2, (2, 2)),
    ] {
        let mut state = GameState::new(0, Rng::new(0));
        spawn_unit(&mut state, player, 0, first.0, first.1, 5);
        spawn_unit(&mut state, player, second_card, second.0, second.1, 5);
        start_turn_of(&mut state, &cards, player);
        assert_eq!(strength_at(&state, landed.0, landed.1), 1);
    }
}

#[test]
fn directions_are_flipped_for_player_1() {
    let (mut state, cards) = holding("trueshot_post", 1, 0);
    spawn_unit(&mut state, 1, 0, 0, 1, 5);
    spawn_unit(&mut state, 0, PLAIN, 1, 0, 20);
    spawn_unit(&mut state, 0, PLAIN, 3, 1, 20);
    start_turn_of(&mut state, &cards, 1);
    assert_eq!((strength_at(&state, 1, 0), strength_at(&state, 3, 1)), (20 - 4, 20));

    // In front of player 1 is down the board, and behind is up
    for (name, front, behind) in [("overchargers", 19, 20), ("boomstick_officers", 20, 18)] {
        let (mut state, cards) = holding(name, 1, 0);
        state.current_player = 1;
        state.players[1].mana = 20;
        state.players[1].hand = vec![0];
        spawn_unit(&mut state, 1, PLAIN, 2, 1, 1);
        spawn_unit(&mut state, 0, PLAIN, 3, 1, 20);
        spawn_unit(&mut state, 0, PLAIN, 0, 1, 20);
        play(&mut state, &cards, Some((1, 1)));
        assert_eq!((strength_at(&state, 3, 1), strength_at(&state, 0, 1)), (front, behind), "{name}");
    }
}

#[test]
fn before_moving_needs_a_move() {
    let spawned = |state: &GameState| units_of(state, 0).iter().filter(|unit| unit.card > FELINE).count();

    // Blocked by a friend, or attacking an enemy
    for (owner, count) in [(0, 0), (1, 2)] {
        let units = [(0, 0, 3, 1, 5), (owner, FORT, 2, 1, 20)];
        let (mut state, cards) = board("bounded_daemons", 1, 0, &units);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(spawned(&state), count);
    }

    // Bounded Daemons have 0 movement, so nothing happens when they're played. Gathering Troupe has 1.
    for (name, blocked, count) in
        [("bounded_daemons", false, 0), ("gathering_troupe", false, 1), ("gathering_troupe", true, 0)]
    {
        let (mut state, cards) = holding(name, 1, 0);
        if blocked {
            spawn_unit(&mut state, 0, FORT, 3, 1, 5);
        }
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(spawned(&state), count, "{name}");
    }
}

#[test]
fn vitalized_units_gain_strength_before_their_ability() {
    let (mut state, cards) = board("big_sisters_of_growth", 1, 0, &[(0, 0, 3, 1, 10), (0, PLAIN, 4, 3, 10)]);
    state.board.unit_mut(3, 1).vitalized = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strengths(&state, &[(2, 1), (3, 3)]), [11, 11]);
}

#[test]
fn attack_abilities_go_off_on_every_attack() {
    // 2 extra damage leaves each enemy with 1, so the Champions lose 1 to each and still take their third step
    let (mut state, cards) = board("joust_champions", 1, 0, &[(1, PLAIN, 3, 1, 3), (1, PLAIN, 2, 1, 3)]);
    play(&mut state, &cards, Some((4, 1)));
    assert_eq!(strength_at(&state, 1, 1), 1);

    // Attacks to the side count too
    let (mut state, cards) = board("joust_champions", 1, 0, &[(1, PLAIN, 4, 2, 3)]);
    play(&mut state, &cards, Some((4, 1)));
    assert_eq!(strength_at(&state, 2, 2), 2);
}

#[test]
fn units_without_abilities_attack_normally() {
    let (mut state, cards) = board("joust_champions", 1, 0, &[(0, 0, 2, 1, 3), (1, PLAIN, 1, 1, 20)]);
    state.board.unit_mut(2, 1).disabled = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strength_at(&state, 1, 1), 17);
}

#[test]
fn poison_hurts_before_each_move() {
    // Earthfathers gain 2 strength when they survive damage, and poison counts
    let (mut state, cards) = board("earthfathers", 1, 0, &[(0, 0, 3, 1, 10), (0, PLAIN, 3, 0, 5), (0, PLAIN, 3, 2, 1)]);
    for col in 0..3 {
        state.board.unit_mut(3, col).poisoned = true;
    }
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strengths(&state, &[(2, 0), (2, 1), (2, 2), (3, 2)]), [4, 11, 0, 0]);
    start_turn_of(&mut state, &cards, 1);
    assert_eq!(strengths(&state, &[(2, 0), (2, 1)]), [4, 11]);
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strengths(&state, &[(1, 0), (1, 1)]), [3, 12]);
}

#[test]
fn poison_and_vitality_replace_each_other() {
    let (mut state, cards) = board("potion_of_growth", 1, 0, &[(0, PLAIN, 3, 1, 5)]);
    state.board.unit_mut(3, 1).poisoned = true;
    play(&mut state, &cards, Some((3, 1)));
    assert!(state.board.get(3, 1).unwrap().vitalized && poisoned(&state).is_empty());
}

#[test]
fn frozen_units_miss_one_move() {
    let (mut state, cards) = board("original_blueprints", 5, 0, &[(0, 0, 3, 1, 5), (0, PLAIN, 4, 1, 5)]);
    state.board.unit_mut(3, 1).frozen = true;
    state.board.unit_mut(3, 1).poisoned = true;
    state.board.unit_mut(4, 1).frozen = true;
    start_turn_of(&mut state, &cards, 0);
    // Poison still hurts, but the Blueprints' ability doesn't go off
    assert_eq!(strengths(&state, &[(3, 1), (4, 1)]), [4, 5]);
    assert!(frozen(&state).is_empty());
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strengths(&state, &[(2, 1), (3, 1)]), [3, 8]);
}

#[test]
fn frozen_units_fight_back_but_lose_their_ability() {
    let (mut state, cards) = board("azure_hatcher", 5, 0, &[(0, 0, 2, 1, 3), (1, PLAIN, 1, 1, 10)]);
    state.board.unit_mut(2, 1).frozen = true;
    start_turn_of(&mut state, &cards, 1);
    assert_eq!(strength_at(&state, 2, 1), 7);
    assert!(units_of(&state, 0).is_empty());
}

#[test]
fn units_stop_when_they_get_frozen_along_the_way() {
    let cards = load(&["joust_champions:1", "blizzard_bombs:1"].map(String::from));
    let mut state = GameState::new(0, Rng::new(0));
    state.players[0].mana = 20;
    state.players[0].hand = vec![0];
    spawn_unit(&mut state, 1, 1, 3, 1, 1);
    play(&mut state, &cards, Some((4, 1)));
    // Beating the Bombs still counts as a step, but there are two more it can't take
    assert_eq!(frozen(&state), [(3, 1)]);
}

#[test]
fn confused_units_step_sideways_once() {
    for player in 0..2 {
        let mut seen = [0; 4];
        for seed in 0..200 {
            let (mut state, cards) = board("gifted_recruits", 1, seed, &[(player, PLAIN, 2, 1, 5)]);
            state.board.unit_mut(2, 1).confused = true;
            start_turn_of(&mut state, &cards, player);
            for col in 0..4 {
                seen[col as usize] += strength_at(&state, 2, col) / 5;
            }
            assert!(confused(&state).is_empty());
        }
        assert_eq!((seen[1], seen[3], seen[0] + seen[2]), (0, 0, 200));
        assert!((70..130).contains(&seen[0]));
    }

    // At the edge there's only one way to go
    for (col, new_col) in [(0, 1), (3, 2)] {
        let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 2, col, 5)]);
        state.board.unit_mut(2, col).confused = true;
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 2, new_col), 5);
        start_turn_of(&mut state, &cards, 0);
        assert_eq!(strength_at(&state, 1, new_col), 5);
    }
}

#[test]
fn confused_units_attack_their_own_side() {
    for target in [PLAIN, FORT] {
        for owner in 0..2 {
            // The enemy straight ahead doesn't matter
            let units = [(0, PLAIN, 2, 0, 5), (owner, target, 2, 1, 3), (1, PLAIN, 1, 0, 9)];
            let (mut state, cards) = board("gifted_recruits", 1, 0, &units);
            state.board.unit_mut(2, 0).confused = true;
            state.board.unit_mut(2, 1).frozen = true;
            start_turn_of(&mut state, &cards, 0);
            assert_eq!(strengths(&state, &[(2, 0), (2, 1), (1, 0)]), [0, 2, 9]);
        }
    }
}

#[test]
fn attack_abilities_go_off_against_their_own_side() {
    // Joust Champions deal their extra damage, and Earthfathers gain strength for surviving
    let (mut state, cards) = board("joust_champions", 1, 0, &[(0, 0, 2, 0, 3), (0, PLAIN, 2, 1, 20)]);
    state.board.unit_mut(2, 0).confused = true;
    state.board.unit_mut(2, 1).frozen = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strength_at(&state, 2, 1), 20 - 2 - 3);

    let (mut state, cards) = board("earthfathers", 1, 0, &[(0, PLAIN, 2, 0, 3), (0, 0, 2, 1, 20)]);
    state.board.unit_mut(2, 0).confused = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strength_at(&state, 1, 1), 20 - 3 + 2);

    // Victors of the Melee still only hurt enemies
    let units = [(0, 0, 2, 0, 3), (0, PLAIN, 2, 1, 20), (1, PLAIN, 1, 1, 20)];
    let (mut state, cards) = board("victors_of_the_melee", 1, 0, &units);
    state.board.unit_mut(2, 0).confused = true;
    state.board.unit_mut(2, 1).frozen = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strengths(&state, &[(2, 1), (1, 1)]), [17, 19]);
}

#[test]
fn frozen_and_confused_wear_off_together() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 2, 1, 5)]);
    state.board.unit_mut(2, 1).frozen = true;
    state.board.unit_mut(2, 1).confused = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strength_at(&state, 2, 1), 5);
    assert!(frozen(&state).is_empty() && confused(&state).is_empty());
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strength_at(&state, 1, 1), 5);
}

#[test]
fn confused_units_still_use_their_ability_when_blocked_in_front() {
    let (mut state, cards) = board("gathering_troupe", 1, 0, &[(0, 0, 2, 1, 5), (0, FORT, 1, 1, 5)]);
    state.board.unit_mut(2, 1).confused = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(units_of(&state, 0).len(), 3);
}

#[test]
fn units_pushed_during_movement_still_get_one_move() {
    // The confused Windmakers can only go right. The first unit is pushed before its turn to move comes.
    let (mut state, cards) = board("windmakers", 1, 0, &[(0, 0, 3, 0, 2), (0, PLAIN, 3, 1, 20)]);
    state.board.unit_mut(3, 0).confused = true;
    start_turn_of(&mut state, &cards, 0);
    assert_eq!(strengths(&state, &[(3, 1), (2, 3)]), [2, 17]);
    assert_eq!(units_of(&state, 0).len(), 2);
}

#[test]
fn flying_and_pushing_work_for_player_1() {
    let (mut state, cards) = board("eloth_the_ignited", 1, 0, &[(0, PLAIN, 2, 1, 20)]);
    state.current_player = 1;
    state.players[1].mana = 20;
    state.players[1].hand = vec![0];
    play(&mut state, &cards, Some((0, 1)));
    assert_eq!(strengths(&state, &[(0, 1), (1, 1), (2, 1), (4, 1)]), [0, 3, 0, 18]);
}

#[test]
fn forced_attacks_set_off_attack_abilities() {
    let card_ids = ["unhealthy_hysteria:5", "victors_of_the_melee:1", "devastators:1", "debug_loggers:1"];
    let cards = load(&card_ids.map(String::from));
    let cast_on = |units: &[(usize, usize, i32, i32, i32)], tile: Tile| {
        let mut state = GameState::new(0, Rng::new(0));
        state.players[0].mana = 20;
        state.players[0].hand = vec![0];
        for &(player, card, row, col, strength) in units {
            spawn_unit(&mut state, player, card, row, col, strength);
        }
        play(&mut state, &cards, Some(tile));
        state
    };

    // Victors of the Melee hurt their own side when they're forced to attack it
    let state = cast_on(&[(1, 1, 2, 1, 5), (1, 3, 2, 2, 4), (1, 3, 1, 0, 9), (0, 3, 2, 0, 9)], (2, 1));
    assert_eq!(strengths(&state, &[(2, 1), (2, 2), (1, 0), (2, 0)]), [0, 2, 8, 9]);

    // Devastators do their extra damage to the base they're attacking
    let state = cast_on(&[(1, 2, 0, 1, 3)], (0, 1));
    assert_eq!(state.players[0].base_health, 20);
    assert_eq!(state.players[1].base_health, 20 - 3 - cards[2].amount.low);

    // A frozen unit still fights, but without its ability
    let mut state = GameState::new(0, Rng::new(0));
    state.players[0].mana = 20;
    state.players[0].hand = vec![0];
    spawn_unit(&mut state, 1, 3, 2, 1, 5);
    spawn_unit(&mut state, 1, 3, 2, 2, 4);
    state.board.unit_mut(2, 1).frozen = true;
    play(&mut state, &cards, Some((2, 1)));
    assert_eq!((strength_at(&state, 2, 2), frozen(&state)), (1, vec![(2, 2)]));
}

/// Every card this player has, in hand or in the deck
fn all_cards_of(state: &GameState, player: usize) -> Vec<usize> {
    let player = &state.players[player];
    let mut all: Vec<usize> = player.deck.iter().map(|entry| entry.card).collect();
    all.extend(&player.hand);
    all.sort();
    all
}

#[test]
fn temple_of_space_costs_2_until_it_is_played_again() {
    let (mut state, cards) = holding("temple_of_space", 5, 0);
    let copy = cards[0].cheaper_copy.unwrap();
    assert_eq!((cards[0].cost, cards[copy].cost), (3, 2));
    state.players[0].deck = vec![DeckCard { card: PLAIN, weight: 1.0 }];
    play(&mut state, &cards, Some((4, 0)));
    assert_eq!((state.players[0].hand.clone(), state.players[0].mana), (vec![copy], 17));

    // Cycling it doesn't change the cost
    apply_action(&mut state, &cards, Action::Cycle { card: copy });
    assert_eq!(state.players[0].hand, [PLAIN]);
    apply_action(&mut state, &cards, Action::EndTurn);
    apply_action(&mut state, &cards, Action::EndTurn);
    assert_eq!(state.players[0].hand, [PLAIN, copy]);

    let mana = state.players[0].mana;
    apply_action(&mut state, &cards, Action::Play { card: copy, tile: Some((4, 2)) });
    assert_eq!(state.players[0].mana, mana - 2);
    assert_eq!(strengths(&state, &[(4, 0), (4, 2)]), [0, 8]);
    assert_eq!(all_cards_of(&state, 0), [0, PLAIN]);

    // If the first temple is gone by then, the new one comes back as a copy again
    let (mut state, cards) = holding("temple_of_space", 5, 0);
    play(&mut state, &cards, Some((4, 0)));
    state.board.remove(4, 0);
    apply_action(&mut state, &cards, Action::Play { card: copy, tile: Some((4, 2)) });
    assert_eq!(all_cards_of(&state, 0), [copy]);
}

/// Everyone sees Temple of Space come back to the hand, so guesses should have it there until it might be cycled
#[test]
fn guesses_know_about_the_returned_temple() {
    let (mut state, cards) = holding("temple_of_space", 5, 0);
    let copy = cards[0].cheaper_copy.unwrap();
    let mut deck = vec![0];
    deck.extend(1..=7);
    state.players[0].hand.clear();
    setup_deck(&mut state, 0, &deck);
    setup_deck(&mut state, 1, &deck);
    let swapped = state.players[0].hand[0];
    if !state.players[0].hand.contains(&0) {
        state.players[0].hand[0] = 0;
        state.players[0].deck.iter_mut().find(|entry| entry.card == 0).unwrap().card = swapped;
    }
    play(&mut state, &cards, Some((4, 0)));

    let with_copy = all_cards_of(&state, 0);
    assert!(with_copy.contains(&copy) && !with_copy.contains(&0) && with_copy.len() == 8);
    let guesses = |state: &GameState| -> Vec<GameState> {
        (0..200).map(|seed| determinize(state, &cards, 1, None, &mut Rng::new(seed))).collect()
    };
    for world in guesses(&state) {
        assert!(world.players[0].hand.contains(&copy));
        assert_eq!(all_cards_of(&world, 0), with_copy);
        assert_eq!(world.players[0].hand.len(), state.players[0].hand.len());
    }

    // The guess is the same whether it was the temple they cycled or something else
    let other = state.players[0].hand.iter().copied().find(|&card| card != copy).unwrap();
    let mut cycled_other = state.clone();
    apply_action(&mut state, &cards, Action::Cycle { card: copy });
    apply_action(&mut cycled_other, &cards, Action::Cycle { card: other });
    let mut in_hand = 0;
    for (world, other_world) in guesses(&state).iter().zip(guesses(&cycled_other)) {
        assert_eq!(world.players[0].hand, other_world.players[0].hand);
        assert_eq!(all_cards_of(world, 0), with_copy);
        in_hand += i32::from(world.players[0].hand.contains(&copy));
    }
    assert!((130..200).contains(&in_hand), "the temple was in hand in {in_hand} of 200 guesses");
    let own_guess = determinize(&state, &cards, 0, None, &mut Rng::new(0));
    assert_eq!(all_cards_of(&own_guess, 0), with_copy);

    // Playing it with the first temple still there makes it a normal card again
    cycled_other.players[0].mana = 20;
    apply_action(&mut cycled_other, &cards, Action::Play { card: copy, tile: Some((4, 2)) });
    for world in guesses(&cycled_other) {
        assert_eq!(all_cards_of(&world, 0), deck);
    }
}

#[test]
fn units_can_have_more_than_one_type() {
    let cards = load(&["bucks_of_wasteland:1".to_string(), "gifted_recruits:1".into(), "bladestorm:1".into()]);
    assert_eq!(cards[0].unit_types, [UnitType::Satyr, UnitType::Elder]);
    assert_eq!(cards[1].unit_types, [UnitType::Knight]);
    assert_eq!(cards[2].unit_types, []);
}

/// Random decks at random levels, until every finished card has been played
#[test]
fn every_finished_card_works_in_whole_games() {
    let data: Value = serde_json::from_str(&fs::read_to_string(CARD_FILE).unwrap()).unwrap();
    let mut finished = Vec::new();
    for (name, card) in data.as_object().unwrap() {
        if card["token"].is_null() && (card["ability"].is_null() || card["ability_id"].is_string()) {
            finished.push(name.clone());
        }
    }

    let mut rng = Rng::new(0);
    let mut played = HashSet::new();
    for seed in 0..300 {
        let mut picked = finished.clone();
        rng.shuffle(&mut picked);
        picked.truncate(24);
        let card_ids: Vec<String> = picked.iter().map(|name| format!("{name}:{}", rng.below(5) + 1)).collect();
        let cards = load(&card_ids);
        let mut state = GameState::new(seed as usize % 2, Rng::new(seed));
        setup_deck(&mut state, 0, &(0..12).collect::<Vec<usize>>());
        setup_deck(&mut state, 1, &(12..24).collect::<Vec<usize>>());
        let mut agent = IsmctsAgent::new(seed, Budget::Iterations(20));
        while state.winner.is_none() {
            assert!(state.turn < 500, "the game never ended");
            let action = agent.choose_action(&state, &cards);
            assert!(legal_actions(&state, &cards).contains(&action));
            apply_action(&mut state, &cards, action);
        }
        for player in &state.players {
            for past in &player.history {
                if let PastMove::Play(card) = past {
                    played.insert(cards[*card].card_id.split(':').next().unwrap().to_string());
                }
            }
        }
    }
    let missing: Vec<&String> = finished.iter().filter(|name| !played.contains(*name)).collect();
    assert!(missing.is_empty(), "never played: {missing:?}");
}
