//! Checks that cards from all_cards.json get the right numbers and abilities at every level
use std::fs;

use serde_json::Value;

use stormbound::actions::Action;
use stormbound::cards::{Card, load_cards};
use stormbound::draw::setup_deck;
use stormbound::effects::{Tile, all_tiles, spawn_unit};
use stormbound::ismcts::{Budget, IsmctsAgent};
use stormbound::rng::Rng;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::{GameState, Unit};

const CARD_FILE: &str = "../data/all_cards.json";
const SWARM: [&str; 12] = [
    "green_prototypes",
    "doppelbocks",
    "gifted_recruits",
    "wild_saberpaws",
    "demotivating_strike",
    "shady_ghoul",
    "broken_truce",
    "mischiefs",
    "razor_sharp_lynxes",
    "bladestorm",
    "pillars_of_doom",
    "bucks_of_wasteland",
];
/// A plain unit with no ability, for abilities to hit
const PLAIN: usize = 1;

fn load(card_ids: &[String]) -> Vec<Card> {
    load_cards(CARD_FILE, card_ids)
}

/// A game where player 0 has plenty of mana and holds one card. That card is number 0, and PLAIN is number 1.
fn holding(name: &str, level: usize, seed: u64) -> (GameState, Vec<Card>) {
    let cards = load(&[format!("{name}:{level}"), "gifted_recruits:1".to_string()]);
    let mut state = GameState::new(0, Rng::new(seed));
    state.players[0].mana = 20;
    state.players[0].hand = vec![0];
    (state, cards)
}

fn play(state: &mut GameState, cards: &[Card], tile: Option<Tile>) {
    apply_action(state, cards, Action::Play { card: 0, tile });
}

fn strength_at(state: &GameState, row: i32, col: i32) -> i32 {
    state.board.get(row, col).map_or(0, |unit| unit.strength)
}

fn units_of(state: &GameState, player: usize) -> Vec<Unit> {
    let units = all_tiles().into_iter().filter_map(|(row, col)| state.board.get(row, col));
    units.filter(|unit| unit.owner == player).collect()
}

#[test]
fn numbers_change_with_the_level() {
    for (level, strength) in [(1, 1), (2, 2), (3, 2), (4, 2), (5, 3)] {
        let (_, cards) = holding("doppelbocks", level, 0);
        assert_eq!((cards[0].strength, cards[0].cost, cards[0].movement), (strength, 2, 0));
        assert_eq!(cards[0].card_id, format!("doppelbocks:{level}"));
    }
}

#[test]
fn ability_numbers_match_the_card_text() {
    let data: Value = serde_json::from_str(&fs::read_to_string(CARD_FILE).unwrap()).unwrap();
    let at = |value: &Value, level: usize| if value.is_array() { value[level].clone() } else { value.clone() };
    let mut checked = 0;
    for (name, card) in data.as_object().unwrap() {
        for level in 0..5 {
            let text = at(&card["ability"], level);
            for field in ["amount", "second_amount", "target_max_strength"] {
                let number = at(&card[field], level);
                if !number.is_null() {
                    let number = number.to_string().replace('"', "");
                    let words: Vec<&str> = text.as_str().unwrap().split(' ').collect();
                    assert!(words.contains(&number.as_str()), "{name} level {}: no {number} in {text}", level + 1);
                    checked += 1;
                }
            }
        }
    }
    assert!(checked > 0);
}

#[test]
fn doppelbocks_spawns_a_satyr_that_depends_on_its_level() {
    for (level, expected) in [(1, vec![1]), (2, vec![1]), (3, vec![1, 2]), (4, vec![2]), (5, vec![2])] {
        let mut seen = [0; 3];
        for seed in 0..1000 {
            let (mut state, cards) = holding("doppelbocks", level, seed);
            play(&mut state, &cards, Some((4, 1)));
            seen[strength_at(&state, 3, 1) as usize] += 1;
        }
        for strength in 0..3 {
            if expected.contains(&strength) {
                // Level 3 picks 1 or 2 evenly
                let share = 1000 / expected.len() as i32;
                assert!((seen[strength] - share).abs() < 80, "level {level}: {seen:?}");
            } else {
                assert_eq!(seen[strength], 0, "level {level}: {seen:?}");
            }
        }
    }
}

#[test]
fn shady_ghoul_spawns_a_stronger_satyr_at_higher_levels() {
    for level in 1..=5 {
        let (mut state, _) = holding("shady_ghoul", level, 0);
        let cards = load(&[format!("shady_ghoul:{level}"), "bladestorm:1".to_string()]);
        spawn_unit(&mut state, 0, 0, 2, 1, 1);
        state.current_player = 1;
        state.players[1].mana = 20;
        state.players[1].hand = vec![1];
        apply_action(&mut state, &cards, Action::Play { card: 1, tile: None });
        let left = units_of(&state, 0);
        assert_eq!(left.len(), 1);
        assert_eq!(left[0].strength, level as i32);
    }
}

#[test]
fn green_prototypes_gives_more_strength_at_higher_levels() {
    for level in 1..=5 {
        let cards = load(&[format!("green_prototypes:{level}"), "gifted_recruits:1".into(), "bladestorm:1".into()]);
        let mut state = GameState::new(1, Rng::new(0));
        spawn_unit(&mut state, 0, 0, 2, 1, 1);
        spawn_unit(&mut state, 1, PLAIN, 0, 3, 4);
        state.players[1].mana = 20;
        state.players[1].hand = vec![2];
        apply_action(&mut state, &cards, Action::Play { card: 2, tile: None });
        assert_eq!(strength_at(&state, 0, 3), 4 + level as i32);
    }
}

#[test]
fn spells_get_stronger_with_the_level() {
    for level in 1..=5 {
        let (mut state, cards) = holding("bladestorm", level, 0);
        spawn_unit(&mut state, 1, PLAIN, 1, 1, 20);
        play(&mut state, &cards, None);
        assert_eq!(strength_at(&state, 1, 1), 20 - level as i32);

        let (mut state, cards) = holding("demotivating_strike", level, 0);
        spawn_unit(&mut state, 1, PLAIN, 1, 1, 20);
        play(&mut state, &cards, Some((1, 1)));
        assert_eq!(strength_at(&state, 1, 1), 20 - 3 - level as i32);
    }
}

#[test]
fn broken_truce_changes_three_ways_with_the_level() {
    for (level, limit, self_damage) in [(1, 7, 2), (2, 9, 2), (3, 12, 3), (4, 15, 3), (5, 18, 3)] {
        let (mut state, cards) = holding("broken_truce", level, 0);
        spawn_unit(&mut state, 1, PLAIN, 1, 1, limit + 1);
        spawn_unit(&mut state, 1, PLAIN, 0, 3, 2);
        spawn_unit(&mut state, 1, PLAIN, 0, 2, 30);
        let too_strong = Action::Play { card: 0, tile: Some((1, 1)) };
        assert!(!legal_actions(&state, &cards).contains(&too_strong), "level {level}");

        // Everything past the target's 2 strength is spare damage, and only one unit is close enough to take it
        play(&mut state, &cards, Some((0, 3)));
        assert_eq!(strength_at(&state, 0, 3), 0);
        assert_eq!(strength_at(&state, 0, 2), 30 - (limit - 2), "level {level}");
        assert_eq!(strength_at(&state, 1, 1), limit + 1);
        assert_eq!(state.players[0].base_health, 20 - self_damage);
    }
}

#[test]
fn base_damage_changes_with_the_level() {
    for (level, mischiefs, pillars) in [(1, 1, 2), (2, 1, 2), (3, 1, 3), (4, 2, 3), (5, 2, 4)] {
        let (mut state, cards) = holding("mischiefs", level, 0);
        play(&mut state, &cards, Some((4, 1)));
        assert_eq!(state.players[1].base_health, 20 - mischiefs);

        let (mut state, cards) = holding("pillars_of_doom", level, 0);
        for player in 0..2 {
            setup_deck(&mut state, player, &[PLAIN; 12]);
        }
        state.players[0].hand = vec![0];
        play(&mut state, &cards, Some((4, 1)));
        apply_action(&mut state, &cards, Action::EndTurn);
        apply_action(&mut state, &cards, Action::EndTurn);
        assert_eq!(state.players[1].base_health, 20 - pillars);
    }
}

#[test]
fn lynxes_gain_3_strength_at_every_level() {
    for level in 1..=5 {
        let (mut state, cards) = holding("razor_sharp_lynxes", level, 0);
        spawn_unit(&mut state, 1, PLAIN, 4, 2, 1);
        play(&mut state, &cards, Some((4, 1)));
        // They start at the level + 1, gain 3, then lose 1 beating the enemy beside them
        assert_eq!(units_of(&state, 0)[0].strength, level as i32 + 1 + 3 - 1);
    }
}

/// Player 0 uses every card at one level, against a deck with all the levels mixed together
#[test]
fn whole_games_work_at_every_level() {
    for level in 1..=5 {
        let mut card_ids = Vec::new();
        for name in SWARM {
            card_ids.push(format!("{name}:{level}"));
        }
        for (i, name) in SWARM.iter().enumerate() {
            card_ids.push(format!("{name}:{}", i % 5 + 1));
        }
        card_ids.sort();
        card_ids.dedup();
        let cards = load(&card_ids);
        let number = |card_id: String| cards.iter().position(|card| card.card_id == card_id).unwrap();
        let same: Vec<usize> = SWARM.iter().map(|name| number(format!("{name}:{level}"))).collect();
        let mixed: Vec<usize> = SWARM.iter().enumerate().map(|(i, name)| number(format!("{name}:{}", i % 5 + 1))).collect();

        for seed in 0..40 {
            let mut state = GameState::new(seed as usize % 2, Rng::new(seed));
            setup_deck(&mut state, 0, &same);
            setup_deck(&mut state, 1, &mixed);
            let mut agent = IsmctsAgent::new(seed, Budget::Iterations(20));
            while state.winner.is_none() {
                assert!(state.turn < 500, "the game never ended");
                let action = agent.choose_action(&state, &cards);
                assert!(legal_actions(&state, &cards).contains(&action));
                apply_action(&mut state, &cards, action);
            }
        }
    }
}

#[test]
#[should_panic(expected = "can't do felflares's ability yet")]
fn refuses_a_card_whose_ability_is_not_written() {
    load(&["felflares:5".to_string()]);
}

#[test]
#[should_panic(expected = "doppelbocks needs a level")]
fn refuses_a_card_without_a_level() {
    load(&["doppelbocks".to_string()]);
}

#[test]
#[should_panic(expected = "needs a level from 1 to 5")]
fn refuses_a_level_that_does_not_exist() {
    load(&["doppelbocks:6".to_string()]);
}
