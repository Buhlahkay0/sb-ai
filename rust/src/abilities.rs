use crate::cards::Card;
use crate::effects::{
    Kind, Tile, all_tiles, bordering_tiles, damage_base, deal_damage, find_targets, forward, on_board, opponent,
    pick_random, spawn_unit, surrounding_tiles,
};
use crate::state::GameState;

const BROKEN_TRUCE_SELF_DAMAGE: i32 = 3;

#[derive(Clone, Copy, PartialEq)]
pub enum Ability {
    Bladestorm,
    BrokenTruce,
    BucksOfWasteland,
    DemotivatingStrike,
    Doppelbocks,
    GreenPrototypes,
    Mischiefs,
    PillarsOfDoom,
    RazorSharpLynxes,
    ShadyGhoul,
    WildSaberpaws,
}

/// When an ability is used
#[derive(Clone, Copy, PartialEq)]
pub enum Trigger {
    Play,
    Death,
    Spell,
    TurnStart,
    Survive,
}

impl Ability {
    pub fn from_name(name: &str) -> Ability {
        match name {
            "bladestorm" => Ability::Bladestorm,
            "broken_truce" => Ability::BrokenTruce,
            "bucks_of_wasteland" => Ability::BucksOfWasteland,
            "demotivating_strike" => Ability::DemotivatingStrike,
            "doppelbocks" => Ability::Doppelbocks,
            "green_prototypes" => Ability::GreenPrototypes,
            "mischiefs" => Ability::Mischiefs,
            "pillars_of_doom" => Ability::PillarsOfDoom,
            "razor_sharp_lynxes" => Ability::RazorSharpLynxes,
            "shady_ghoul" => Ability::ShadyGhoul,
            "wild_saberpaws" => Ability::WildSaberpaws,
            _ => panic!("the Rust engine can't do the ability {name} yet"),
        }
    }

    pub fn trigger(self) -> Trigger {
        match self {
            Ability::Doppelbocks | Ability::WildSaberpaws | Ability::RazorSharpLynxes | Ability::Mischiefs => Trigger::Play,
            Ability::GreenPrototypes | Ability::ShadyGhoul => Trigger::Death,
            Ability::Bladestorm | Ability::DemotivatingStrike | Ability::BrokenTruce => Trigger::Spell,
            Ability::PillarsOfDoom => Trigger::TurnStart,
            Ability::BucksOfWasteland => Trigger::Survive,
        }
    }
}

/// Use a card's ability. damage is how much the unit survived, and only matters for Trigger::Survive.
pub fn use_ability(state: &mut GameState, cards: &[Card], card: &Card, player: usize, row: i32, col: i32, damage: i32) {
    match card.ability.unwrap() {
        Ability::Bladestorm => bladestorm(state, cards, card, player),
        Ability::BrokenTruce => broken_truce(state, cards, card, player, row, col),
        Ability::BucksOfWasteland => bucks_of_wasteland(state, cards, player, row, col, damage),
        Ability::DemotivatingStrike => demotivating_strike(state, card, row, col),
        Ability::Doppelbocks => doppelbocks(state, card, player, row, col),
        Ability::GreenPrototypes => green_prototypes(state, cards, card, player),
        Ability::Mischiefs => damage_base(state, opponent(player), card.amount),
        Ability::PillarsOfDoom => damage_base(state, opponent(player), card.amount),
        Ability::RazorSharpLynxes => razor_sharp_lynxes(state, cards, card, player, row, col),
        Ability::ShadyGhoul => shady_ghoul(state, card, player, row, col),
        Ability::WildSaberpaws => wild_saberpaws(state, cards, player, row, col),
    }
}

fn green_prototypes(state: &mut GameState, cards: &[Card], card: &Card, player: usize) {
    let enemies = find_targets(state, cards, player, Kind::EnemyUnit, &all_tiles());
    if let Some((row, col)) = pick_random(&mut state.rng, &enemies) {
        let unit = state.board.unit_mut(row, col);
        unit.strength += card.amount;
        unit.vitalized = true;
    }
}

fn bladestorm(state: &mut GameState, cards: &[Card], card: &Card, player: usize) {
    for (row, col) in find_targets(state, cards, player, Kind::Enemy, &all_tiles()) {
        deal_damage(state, row, col, card.amount);
    }
}

fn doppelbocks(state: &mut GameState, card: &Card, player: usize, row: i32, col: i32) {
    let front_row = row + forward(player);
    if on_board(front_row, col) && state.board.get(front_row, col).is_none() {
        spawn_unit(state, player, card.spawn.unwrap(), front_row, col, card.amount);
    }
}

fn wild_saberpaws(state: &mut GameState, cards: &[Card], player: usize, row: i32, col: i32) {
    if find_targets(state, cards, player, Kind::Unit, &surrounding_tiles(row, col)).is_empty() {
        state.board.unit_mut(row, col).extra_movement += 2;
    } else if find_targets(state, cards, player, Kind::Unit, &bordering_tiles(row, col)).is_empty() {
        state.board.unit_mut(row, col).extra_movement += 1;
    }
}

fn razor_sharp_lynxes(state: &mut GameState, cards: &[Card], card: &Card, player: usize, row: i32, col: i32) {
    let enemies = find_targets(state, cards, player, Kind::Enemy, &bordering_tiles(row, col));
    let unit = state.board.unit_mut(row, col);
    if enemies.is_empty() {
        unit.extra_movement += 1;
    } else {
        unit.strength += card.amount;
    }
}

fn shady_ghoul(state: &mut GameState, card: &Card, player: usize, row: i32, col: i32) {
    let mut empty = Vec::new();
    for (next_row, next_col) in bordering_tiles(row, col) {
        if state.board.get(next_row, next_col).is_none() {
            empty.push((next_row, next_col));
        }
    }
    if let Some((spawn_row, spawn_col)) = pick_random(&mut state.rng, &empty) {
        spawn_unit(state, player, card.spawn.unwrap(), spawn_row, spawn_col, card.amount);
    }
}

fn demotivating_strike(state: &mut GameState, card: &Card, row: i32, col: i32) {
    state.board.unit_mut(row, col).disabled = true;
    deal_damage(state, row, col, card.amount);
}

fn broken_truce(state: &mut GameState, cards: &[Card], card: &Card, player: usize, row: i32, col: i32) {
    let target_strength = state.board.get(row, col).unwrap().strength;
    let spare = card.amount - target_strength;
    deal_damage(state, row, col, target_strength);

    // Hand out the spare damage one point at a time, never more than a unit has left
    let around = find_targets(state, cards, player, Kind::Any, &surrounding_tiles(row, col));
    let mut hits: Vec<i32> = vec![0; around.len()];
    for _ in 0..spare {
        let mut open = Vec::new();
        for i in 0..around.len() {
            if hits[i] < state.board.get(around[i].0, around[i].1).unwrap().strength {
                open.push(i);
            }
        }
        if open.is_empty() {
            break;
        }
        hits[open[state.rng.below(open.len())]] += 1;
    }
    for i in 0..around.len() {
        if hits[i] > 0 {
            deal_damage(state, around[i].0, around[i].1, hits[i]);
        }
    }

    damage_base(state, player, BROKEN_TRUCE_SELF_DAMAGE);
}

fn bucks_of_wasteland(state: &mut GameState, cards: &[Card], player: usize, row: i32, col: i32, damage: i32) {
    let mut others: Vec<Tile> = Vec::new();
    for tile in find_targets(state, cards, player, Kind::FriendlyUnit, &all_tiles()) {
        if tile != (row, col) {
            others.push(tile);
        }
    }
    if others.len() > 2 {
        others = state.rng.sample(&others, 2);
    }
    for (other_row, other_col) in others {
        state.board.unit_mut(other_row, other_col).strength += damage;
    }
}
