//! How many full random Swarm games the Rust engine plays per second on one core, and how fast ISMCTS searches.
//! experiments/engine_speed.py does the same for the Python engine.
//!
//! Run from the repo folder, with nothing else open:
//!     cargo run --release --manifest-path rust/Cargo.toml --bin speed
//! Add -- and a number to play for that many seconds instead of 10.
use std::env;
use std::fs;
use std::time::{Duration, Instant};

use serde_json::Value;

use stormbound::cards::{Card, load_cards};
use stormbound::draw::setup_deck;
use stormbound::ismcts::{Budget, IsmctsAgent};
use stormbound::rng::Rng;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::GameState;

const WARM_UP_SECONDS: f64 = 1.0;
/// Search speed changes as the game goes on, so search after this many random moves in several games
const SEARCH_AFTER: [usize; 4] = [0, 10, 20, 30];
const SEARCH_GAMES: usize = 5;
const SEARCH_ITERATIONS: u32 = 10_000;

struct Totals {
    games: u32,
    actions: u32,
    turns: i32,
    first_player_wins: u32,
}

fn main() {
    let seconds = match env::args().nth(1) {
        Some(text) => text.parse().expect("the time must be a number of seconds"),
        None => 10.0,
    };

    let text = fs::read_to_string("data/decks/swarm.json").expect("run this from the repo folder");
    let data: Value = serde_json::from_str(&text).unwrap();
    let mut card_ids = Vec::new();
    for card_id in data["cards"].as_array().unwrap() {
        card_ids.push(card_id.as_str().unwrap().to_string());
    }
    let cards = load_cards("data/cards.json", &card_ids);
    // Cards the deck spawns, like the satyr, come after these in the list
    let deck: Vec<usize> = (0..card_ids.len()).collect();

    play_games(&cards, &deck, WARM_UP_SECONDS);
    let start = Instant::now();
    let totals = play_games(&cards, &deck, seconds);
    let elapsed = start.elapsed().as_secs_f64();

    let games = totals.games as f64;
    println!("Rust: {:.0} games per second", games / elapsed);
    println!("  {} games in {elapsed:.1} s, {:.0} actions per second", totals.games, totals.actions as f64 / elapsed);
    println!(
        "  Average game: {:.2} turns, {:.2} actions. First player won {:.1}%",
        totals.turns as f64 / games,
        totals.actions as f64 / games,
        totals.first_player_wins as f64 / games * 100.0
    );

    let positions = search_positions(&cards, &deck);
    println!("  ISMCTS: {:.0} iterations per second", search_speed(&positions, &cards));
}

fn new_state(deck: &[usize], seed: u64) -> GameState {
    let mut state = GameState::new(seed as usize % 2, Rng::new(seed));
    setup_deck(&mut state, 0, deck);
    setup_deck(&mut state, 1, deck);
    state
}

fn play_random_move(state: &mut GameState, cards: &[Card]) {
    let actions = legal_actions(state, cards);
    let action = actions[state.rng.below(actions.len())];
    apply_action(state, cards, action);
}

fn play_games(cards: &[Card], deck: &[usize], seconds: f64) -> Totals {
    let mut totals = Totals { games: 0, actions: 0, turns: 0, first_player_wins: 0 };
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs_f64(seconds) {
        let first_player = totals.games as usize % 2;
        let mut state = new_state(deck, totals.games as u64);
        while state.winner.is_none() {
            play_random_move(&mut state, cards);
            totals.actions += 1;
        }

        totals.games += 1;
        totals.turns += state.turn;
        if state.winner == Some(first_player) {
            totals.first_player_wins += 1;
        }
    }
    totals
}

fn search_positions(cards: &[Card], deck: &[usize]) -> Vec<GameState> {
    let mut positions = Vec::new();
    for moves in SEARCH_AFTER {
        let mut found = 0;
        let mut seed = 0;
        while found < SEARCH_GAMES {
            let mut state = new_state(deck, seed);
            for _ in 0..moves {
                if state.winner.is_none() {
                    play_random_move(&mut state, cards);
                }
            }
            if state.winner.is_none() {
                positions.push(state);
                found += 1;
            }
            seed += 1;
        }
    }
    positions
}

/// Iterations per second. Every position gets the same number, so quick late-game searches don't count for more.
fn search_speed(positions: &[GameState], cards: &[Card]) -> f64 {
    let start = Instant::now();
    for (i, position) in positions.iter().enumerate() {
        let mut agent = IsmctsAgent::new(i as u64, Budget::Iterations(SEARCH_ITERATIONS));
        agent.search(position, cards);
    }
    (SEARCH_ITERATIONS as usize * positions.len()) as f64 / start.elapsed().as_secs_f64()
}
