//! Chooses moves for agents/rust_agent.py. Python starts this once and leaves it running.
//! Each line it reads is a game position as JSON, and it answers each one with a line of JSON holding the chosen move.
use std::env;
use std::io;

use serde_json::{Value, json};

use stormbound::cards::{Card, load_cards};
use stormbound::depth::measure_depth;
use stormbound::draw::DeckCard;
use stormbound::ismcts::{Budget, IsmctsAgent};
use stormbound::json::{card_list, describe_action, describe_votes, find_card};
use stormbound::playouts::Playout;
use stormbound::rng::Rng;
use stormbound::state::{GameState, PastMove, PlayerState, Unit};

fn main() {
    let card_file = env::args().nth(1).expect("the first argument must be the card file");
    // This ends by itself when Python closes, because there are no more lines to read
    for line in io::stdin().lines() {
        let position: Value = serde_json::from_str(&line.unwrap()).expect("the position is not valid JSON");
        println!("{}", answer(&position, &card_file));
    }
}

fn answer(position: &Value, card_file: &str) -> Value {
    let cards = load_cards(card_file, &cards_in_game(position));
    let state = read_state(position, &cards);

    let budget = match position["iterations"].as_u64() {
        Some(iterations) => Budget::Iterations(iterations as u32),
        None => Budget::Seconds(position["seconds"].as_f64().unwrap()),
    };
    let mut agent = IsmctsAgent::new(position["seed"].as_u64().unwrap(), budget);
    agent.exploration = position["exploration"].as_f64().unwrap();
    agent.playout = Playout::from_name(position["playout"].as_str().unwrap());
    agent.trees = position["trees"].as_u64().unwrap() as usize;
    agent.cores = position["cores"].as_u64().unwrap() as usize;
    agent.shared = position["shared_tree"].as_bool().unwrap();
    agent.keep_shared_tree = position["measure_depth"] == true;

    let chosen = agent.choose_action(&state, &cards);
    let mut answer = json!({ "action": describe_action(chosen, &cards), "votes": describe_votes(&agent.votes, &cards) });
    if position["measure_depth"] == true && !agent.tree.is_empty() {
        answer["depth"] = measure_depth(&agent.tree);
    }
    answer
}

fn cards_in_game(position: &Value) -> Vec<String> {
    let mut card_ids = Vec::new();
    for player in position["players"].as_array().unwrap() {
        for card_id in player["deck_list"].as_array().unwrap() {
            card_ids.push(card_id.as_str().unwrap().to_string());
        }
    }
    card_ids.sort();
    card_ids.dedup();
    card_ids
}

fn read_state(position: &Value, cards: &[Card]) -> GameState {
    // The search guesses new worlds with their own random numbers, so this seed is never used
    let mut state = GameState::new(0, Rng::new(0));
    state.current_player = position["current_player"].as_u64().unwrap() as usize;
    state.turn = number(&position["turn"]);
    state.next_unit_id = position["next_unit_id"].as_u64().unwrap() as u32;
    state.frontline_mark = position["frontline_mark"].as_i64().map(|row| row as i32);
    for player in 0..2 {
        state.players[player] = read_player(&position["players"][player], cards);
    }
    for unit in position["units"].as_array().unwrap() {
        state.board.place(
            number(&unit["row"]),
            number(&unit["col"]),
            Unit {
                owner: unit["owner"].as_u64().unwrap() as usize,
                card: find_card(&unit["card_id"], cards),
                strength: number(&unit["strength"]),
                unit_id: unit["id"].as_u64().unwrap() as u32,
                vitalized: unit["vitalized"].as_bool().unwrap(),
                // The Python engine doesn't have these three
                poisoned: false,
                frozen: false,
                confused: false,
                disabled: unit["disabled"].as_bool().unwrap(),
                extra_movement: 0,
            },
        );
    }
    state
}

fn read_player(player: &Value, cards: &[Card]) -> PlayerState {
    let mut deck = Vec::new();
    for entry in player["deck"].as_array().unwrap() {
        deck.push(DeckCard { card: find_card(&entry[0], cards), weight: entry[1].as_f64().unwrap() });
    }

    // Python hides the opponent's hand and cycled cards by sending null. The search never looks at those,
    // it only counts them, so card 0 stands in for each one.
    let mut hand = Vec::new();
    for card_id in player["hand"].as_array().unwrap() {
        hand.push(if card_id.is_null() { 0 } else { find_card(card_id, cards) });
    }
    let mut history = Vec::new();
    for past_move in player["history"].as_array().unwrap() {
        let card_id = &past_move["card_id"];
        let card = if card_id.is_null() { 0 } else { find_card(card_id, cards) };
        history.push(if past_move["kind"] == "play" { PastMove::Play(card) } else { PastMove::Cycle(card) });
    }

    PlayerState {
        base_health: number(&player["base_health"]),
        max_mana: number(&player["max_mana"]),
        mana: number(&player["mana"]),
        hand,
        deck,
        deck_list: card_list(&player["deck_list"], cards),
        history,
        cycled_this_turn: player["cycled_this_turn"].as_bool().unwrap(),
    }
}

fn number(value: &Value) -> i32 {
    value.as_i64().expect("expected a whole number") as i32
}
