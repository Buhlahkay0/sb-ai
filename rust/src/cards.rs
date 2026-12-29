use std::fs;

use serde_json::Value;

use crate::abilities::{Ability, Trigger, find_ability};
use crate::effects::Kind;
use crate::rng::Rng;

#[derive(Clone, Copy, PartialEq)]
pub enum CardType {
    Unit,
    Structure,
    Spell,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UnitType {
    Ancient,
    Construct,
    Dragon,
    Dwarf,
    Elder,
    Feline,
    Frostling,
    Hero,
    Knight,
    Pirate,
    Primal,
    Raven,
    Rodent,
    Satyr,
    Toad,
    Undead,
}

impl UnitType {
    /// Hero, Elder and Ancient are extra types that go on top of a primary one, like a Dragon Hero
    pub fn is_primary(self) -> bool {
        !matches!(self, UnitType::Hero | UnitType::Elder | UnitType::Ancient)
    }

    fn from_name(name: &str) -> UnitType {
        match name {
            "Ancient" => UnitType::Ancient,
            "Construct" => UnitType::Construct,
            "Dragon" => UnitType::Dragon,
            "Dwarf" => UnitType::Dwarf,
            "Elder" => UnitType::Elder,
            "Feline" => UnitType::Feline,
            "Frostling" => UnitType::Frostling,
            "Hero" => UnitType::Hero,
            "Knight" => UnitType::Knight,
            "Pirate" => UnitType::Pirate,
            "Primal" => UnitType::Primal,
            "Raven" => UnitType::Raven,
            "Rodent" => UnitType::Rodent,
            "Satyr" => UnitType::Satyr,
            "Toad" => UnitType::Toad,
            "Undead" => UnitType::Undead,
            _ => panic!("unknown unit type: {name}"),
        }
    }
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

#[derive(Clone)]
pub struct Card {
    /// Includes the level if it has one, like "doppelbocks:3"
    pub card_id: String,
    pub level: Option<usize>,
    pub name: String,
    pub faction: String,
    /// The ability as it's written on the card. Empty if there isn't one.
    pub text: String,
    /// Tokens are only ever spawned, never played
    pub token: bool,
    pub card_type: CardType,
    /// Some units have more than one, like Doctor Mia, who is a Rodent and a Hero
    pub unit_types: Vec<UnitType>,
    /// Temples are structures that some cards treat differently
    pub temple: bool,
    pub cost: i32,
    pub strength: i32,
    pub movement: i32,
    pub ability: Option<Ability>,
    pub amount: Amount,
    /// For abilities with two numbers, like the damage Broken Truce does to its own base
    pub second_amount: Amount,
    /// Only a couple of cards need this many
    pub third_amount: Amount,
    /// What a spell can target. None means no target.
    pub target: Option<Kind>,
    /// The strongest thing a spell can target, like 18 for Broken Truce. None means no limit.
    pub target_max_strength: Option<i32>,
    /// The card this one spawns, if any
    pub spawn: Option<usize>,
    /// Temple of Space can come back to your hand as a cheaper copy, which is a separate card in the list
    pub cheaper_copy: Option<usize>,
    /// The normal card, if this is the cheaper copy
    pub copy_of: Option<usize>,
}

impl Card {
    /// When the card uses its ability, or None if it doesn't have one
    pub fn trigger(&self) -> Option<Trigger> {
        self.ability.map(|ability| ability.trigger)
    }
}

/// Load the cards a game needs, and any cards they spawn. Everywhere else, a card is its position in this list,
/// because comparing numbers is much faster than comparing text.
///
/// Cards from all_cards.json need a level, like "doppelbocks:3". Cards from cards.json only come in one level.
pub fn load_cards(path: &str, card_ids: &[String]) -> Vec<Card> {
    let text = fs::read_to_string(path).expect("could not read the card file");
    let data: Value = serde_json::from_str(&text).expect("the card file is not valid JSON");

    // The list grows as it goes, because a spawned card can spawn cards too
    let mut all_ids = card_ids.to_vec();
    let mut next = 0;
    while next < all_ids.len() {
        if let Some(spawn) = spawn_id(&data, &all_ids[next]) {
            if !all_ids.contains(&spawn) {
                all_ids.push(spawn);
            }
        }
        next += 1;
    }

    let mut cards = Vec::new();
    for card_id in &all_ids {
        let (name, level) = split_level(card_id);
        let info = card_info(&data, card_id);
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
            level,
            name: info["name"].as_str().unwrap().to_string(),
            faction: info["faction"].as_str().unwrap().to_string(),
            text: at_level("ability").as_str().unwrap_or("").to_string(),
            token: info["token"] == true,
            card_type,
            unit_types: unit_types(&info["unit_type"]),
            temple: name.starts_with("temple_of_"),
            cost: number(&info["cost"]),
            strength: number(at_level("strength")),
            movement: number(&info["movement"]),
            ability: info["ability_id"].as_str().map(find_ability),
            amount: amount(at_level("amount")),
            second_amount: amount(at_level("second_amount")),
            third_amount: amount(at_level("third_amount")),
            target: info["target"].as_str().map(Kind::from_name),
            target_max_strength: at_level("target_max_strength").as_i64().map(|limit| limit as i32),
            spawn: spawn_id(&data, card_id).and_then(|spawn| all_ids.iter().position(|id| *id == spawn)),
            cheaper_copy: None,
            copy_of: None,
        });
    }
    add_cheaper_copies(&mut cards, &data);
    cards
}

fn add_cheaper_copies(cards: &mut Vec<Card>, data: &Value) {
    for original in 0..cards.len() {
        if let Some(cost) = card_info(data, &cards[original].card_id)["copy_cost"].as_i64() {
            let mut copy = cards[original].clone();
            copy.card_id += ":copy";
            copy.cost = cost as i32;
            copy.copy_of = Some(original);
            cards[original].cheaper_copy = Some(cards.len());
            cards.push(copy);
        }
    }
}

/// all_cards.json lists each card once with all its levels. cards.json lists some cards by their full ID, like
/// "felflares:1", and that's the only level it has.
fn card_info<'a>(data: &'a Value, card_id: &str) -> &'a Value {
    let (name, _) = split_level(card_id);
    data.get(card_id).unwrap_or(&data[name])
}

/// The card this one spawns. It has the same level as this card, unless it's a token or the file gives it a level.
fn spawn_id(data: &Value, card_id: &str) -> Option<String> {
    let (_, level) = split_level(card_id);
    let spawn = card_info(data, card_id)["spawn"].as_str()?;
    match level {
        Some(level) if !spawn.contains(':') && data[spawn]["token"].is_null() => Some(format!("{spawn}:{level}")),
        _ => Some(spawn.to_string()),
    }
}

/// One name, a list of names, or nothing at all for spells and structures
fn unit_types(value: &Value) -> Vec<UnitType> {
    match value {
        Value::String(name) => vec![UnitType::from_name(name)],
        Value::Array(names) => names.iter().map(|name| UnitType::from_name(name.as_str().unwrap())).collect(),
        _ => Vec::new(),
    }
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
