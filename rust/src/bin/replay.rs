//! Replays games that Python recorded and reports the state after every action, so a test can compare the two engines.
//! Reads the games as JSON from standard input and writes the states as JSON to standard output.
use std::io;

use serde_json::{Value, json};

use stormbound::actions::Action;
use stormbound::cards::{Card, load_cards};
use stormbound::frontline::frontline;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::{COLS, GameState, ROWS};

fn main() {
    let input: Value = serde_json::from_reader(io::stdin()).expect("the input is not valid JSON");
    let mut card_ids = Vec::new();
    for card_id in input["card_ids"].as_array().unwrap() {
        card_ids.push(card_id.as_str().unwrap().to_string());
    }
    let cards = load_cards(input["card_file"].as_str().unwrap(), &card_ids);

    let mut results = Vec::new();
    for game in input["games"].as_array().unwrap() {
        results.push(replay(game, &cards));
    }
    println!("{}", Value::from(results));
}

fn replay(game: &Value, cards: &[Card]) -> Vec<Value> {
    let mut state = GameState::new(game["first_player"].as_u64().unwrap() as usize);
    for player in 0..2 {
        state.players[player].hand = card_list(&game["hands"][player], cards);
    }

    let mut states = vec![describe(&state, cards)];
    for step in game["steps"].as_array().unwrap() {
        let action = if step["kind"] == "play" {
            Action::Play {
                card: find_card(&step["card_id"], cards),
                row: step["row"].as_i64().unwrap() as i32,
                col: step["col"].as_i64().unwrap() as i32,
            }
        } else {
            // The Rust engine can't draw yet, so it gets the cards Python drew
            let drawn = card_list(&step["drawn"], cards);
            state.players[state.current_player].hand.extend(drawn);
            Action::EndTurn
        };
        apply_action(&mut state, cards, action);
        states.push(describe(&state, cards));
    }
    states
}

fn card_list(card_ids: &Value, cards: &[Card]) -> Vec<usize> {
    let mut found = Vec::new();
    for card_id in card_ids.as_array().unwrap() {
        found.push(find_card(card_id, cards));
    }
    found
}

fn find_card(card_id: &Value, cards: &[Card]) -> usize {
    let position = cards.iter().position(|card| *card_id == card.card_id);
    position.expect("unknown card")
}

fn describe(state: &GameState, cards: &[Card]) -> Value {
    let mut units = Vec::new();
    for row in 0..ROWS {
        for col in 0..COLS {
            if let Some(unit) = state.board.get(row, col) {
                units.push(json!([row, col, unit.owner, cards[unit.card].card_id, unit.strength, unit.unit_id]));
            }
        }
    }

    let mut players = Vec::new();
    for player in &state.players {
        let mut hand = Vec::new();
        for &card in &player.hand {
            hand.push(cards[card].card_id.clone());
        }
        players.push(json!({
            "base_health": player.base_health,
            "mana": player.mana,
            "max_mana": player.max_mana,
            "hand": hand,
        }));
    }

    let mut actions = Vec::new();
    for action in legal_actions(state, cards) {
        actions.push(match action {
            Action::Play { card, row, col } => json!(["play", cards[card].card_id, row, col]),
            Action::EndTurn => json!(["end_turn", null, null, null]),
        });
    }

    json!({
        "units": units,
        "players": players,
        "current_player": state.current_player,
        "turn": state.turn,
        "winner": state.winner,
        "frontlines": [frontline(state, 0), frontline(state, 1)],
        "legal_actions": actions,
    })
}
