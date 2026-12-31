//! Turning cards and moves into JSON and back, for the programs that talk to Python.
use serde_json::{Value, json};

use crate::abilities::Trigger;
use crate::actions::Action;
use crate::cards::{Card, CardType};
use crate::deck_guess::GuessSettings;
use crate::effects::Status;
use crate::events::{Event, EventKind};
use crate::ismcts::{Budget, IsmctsAgent};
use crate::playouts::Playout;
use crate::state::{Board, COLS, ROWS, Unit};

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

/// An AI with the settings from RustAgent.settings() in agents/rust_agent.py
pub fn read_agent(settings: &Value, seed: u64, cards: &[Card]) -> IsmctsAgent {
    let budget = match settings["iterations"].as_u64() {
        Some(iterations) => Budget::Iterations(iterations as u32),
        None => Budget::Seconds(settings["seconds"].as_f64().unwrap()),
    };
    let mut agent = IsmctsAgent::new(seed, budget);
    agent.exploration = settings["exploration"].as_f64().unwrap();
    agent.playout = Playout::from_name(settings["playout"].as_str().unwrap());
    agent.trees = settings["trees"].as_u64().unwrap() as usize;
    agent.cores = settings["cores"].as_u64().unwrap() as usize;
    agent.shared = settings["shared_tree"].as_bool().unwrap();
    if settings["deck_guess"].is_object() {
        agent.deck_guess = Some(GuessSettings::new(&settings["deck_guess"], cards));
    }
    agent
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

/// Everything the web page shows about a card
pub fn describe_card(card: &Card) -> Value {
    let card_type = match card.card_type {
        CardType::Unit => "unit",
        CardType::Structure => "structure",
        CardType::Spell => "spell",
    };
    // When a unit on the board can still use its ability. The page marks these units.
    let trigger = match card.trigger() {
        Some(Trigger::Death) => Some("death"),
        Some(Trigger::TurnStart) => Some("turn_start"),
        Some(Trigger::Survive) => Some("survive"),
        Some(Trigger::BeforeMove) => Some("before_move"),
        Some(Trigger::BeforeAttack) => Some("before_attack"),
        Some(Trigger::AfterAttack) => Some("after_attack"),
        Some(Trigger::Play | Trigger::Spell) | None => None,
    };
    let unit_types: Vec<String> = card.unit_types.iter().map(|unit_type| format!("{unit_type:?}")).collect();
    json!({
        "card_id": card.card_id,
        "level": card.level,
        "name": card.name,
        "card_type": card_type,
        "cost": card.cost,
        "strength": card.strength,
        "movement": card.movement,
        "unit_type": unit_types,
        "ability": card.text,
        "faction": card.faction,
        "token": card.token,
        "trigger": trigger,
    })
}

/// Five rows of four tiles, with null for the empty ones
pub fn describe_board(board: &Board, cards: &[Card]) -> Value {
    let mut rows = Vec::new();
    for row in 0..ROWS {
        let mut tiles = Vec::new();
        for col in 0..COLS {
            tiles.push(board.get(row, col).map(|unit| describe_unit(unit, cards)));
        }
        rows.push(tiles);
    }
    json!(rows)
}

fn describe_unit(unit: Unit, cards: &[Card]) -> Value {
    json!({
        "id": unit.unit_id,
        "owner": unit.owner,
        "card_id": cards[unit.card].card_id,
        "strength": unit.strength,
        "vitalized": unit.vitalized,
        "poisoned": unit.poisoned,
        "frozen": unit.frozen,
        "confused": unit.confused,
        "disabled": unit.disabled,
    })
}

pub fn describe_events(events: &[Event], cards: &[Card]) -> Value {
    let mut described = Vec::new();
    for event in events {
        let mut fields = describe_kind(event.kind, cards);
        fields["board"] = describe_board(&event.board, cards);
        fields["base_health"] = json!(event.base_health);
        fields["frontlines"] = json!(event.frontlines);
        described.push(fields);
    }
    Value::from(described)
}

fn describe_kind(kind: EventKind, cards: &[Card]) -> Value {
    let card_id = |card: usize| &cards[card].card_id;
    // Most events are about one unit, so they start out the same
    let about = |name: &str, unit: Unit| {
        json!({"kind": name, "player": unit.owner, "unit": unit.unit_id, "card_id": card_id(unit.card)})
    };
    let on_tile = |name: &str, unit: Unit, at| {
        let mut fields = about(name, unit);
        fields["at"] = json!(at);
        fields
    };
    let with_amount = |name: &str, unit: Unit, at, amount| {
        let mut fields = on_tile(name, unit, at);
        fields["amount"] = json!(amount);
        fields
    };

    match kind {
        EventKind::EndTurn { player } => json!({"kind": "end_turn", "player": player}),
        EventKind::TurnStart { player } => json!({"kind": "turn_start", "player": player}),
        EventKind::GameOver { player } => json!({"kind": "game_over", "player": player}),
        EventKind::Cast { player, card, at } => {
            json!({"kind": "cast", "player": player, "card_id": card_id(card), "at": at})
        }
        EventKind::Cycle { player, card } => json!({"kind": "cycle", "player": player, "card_id": card_id(card)}),
        EventKind::Discard { player, card } => json!({"kind": "discard", "player": player, "card_id": card_id(card)}),
        EventKind::GainMana { player, amount } => json!({"kind": "gain_mana", "player": player, "amount": amount}),
        EventKind::LoseMana { player, amount } => json!({"kind": "lose_mana", "player": player, "amount": amount}),
        EventKind::BaseDamage { player, target_player, amount } => {
            json!({"kind": "base_damage", "player": player, "target_player": target_player, "amount": amount})
        }
        EventKind::BaseStrengthen { player, amount } => {
            json!({"kind": "base_strengthen", "player": player, "amount": amount})
        }
        EventKind::BaseHit { unit, from, target_player, damage } => {
            let mut fields = about("base_hit", unit);
            fields["from"] = json!(from);
            fields["target_player"] = json!(target_player);
            fields["damage"] = json!(damage);
            fields
        }
        EventKind::Move { unit, from, to } => {
            let mut fields = about("move", unit);
            fields["from"] = json!(from);
            fields["to"] = json!(to);
            fields
        }
        EventKind::Attack { attacker, from, defender, to, damage } => {
            let mut fields = about("attack", attacker);
            fields["from"] = json!(from);
            fields["target"] = json!(defender.unit_id);
            fields["target_card_id"] = json!(card_id(defender.card));
            fields["to"] = json!(to);
            fields["damage"] = json!(damage);
            fields
        }
        EventKind::Die { unit, at } => {
            let mut fields = on_tile("die", unit, at);
            fields["strength"] = json!(unit.strength);
            fields
        }
        EventKind::Place { unit, at } => on_tile("place", unit, at),
        EventKind::Spawn { unit, at } => on_tile("spawn", unit, at),
        EventKind::Destroy { unit, at } => on_tile("destroy", unit, at),
        EventKind::Damage { unit, at, amount } => with_amount("damage", unit, at, amount),
        EventKind::LoseStrength { unit, at, amount } => with_amount("lose_strength", unit, at, amount),
        EventKind::Strengthen { unit, at, amount } => with_amount("strengthen", unit, at, amount),
        EventKind::Speed { unit, at, amount } => with_amount("speed", unit, at, amount),
        EventKind::GiveStatus { unit, at, status } => on_tile(status_name(status), unit, at),
        EventKind::LoseStatus { unit, at, status } => {
            let mut fields = on_tile("lose_status", unit, at);
            fields["status"] = json!(status_name(status));
            fields
        }
    }
}

fn status_name(status: Status) -> &'static str {
    match status {
        Status::Poison => "poison",
        Status::Vitality => "vitalize",
        Status::Freeze => "freeze",
        Status::Confusion => "confuse",
        Status::Disable => "disable",
    }
}
