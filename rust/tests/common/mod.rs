//! Setting up small boards, shared by the tests
#![allow(dead_code)]
use stormbound::actions::Action;
use stormbound::cards::{Card, load_cards};
use stormbound::draw::setup_deck;
use stormbound::effects::{Tile, all_tiles, opponent, spawn_unit};
use stormbound::rng::Rng;
use stormbound::rules::apply_action;
use stormbound::state::{GameState, Unit};

pub const CARD_FILE: &str = "../data/all_cards.json";

// The card numbers in every game made by holding(). The card being tested is number 0.
pub const PLAIN: usize = 1;
pub const FORT: usize = 2;
pub const DRAGON: usize = 3;
pub const EXECUTION: usize = 4;
pub const SATYR: usize = 5;
pub const CONSTRUCT: usize = 6;
pub const FELINE: usize = 7;

pub fn load(card_ids: &[String]) -> Vec<Card> {
    load_cards(CARD_FILE, card_ids)
}

/// A game where player 0 has plenty of mana and holds one card
pub fn holding(name: &str, level: usize, seed: u64) -> (GameState, Vec<Card>) {
    let mut card_ids = vec![format!("{name}:{level}")];
    let extra = [
        "gifted_recruits",
        "fort_of_ebonrock",
        "flameless_lizards",
        "execution",
        "lawless_herd",
        "delegators",
        "rapid_mousers",
    ];
    for other in extra {
        card_ids.push(format!("{other}:1"));
    }
    let cards = load(&card_ids);
    let mut state = GameState::new(0, Rng::new(seed));
    state.players[0].mana = 20;
    state.players[0].hand = vec![0];
    (state, cards)
}

/// The same, with these already on the board. Each one is (player, card, row, col, strength).
pub fn board(
    name: &str,
    level: usize,
    seed: u64,
    units: &[(usize, usize, i32, i32, i32)],
) -> (GameState, Vec<Card>) {
    let (mut state, cards) = holding(name, level, seed);
    for &(player, card, row, col, strength) in units {
        spawn_unit(&mut state, player, card, row, col, strength);
    }
    (state, cards)
}

pub fn play(state: &mut GameState, cards: &[Card], tile: Option<Tile>) {
    apply_action(state, cards, Action::Play { card: 0, tile });
}

/// Start this player's turn, which uses their structures and moves their units
pub fn start_turn_of(state: &mut GameState, cards: &[Card], player: usize) {
    setup_deck(state, 0, &[PLAIN; 12]);
    setup_deck(state, 1, &[PLAIN; 12]);
    state.current_player = opponent(player);
    apply_action(state, cards, Action::EndTurn);
}

/// Have the other player use Execution on this tile, which deals 5 damage
pub fn execute(state: &mut GameState, cards: &[Card], row: i32, col: i32) {
    let caster = opponent(state.board.get(row, col).unwrap().owner);
    state.current_player = caster;
    state.players[caster].mana = 20;
    state.players[caster].hand = vec![EXECUTION];
    apply_action(state, cards, Action::Play { card: EXECUTION, tile: Some((row, col)) });
}

pub fn strength_at(state: &GameState, row: i32, col: i32) -> i32 {
    state.board.get(row, col).map_or(0, |unit| unit.strength)
}

pub fn strengths(state: &GameState, tiles: &[Tile]) -> Vec<i32> {
    tiles.iter().map(|&(row, col)| strength_at(state, row, col)).collect()
}

pub fn units_of(state: &GameState, player: usize) -> Vec<Unit> {
    let units = all_tiles().into_iter().filter_map(|(row, col)| state.board.get(row, col));
    units.filter(|unit| unit.owner == player).collect()
}
