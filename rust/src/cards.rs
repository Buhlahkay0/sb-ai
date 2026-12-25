use std::fs;

use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub enum CardType {
    Unit,
    Structure,
}

pub struct Card {
    pub card_id: String,
    pub card_type: CardType,
    pub cost: i32,
    pub strength: i32,
    pub movement: i32,
}

/// Load only the cards a game needs. Everywhere else, a card is its position in this list,
/// because comparing numbers is much faster than comparing text.
pub fn load_cards(path: &str, card_ids: &[String]) -> Vec<Card> {
    let text = fs::read_to_string(path).expect("could not read the card file");
    let data: Value = serde_json::from_str(&text).expect("the card file is not valid JSON");

    let mut cards = Vec::new();
    for card_id in card_ids {
        let info = &data[card_id];
        // Stop instead of playing a card without its ability
        if !info["ability_id"].is_null() {
            panic!("{card_id} has an ability, which the Rust engine can't do yet");
        }
        let card_type = match info["type"].as_str() {
            Some("unit") => CardType::Unit,
            Some("structure") => CardType::Structure,
            _ => panic!("{card_id} is missing or has a type the Rust engine can't do yet"),
        };
        cards.push(Card {
            card_id: card_id.clone(),
            card_type,
            cost: number(&info["cost"]),
            strength: number(&info["strength"]),
            movement: number(&info["movement"]),
        });
    }
    cards
}

/// Structures have no movement in the card file, so a missing number counts as 0
fn number(value: &Value) -> i32 {
    value.as_i64().unwrap_or(0) as i32
}
