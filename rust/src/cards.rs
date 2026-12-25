use std::fs;

use serde_json::Value;

use crate::abilities::Ability;
use crate::effects::Kind;
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq)]
pub enum CardType {
    Unit,
    Structure,
    Spell,
}

/// How strong an ability is. Most are one number, but some are random, like the 1-2 strength Satyr from a level 3
/// Doppelbocks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Amount {
    pub low: i32,
    pub high: i32,
}

impl Amount {
    pub fn roll(self, rng: &mut Rng) -> i32 {
        if self.low == self.high {
            return self.low;
        }
        self.low + rng.below((self.high - self.low + 1) as usize) as i32
    }
}

pub struct Card {
    /// Includes the level if it has one, like "doppelbocks:3"
    pub card_id: String,
    pub card_type: CardType,
    pub cost: i32,
    pub strength: i32,
    pub movement: i32,
    pub ability: Option<Ability>,
    pub amount: Amount,
    /// For abilities with two numbers, like the damage Broken Truce does to its own base
    pub second_amount: Amount,
    /// What a spell can target. None means no target.
    pub target: Option<Kind>,
    /// The strongest thing a spell can target, like 18 for Broken Truce. None means no limit.
    pub target_max_strength: Option<i32>,
    /// The card this one spawns, if any
    pub spawn: Option<usize>,
}

/// Load the cards a game needs, and any cards they spawn. Everywhere else, a card is its position in this list,
/// because comparing numbers is much faster than comparing text.
///
/// Cards from all_cards.json need a level, like "doppelbocks:3". Cards from cards.json don't have levels.
pub fn load_cards(path: &str, card_ids: &[String]) -> Vec<Card> {
    let text = fs::read_to_string(path).expect("could not read the card file");
    let data: Value = serde_json::from_str(&text).expect("the card file is not valid JSON");

    let mut all_ids = card_ids.to_vec();
    for card_id in card_ids {
        if let Some(spawn) = data[split_level(card_id).0]["spawn"].as_str() {
            if !all_ids.contains(&spawn.to_string()) {
                all_ids.push(spawn.to_string());
            }
        }
    }

    let mut cards = Vec::new();
    for card_id in &all_ids {
        let (name, level) = split_level(card_id);
        let info = &data[name];
        let at_level = |field: &str| pick_level(&info[field], level, card_id);
        let card_type = match info["type"].as_str() {
            Some("unit") => CardType::Unit,
            Some("structure") => CardType::Structure,
            Some("spell") => CardType::Spell,
            _ => panic!("{card_id} is missing or has an unknown type"),
        };
        if info["ability"].is_string() || info["ability"].is_array() {
            assert!(info["ability_id"].is_string(), "the Rust engine can't do {name}'s ability yet");
        }
        cards.push(Card {
            card_id: card_id.clone(),
            card_type,
            cost: number(&info["cost"]),
            strength: number(at_level("strength")),
            movement: number(&info["movement"]),
            ability: info["ability_id"].as_str().map(Ability::from_name),
            amount: amount(at_level("amount")),
            second_amount: amount(at_level("second_amount")),
            target: info["target"].as_str().map(Kind::from_name),
            target_max_strength: at_level("target_max_strength").as_i64().map(|limit| limit as i32),
            spawn: all_ids.iter().position(|id| info["spawn"] == *id),
        });
    }
    cards
}

/// "doppelbocks:3" is Doppelbocks at level 3
fn split_level(card_id: &str) -> (&str, Option<usize>) {
    let Some((name, level)) = card_id.split_once(':') else {
        return (card_id, None);
    };
    match level.parse() {
        Ok(level @ 1..=5) => (name, Some(level)),
        _ => panic!("{card_id} needs a level from 1 to 5"),
    }
}

/// Anything that changes with the card's level is a list of five in the card file
fn pick_level<'a>(value: &'a Value, level: Option<usize>, card_id: &str) -> &'a Value {
    if !value.is_array() {
        return value;
    }
    let level = level.unwrap_or_else(|| panic!("{card_id} needs a level, like {card_id}:5"));
    &value[level - 1]
}

/// A number, or text like "1-2" for a random one
fn amount(value: &Value) -> Amount {
    if let Some((low, high)) = value.as_str().and_then(|text| text.split_once('-')) {
        return Amount { low: low.parse().unwrap(), high: high.parse().unwrap() };
    }
    Amount { low: number(value), high: number(value) }
}

/// Some cards have no movement, strength or amount in the card file, so a missing number counts as 0
fn number(value: &Value) -> i32 {
    value.as_i64().unwrap_or(0) as i32
}
