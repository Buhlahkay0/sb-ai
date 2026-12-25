//! Replays games that Python recorded and reports the state after every action, so a test can compare the two engines.
//! Reads the games as JSON from standard input and writes the states as JSON to standard output.
use std::io;

use serde_json::{Value, json};

use stormbound::actions::Action;
use stormbound::belief::determinize;
use stormbound::cards::{Card, load_cards};
use stormbound::draw::{DeckCard, setup_deck};
use stormbound::effects::Tile;
use stormbound::frontline::frontline;
use stormbound::rng::Rng;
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
    let first_player = game["first_player"].as_u64().unwrap() as usize;
    let mut state = GameState::new(first_player, read_numbers(&game["random_numbers"]));
    for player in 0..2 {
        setup_deck(&mut state, player, &card_list(&game["decks"][player], cards));
    }

    let mut guess_rng = read_numbers(&game["guess_numbers"]);
    let mut states = vec![describe(&state, cards)];
    for step in game["steps"].as_array().unwrap() {
        let action = match step["kind"].as_str().unwrap() {
            "play" => Action::Play {
                card: find_card(&step["card_id"], cards),
                tile: read_tile(step),
            },
            "cycle" => Action::Cycle { card: find_card(&step["card_id"], cards) },
            "end_turn" => Action::EndTurn,
            kind => panic!("unknown action: {kind}"),
        };
        apply_action(&mut state, cards, action);
        let mut description = describe(&state, cards);
        if let Some(player) = step["guess_for"].as_u64() {
            description["guess"] = describe_guess(&state, player as usize, &mut guess_rng, cards);
        }
        states.push(description);
    }
    assert_eq!(state.rng.recorded_numbers_left(), 0, "Python used more random numbers than Rust");
    assert_eq!(guess_rng.recorded_numbers_left(), 0, "Python used more random numbers to guess than Rust");
    states
}

fn read_numbers(numbers: &Value) -> Rng {
    let mut recorded = Vec::new();
    for number in numbers.as_array().unwrap() {
        recorded.push(number.as_f64().unwrap());
    }
    Rng::from_recording(recorded)
}

fn read_tile(step: &Value) -> Option<Tile> {
    let row = step["row"].as_i64()?;
    let col = step["col"].as_i64()?;
    Some((row as i32, col as i32))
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

fn describe_guess(state: &GameState, player: usize, rng: &mut Rng, cards: &[Card]) -> Value {
    let world = determinize(state, player, rng);
    let mut players = Vec::new();
    for player in &world.players {
        players.push(json!({
            "hand": describe_hand(&player.hand, cards),
            "deck": describe_deck(&player.deck, cards),
        }));
    }
    Value::from(players)
}

fn describe_hand(hand: &[usize], cards: &[Card]) -> Value {
    let mut card_ids = Vec::new();
    for &card in hand {
        card_ids.push(cards[card].card_id.clone());
    }
    Value::from(card_ids)
}

fn describe_deck(deck: &[DeckCard], cards: &[Card]) -> Value {
    let mut entries = Vec::new();
    for entry in deck {
        entries.push(json!([cards[entry.card].card_id, entry.weight]));
    }
    Value::from(entries)
}

fn describe(state: &GameState, cards: &[Card]) -> Value {
    let mut units = Vec::new();
    for row in 0..ROWS {
        for col in 0..COLS {
            if let Some(unit) = state.board.get(row, col) {
                units.push(json!({
                    "tile": [row, col],
                    "id": unit.unit_id,
                    "owner": unit.owner,
                    "card_id": cards[unit.card].card_id,
                    "strength": unit.strength,
                    "vitalized": unit.vitalized,
                    "disabled": unit.disabled,
                }));
            }
        }
    }

    let mut players = Vec::new();
    for player in &state.players {
        players.push(json!({
            "base_health": player.base_health,
            "mana": player.mana,
            "max_mana": player.max_mana,
            "hand": describe_hand(&player.hand, cards),
            "deck": describe_deck(&player.deck, cards),
            "cycled_this_turn": player.cycled_this_turn,
        }));
    }

    let mut actions = Vec::new();
    for action in legal_actions(state, cards) {
        actions.push(match action {
            Action::Play { card, tile: Some((row, col)) } => json!(["play", cards[card].card_id, row, col]),
            Action::Play { card, tile: None } => json!(["play", cards[card].card_id, null, null]),
            Action::Cycle { card } => json!(["cycle", cards[card].card_id, null, null]),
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
