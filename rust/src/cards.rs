use std::fs;

use serde_json::Value;

use crate::abilities::Ability;
use crate::effects::Kind;

#[derive(Clone, Copy, PartialEq)]
pub enum CardType {
    Unit,
    Structure,
    Spell,
}

pub struct Card {
    pub card_id: String,
    pub card_type: CardType,
    pub cost: i32,
    pub strength: i32,
    pub movement: i32,
    pub ability: Option<Ability>,
    pub amount: i32,
    /// What a spell can target. None means no target.
    pub target: Option<Kind>,
    /// The strongest thing a spell can target, like 18 for Broken Truce. None means no limit.
    pub target_max_strength: Option<i32>,
    /// The card this one spawns, if any
    pub spawn: Option<usize>,
}

/// Load the cards a game needs, and any cards they spawn. Everywhere else, a card is its position in this list,
/// because comparing numbers is much faster than comparing text.
pub fn load_cards(path: &str, card_ids: &[String]) -> Vec<Card> {
    let text = fs::read_to_string(path).expect("could not read the card file");
    let data: Value = serde_json::from_str(&text).expect("the card file is not valid JSON");

    let mut all_ids = card_ids.to_vec();
    for card_id in card_ids {
        if let Some(spawn) = data[card_id]["spawn"].as_str() {
            if !all_ids.contains(&spawn.to_string()) {
                all_ids.push(spawn.to_string());
            }
        }
    }

    let mut cards = Vec::new();
    for card_id in &all_ids {
        let info = &data[card_id];
        let card_type = match info["type"].as_str() {
            Some("unit") => CardType::Unit,
            Some("structure") => CardType::Structure,
            Some("spell") => CardType::Spell,
            _ => panic!("{card_id} is missing or has an unknown type"),
        };
        cards.push(Card {
            card_id: card_id.clone(),
            card_type,
            cost: number(&info["cost"]),
            strength: number(&info["strength"]),
            movement: number(&info["movement"]),
            ability: info["ability_id"].as_str().map(Ability::from_name),
            amount: number(&info["amount"]),
            target: info["target"].as_str().map(Kind::from_name),
            target_max_strength: info["target_max_strength"].as_i64().map(|limit| limit as i32),
            spawn: all_ids.iter().position(|id| info["spawn"] == *id),
        });
    }
    cards
}

/// Some cards have no movement, strength or amount in the card file, so a missing number counts as 0
fn number(value: &Value) -> i32 {
    value.as_i64().unwrap_or(0) as i32
}
