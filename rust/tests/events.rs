//! The list of events the web page shows. tests/test_rust_engine.py compares these with Python's for the older cards.
mod common;

use std::collections::HashSet;
use std::fs;

use serde_json::{Value, json};

use common::{CARD_FILE, FORT, PLAIN, board, execute, load, play, start_turn_of};
use stormbound::actions::Action;
use stormbound::belief::determinize;
use stormbound::cards::Card;
use stormbound::draw::setup_deck;
use stormbound::events::EventKind;
use stormbound::json::{describe_board, describe_events};
use stormbound::rng::Rng;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::GameState;

fn turn_events(state: &mut GameState, cards: &[Card], player: usize) -> Vec<Value> {
    state.events = Some(Vec::new());
    start_turn_of(state, cards, player);
    take_described(state, cards)
}

fn take_described(state: &mut GameState, cards: &[Card]) -> Vec<Value> {
    describe_events(&state.take_events(), cards).as_array().unwrap().clone()
}

fn kinds(events: &[Value]) -> Vec<&str> {
    events.iter().map(|event| event["kind"].as_str().unwrap()).collect()
}

#[test]
fn events_are_off_unless_turned_on() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[]);
    play(&mut state, &cards, Some((4, 1)));
    assert!(state.take_events().is_empty());
}

#[test]
fn guessed_worlds_do_not_record_events() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[]);
    setup_deck(&mut state, 0, &[PLAIN; 12]);
    setup_deck(&mut state, 1, &[PLAIN; 12]);
    state.events = Some(Vec::new());
    let mut world = determinize(&state, &cards, 0, None, &mut Rng::new(0));
    let action = legal_actions(&world, &cards)[0];
    apply_action(&mut world, &cards, action);
    assert!(world.events.is_none());
}

#[test]
fn poisoned_units_take_damage_and_then_move() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 3, 1, 5)]);
    state.board.unit_mut(3, 1).poisoned = true;
    let events = turn_events(&mut state, &cards, 0);
    assert_eq!(kinds(&events), ["end_turn", "turn_start", "damage", "move"]);
    assert_eq!(events[2]["board"][3][1]["poisoned"], true);
}

#[test]
fn frozen_units_thaw_instead_of_moving() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 3, 1, 5)]);
    state.board.unit_mut(3, 1).frozen = true;
    let events = turn_events(&mut state, &cards, 0);
    assert_eq!(kinds(&events), ["end_turn", "turn_start", "lose_status"]);
    assert_eq!(events[2]["status"], "freeze");
    assert_eq!(events[2]["board"][3][1]["frozen"], false);
}

#[test]
fn confused_units_can_attack_their_own_side() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 3, 0, 2), (0, FORT, 3, 1, 5)]);
    state.board.unit_mut(3, 0).confused = true;
    let events = turn_events(&mut state, &cards, 0);
    assert_eq!(kinds(&events), ["end_turn", "turn_start", "attack", "die"]);
    assert_eq!(events[2]["to"], json!([3, 1]));
    assert_eq!(events[2]["board"][3][1]["owner"], 0);
}

#[test]
fn curing_poison_with_vitality_shows_up_in_the_event() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 3, 1, 5)]);
    state.board.unit_mut(3, 1).poisoned = true;
    state.events = Some(Vec::new());
    stormbound::effects::vitalize(&mut state, 3, 1);
    let events = take_described(&mut state, &cards);
    assert_eq!(kinds(&events), ["vitalize"]);
    assert_eq!(events[0]["board"][3][1]["poisoned"], false);
}

#[test]
fn taking_the_events_empties_the_list() {
    let (mut state, cards) = board("gifted_recruits", 1, 0, &[(0, PLAIN, 3, 1, 9)]);
    state.events = Some(Vec::new());
    execute(&mut state, &cards, 3, 1);
    assert_eq!(kinds(&take_described(&mut state, &cards)), ["cast", "damage"]);
    assert!(take_described(&mut state, &cards).is_empty());
}

/// The units that look different on two boards. A move counts as different too.
/// Confusion wearing off doesn't, because it's used up by a step that has its own event.
fn changed_units(before: &Value, after: &Value) -> HashSet<u64> {
    let mut changed = HashSet::new();
    for row in 0..5 {
        for col in 0..4 {
            let (mut old, new) = (before[row][col].clone(), &after[row][col]);
            if old["confused"] == true && new["confused"] == false {
                old["confused"] = json!(false);
            }
            if old != *new {
                changed.extend(old["id"].as_u64());
                changed.extend(new["id"].as_u64());
            }
        }
    }
    changed
}

fn finished_cards() -> Vec<String> {
    let data: Value = serde_json::from_str(&fs::read_to_string(CARD_FILE).unwrap()).unwrap();
    let mut finished = Vec::new();
    for (name, card) in data.as_object().unwrap() {
        if card["token"].is_null() && (card["ability"].is_null() || card["ability_id"].is_string()) {
            finished.push(name.clone());
        }
    }
    finished
}

/// A game between two decks of random cards at random levels
fn random_decks(finished: &[String], seed: u64, rng: &mut Rng) -> (GameState, Vec<Card>) {
    let mut picked = finished.to_vec();
    rng.shuffle(&mut picked);
    picked.truncate(24);
    let card_ids: Vec<String> = picked.iter().map(|name| format!("{name}:{}", rng.below(5) + 1)).collect();
    let mut state = GameState::new(seed as usize % 2, Rng::new(seed));
    setup_deck(&mut state, 0, &(0..12).collect::<Vec<usize>>());
    setup_deck(&mut state, 1, &(12..24).collect::<Vec<usize>>());
    state.events = Some(Vec::new());
    (state, load(&card_ids))
}

/// Units are marked to move when movement starts, so anything that shows up after that stays put until next turn
#[test]
fn units_spawned_during_movement_wait() {
    let finished = finished_cards();
    let mut rng = Rng::new(1);
    let mut spawned = 0;
    for seed in 0..500 {
        let (mut state, cards) = random_decks(&finished, seed, &mut rng);
        while state.winner.is_none() {
            let actions = legal_actions(&state, &cards);
            let action = actions[rng.below(actions.len())];
            apply_action(&mut state, &cards, action);
            let events = state.take_events();
            if action != Action::EndTurn {
                continue;
            }

            let mut moving = false;
            let mut newcomers = HashSet::new();
            for event in events {
                match event.kind {
                    EventKind::Move { unit, .. }
                    | EventKind::Attack { attacker: unit, .. }
                    | EventKind::BaseHit { unit, .. } => {
                        assert!(!newcomers.contains(&unit.unit_id), "game {seed}: {} moved", cards[unit.card].name);
                        moving = true;
                    }
                    EventKind::Spawn { unit, .. } if moving => {
                        newcomers.insert(unit.unit_id);
                        spawned += 1;
                    }
                    _ => {}
                }
            }
        }
    }
    assert!(spawned > 300, "only {spawned} units spawned during movement");
}

/// Random games with every finished card. Whatever changes on the board or in base health has to come from an event
/// about it, so a missing event anywhere fails this.
#[test]
fn every_change_has_an_event() {
    let finished = finished_cards();
    let mut rng = Rng::new(0);
    let mut seen = HashSet::new();
    let mut placed = HashSet::new();
    for seed in 0..500 {
        let (mut state, cards) = random_decks(&finished, seed, &mut rng);
        let mut game_overs = 0;
        while state.winner.is_none() {
            let mut last_board = describe_board(&state.board, &cards);
            let mut last_health = json!([state.players[0].base_health, state.players[1].base_health]);
            let actions = legal_actions(&state, &cards);
            let action = actions[rng.below(actions.len())];
            apply_action(&mut state, &cards, action);

            for event in take_described(&mut state, &cards) {
                let kind = event["kind"].as_str().unwrap();
                for unit in changed_units(&last_board, &event["board"]) {
                    let named = event["unit"] == unit || event["target"] == unit;
                    assert!(named, "game {seed}: unit {unit} changed without an event before {event}");
                }
                if event["base_health"] != last_health {
                    assert!(["base_hit", "base_damage", "base_strengthen"].contains(&kind), "game {seed}: {event}");
                }
                if kind == "game_over" {
                    game_overs += 1;
                    assert_eq!(event["player"], json!(state.winner));
                }
                if kind == "place" || kind == "cast" {
                    placed.insert(event["card_id"].as_str().unwrap().split(':').next().unwrap().to_string());
                }
                seen.insert(kind.to_string());
                last_board = event["board"].clone();
                last_health = event["base_health"].clone();
            }
            assert_eq!(last_board, describe_board(&state.board, &cards), "game {seed} changed after its last event");
            assert_eq!(last_health, json!([state.players[0].base_health, state.players[1].base_health]));
        }
        assert_eq!(game_overs, 1, "game {seed}");
    }

    let missing: Vec<&String> = finished.iter().filter(|name| !placed.contains(*name)).collect();
    assert!(missing.is_empty(), "never played: {missing:?}");
    assert_eq!(seen.len(), 27, "some kinds of event never happened: {seen:?}");
}
