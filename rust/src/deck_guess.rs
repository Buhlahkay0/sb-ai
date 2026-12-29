//! Guessing the deck of an opponent whose deck list is hidden. The numbers come from data/deck_guess.json, and Python
//! adds the list of cards that can be guessed.
use serde_json::Value;

use crate::cards::Card;
use crate::draw::{DeckCard, pick_weighted};
use crate::effects::opponent;
use crate::rng::Rng;
use crate::state::{GameState, PastMove};

/// Costs 1 to 6 each have their own spot on the curve, and everything from 7 up shares the last one
const CURVE_SIZE: usize = 7;

pub struct GuessSettings {
    /// How many cards of each cost an average deck has
    curve: [f64; CURVE_SIZE],
    /// How much of a card to take off the curve for every card of that cost already in the deck
    cross_off: f64,
    /// The curve never drops below this, so no cost is ever ruled out
    minimum: f64,
    /// The chance that a deck has each card, in the same order as the card list, if its faction can use it.
    /// 0 for cards that can't be guessed.
    popularity: Vec<f64>,
}

impl GuessSettings {
    pub fn new(settings: &Value, cards: &[Card]) -> GuessSettings {
        let chosen = settings["curve"].as_str().unwrap();
        let numbers = settings["curves"][chosen].as_array().unwrap_or_else(|| panic!("there is no {chosen} curve"));
        assert_eq!(numbers.len(), CURVE_SIZE, "a curve needs a number for costs 1 to 6 and one for 7 and up");
        let mut curve = [0.0; CURVE_SIZE];
        for (i, number) in numbers.iter().enumerate() {
            curve[i] = number.as_f64().unwrap();
        }
        let guessable = settings["cards"].as_array().unwrap();
        let mut popularity = Vec::new();
        for card in cards {
            let can_guess = guessable.iter().any(|card_id| *card_id == card.card_id);
            popularity.push(if can_guess { card_popularity(card, settings) } else { 0.0 });
        }
        GuessSettings {
            curve,
            cross_off: settings["cross_off"].as_f64().unwrap(),
            minimum: settings["minimum"].as_f64().unwrap(),
            popularity,
        }
    }
}

/// Kitty counts how many of all decks have a card. Only one faction can use a faction card, so it's in a bigger share
/// of that faction's decks.
fn card_popularity(card: &Card, settings: &Value) -> f64 {
    let neutral = card.faction == "Neutral";
    match settings["popularity"][base_name(card)].as_f64() {
        Some(share) if neutral => share,
        Some(share) => share / settings["faction_share"].as_f64().unwrap(),
        None if neutral => settings["unlisted_neutral"].as_f64().unwrap(),
        None => settings["unlisted_faction"].as_f64().unwrap(),
    }
}

/// The card ID without its level
fn base_name(card: &Card) -> &str {
    card.card_id.split(':').next().unwrap()
}

/// Makes up decks for one opponent at one point in the game
pub struct DeckGuesser {
    /// The cards they have played
    seen: Vec<usize>,
    deck_size: usize,
    /// How many more cards of each cost to expect
    curve: [f64; CURVE_SIZE],
    cross_off: f64,
    minimum: f64,
    /// The cards they could still have, by cost. A card's weight is its popularity.
    choices: [Vec<DeckCard>; CURVE_SIZE],
}

impl DeckGuesser {
    /// The only thing this takes from the real deck list is its faction, which both players see, and its size
    pub fn new(settings: &GuessSettings, state: &GameState, cards: &[Card], player: usize) -> DeckGuesser {
        let them = &state.players[opponent(player)];
        let faction = them.deck_list.iter().map(|&card| &cards[card].faction).find(|faction| *faction != "Neutral");

        let mut seen = Vec::new();
        for past_move in &them.history {
            if let PastMove::Play(card) = past_move {
                let card = cards[*card].copy_of.unwrap_or(*card);
                if !seen.contains(&card) {
                    seen.push(card);
                }
            }
        }

        let mut guesser = DeckGuesser {
            seen,
            deck_size: them.deck_list.len(),
            curve: settings.curve,
            cross_off: settings.cross_off,
            minimum: settings.minimum,
            choices: Default::default(),
        };
        for &card in &guesser.seen {
            guesser.curve[curve_spot(&cards[card])] -= settings.cross_off;
        }
        for (position, card) in cards.iter().enumerate() {
            let weight = settings.popularity[position];
            let legal = card.faction == "Neutral" || Some(&card.faction) == faction;
            // They could have played it at a different level
            let already_seen = guesser.seen.iter().any(|&seen| base_name(&cards[seen]) == base_name(card));
            if weight > 0.0 && legal && !already_seen {
                guesser.choices[curve_spot(card)].push(DeckCard { card: position, weight });
            }
        }
        guesser
    }

    /// The cards they have played, plus a guess for each one they haven't
    pub fn guess(&self, rng: &mut Rng) -> Vec<usize> {
        let mut deck = self.seen.clone();
        let mut curve = self.curve;
        let mut left = [0; CURVE_SIZE];
        for cost in 0..CURVE_SIZE {
            left[cost] = self.choices[cost].len();
        }

        while deck.len() < self.deck_size {
            let mut costs = [DeckCard { card: 0, weight: 0.0 }; CURVE_SIZE];
            for cost in 0..CURVE_SIZE {
                let weight = if left[cost] == 0 { 0.0 } else { curve[cost].max(self.minimum) };
                costs[cost] = DeckCard { card: cost, weight };
            }
            let cost = pick_weighted(rng, &costs);
            let choices = &self.choices[cost];
            let mut card = choices[pick_weighted(rng, choices)].card;
            while deck.contains(&card) {
                card = choices[pick_weighted(rng, choices)].card;
            }
            deck.push(card);
            curve[cost] -= self.cross_off;
            left[cost] -= 1;
        }
        deck
    }
}

fn curve_spot(card: &Card) -> usize {
    card.cost.clamp(1, CURVE_SIZE as i32) as usize - 1
}
