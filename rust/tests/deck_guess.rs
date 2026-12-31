use std::fs;

use serde_json::{Value, json};

use stormbound::belief::determinize;
use stormbound::cards::{Card, load_cards};
use stormbound::deck_guess::{DeckGuesser, GuessSettings};
use stormbound::draw::setup_deck;
use stormbound::ismcts::{Budget, IsmctsAgent};
use stormbound::rng::Rng;
use stormbound::state::{GameState, PastMove};

const CARD_FILE: &str = "../data/all_cards.json";

fn read_json(path: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// Every finished card at level 5, and the settings from the real file
fn all_cards() -> (Vec<Card>, Value) {
    let mut card_ids = Vec::new();
    for (name, card) in read_json(CARD_FILE).as_object().unwrap() {
        let finished = card["ability"].is_null() || card["ability_id"].is_string();
        if finished && card["token"] != true {
            card_ids.push(format!("{name}:5"));
        }
    }
    let mut settings = read_json("../data/deck_guess.json");
    settings["cards"] = json!(card_ids);
    (load_cards(CARD_FILE, &card_ids), settings)
}

fn find(cards: &[Card], card_id: &str) -> usize {
    cards.iter().position(|card| card.card_id == card_id).unwrap()
}

fn deck(cards: &[Card], name: &str) -> Vec<usize> {
    let data = read_json(&format!("../data/decks/{name}.json"));
    let names = data["cards"].as_array().unwrap();
    names.iter().map(|name| find(cards, &format!("{}:5", name.as_str().unwrap()))).collect()
}

/// Player 0 is the one guessing. Player 1 has already played some cards.
fn game(cards: &[Card], enemy_deck: &[usize], played: &[usize]) -> GameState {
    let mut state = GameState::new(0, Rng::new(1));
    setup_deck(&mut state, 0, &deck(cards, "ironclad"));
    setup_deck(&mut state, 1, enemy_deck);
    state.players[1].history = played.iter().map(|&card| PastMove::Play(card)).collect();
    state
}

fn guesses(cards: &[Card], settings: &Value, state: &GameState, count: u64) -> Vec<Vec<usize>> {
    let guesser = DeckGuesser::new(&GuessSettings::new(settings, cards), state, cards, 0);
    let mut rng = Rng::new(5);
    (0..count).map(|_| guesser.guess(&mut rng)).collect()
}

/// How many of the decks have this card
fn share(decks: &[Vec<usize>], card: usize) -> f64 {
    decks.iter().filter(|deck| deck.contains(&card)).count() as f64 / decks.len() as f64
}

#[test]
fn guessed_decks_are_legal_and_have_every_card_they_played() {
    let (cards, settings) = all_cards();
    let swarm = deck(&cards, "swarm");
    let played = &swarm[..4];
    for guess in guesses(&cards, &settings, &game(&cards, &swarm, played), 2000) {
        assert_eq!(guess.len(), 12);
        for (position, card) in guess.iter().enumerate() {
            assert!(!guess[..position].contains(card), "{} is in the deck twice", cards[*card].name);
            assert!(["Neutral", "Swarm"].contains(&cards[*card].faction.as_str()));
            assert!(!cards[*card].token);
        }
        assert!(played.iter().all(|card| guess.contains(card)));
    }
}

#[test]
fn the_guess_never_uses_cards_they_have_not_played() {
    let (cards, settings) = all_cards();
    let swarm = deck(&cards, "swarm");
    // The two decks only share their faction and the first four cards
    let mut other = swarm[..4].to_vec();
    for (position, card) in cards.iter().enumerate() {
        if card.faction == "Swarm" && !card.token && other.len() < 12 && !swarm.contains(&position) {
            other.push(position);
        }
    }
    let mut real = game(&cards, &swarm, &swarm[..4]);
    let mut changed = game(&cards, &other, &swarm[..4]);
    real.players[1].history.push(PastMove::Discard(swarm[7]));
    changed.players[1].history.push(PastMove::Discard(other[9]));

    let guess = |state: &GameState, seed| {
        let guesser = DeckGuesser::new(&GuessSettings::new(&settings, &cards), state, &cards, 0);
        let world = determinize(state, &cards, 0, Some(&guesser), &mut Rng::new(seed));
        let them = &world.players[1];
        let deck: Vec<(usize, f64)> = them.deck.iter().map(|entry| (entry.card, entry.weight)).collect();
        (them.hand.clone(), deck, them.deck_list.clone())
    };
    for seed in 0..500 {
        assert!(guess(&real, seed) == guess(&changed, seed));
    }

    let search = |state: &GameState| {
        let mut agent = IsmctsAgent::new(3, Budget::Iterations(300));
        agent.deck_guess = Some(GuessSettings::new(&settings, &cards));
        agent.choose_action(state, &cards);
        agent.votes
    };
    assert!(search(&real) == search(&changed));
}

#[test]
fn a_card_at_another_level_is_not_an_extra_choice() {
    let (_, settings) = all_cards();
    let mut card_ids: Vec<String> =
        settings["cards"].as_array().unwrap().iter().map(|card_id| card_id.as_str().unwrap().to_string()).collect();
    card_ids.push("doppelbocks:3".to_string());
    card_ids.push("mischiefs:2".to_string());
    let cards = load_cards(CARD_FILE, &card_ids);
    let mut enemy_deck = deck(&cards, "swarm");
    let doppelbocks = find(&cards, "doppelbocks:3");
    let mischiefs = find(&cards, "mischiefs:2");
    enemy_deck[1] = doppelbocks;
    enemy_deck[7] = mischiefs;

    let decks = guesses(&cards, &settings, &game(&cards, &enemy_deck, &[doppelbocks]), 2000);
    assert_eq!(share(&decks, doppelbocks), 1.0);
    assert_eq!(share(&decks, find(&cards, "doppelbocks:5")), 0.0);
    // They haven't played this one, so nobody can know its level
    assert_eq!(share(&decks, mischiefs), 0.0);
    assert!(share(&decks, find(&cards, "mischiefs:5")) > 0.0);
}

#[test]
fn a_returned_temple_counts_as_the_normal_card() {
    let (cards, settings) = all_cards();
    let temple = find(&cards, "temple_of_space:5");
    let copy = cards[temple].cheaper_copy.unwrap();
    let mut state = game(&cards, &deck(&cards, "w"), &[temple]);
    state.players[1].history.push(PastMove::Return(copy));
    state.players[1].history.push(PastMove::Play(copy));
    for guess in guesses(&cards, &settings, &state, 500) {
        assert_eq!(guess.iter().filter(|&&card| card == temple).count(), 1);
        assert!(!guess.contains(&copy));
    }
}

#[test]
fn popular_cards_are_guessed_more_often() {
    let (cards, settings) = all_cards();
    let state = game(&cards, &deck(&cards, "swarm"), &[]);
    let decks = guesses(&cards, &settings, &state, 5000);
    let recruits = share(&decks, find(&cards, "gifted_recruits:5"));
    let sailors = share(&decks, find(&cards, "westwind_sailors:5"));
    let unlisted = share(&decks, find(&cards, "shady_ghoul:5"));
    assert!(recruits > sailors && sailors > unlisted && unlisted > 0.0, "{recruits} {sailors} {unlisted}");
}

#[test]
fn the_curve_and_the_cross_off_change_the_costs() {
    let (cards, mut settings) = all_cards();
    let swarm = deck(&cards, "swarm");
    let two_drops: Vec<usize> = swarm.iter().copied().filter(|&card| cards[card].cost == 2).collect();
    assert_eq!(two_drops.len(), 3);
    // How many 2-drops are in the cards they haven't played, on average
    let hidden_twos = |settings: &Value, played: &[usize]| {
        let decks = guesses(&cards, settings, &game(&cards, &swarm, played), 4000);
        let twos: usize = decks.iter().flatten().filter(|&&card| cards[card].cost == 2).count();
        twos as f64 / decks.len() as f64 - played.len() as f64
    };

    let ours = hidden_twos(&settings, &[]);
    assert!((ours - 2.38).abs() < 0.2, "{ours}");
    let after_playing = hidden_twos(&settings, &two_drops);
    assert!(after_playing < ours - 0.8, "{after_playing}");
    settings["cross_off"] = json!(0);
    assert!(hidden_twos(&settings, &two_drops) > after_playing + 0.5);

    settings["cross_off"] = json!(0.5);
    settings["curve"] = json!("kitty");
    let kitty = hidden_twos(&settings, &[]);
    assert!((kitty - 3.36).abs() < 0.3, "{kitty}");
}
