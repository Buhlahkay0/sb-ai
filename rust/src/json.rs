//! Turning cards and moves into JSON and back, for the programs that talk to Python.
use serde_json::{Value, json};

use crate::actions::Action;
use crate::cards::Card;

pub fn find_card(card_id: &Value, cards: &[Card]) -> usize {
    let position = cards.iter().position(|card| *card_id == card.card_id);
    position.expect("unknown card")
}

pub fn card_list(card_ids: &Value, cards: &[Card]) -> Vec<usize> {
    let mut found = Vec::new();
    for card_id in card_ids.as_array().unwrap() {
        found.push(find_card(card_id, cards));
    }
    found
}

pub fn describe_action(action: Action, cards: &[Card]) -> Value {
    match action {
        Action::Play { card, tile: Some((row, col)) } => json!(["play", cards[card].card_id, row, col]),
        Action::Play { card, tile: None } => json!(["play", cards[card].card_id, null, null]),
        Action::Cycle { card } => json!(["cycle", cards[card].card_id, null, null]),
        Action::EndTurn => json!(["end_turn", null, null, null]),
    }
}

pub fn describe_votes(votes: &[(Action, u32)], cards: &[Card]) -> Value {
    let mut described = Vec::new();
    for &(action, visits) in votes {
        described.push(json!([describe_action(action, cards), visits]));
    }
    Value::from(described)
}
