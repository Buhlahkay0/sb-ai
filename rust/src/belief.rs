use crate::draw::{DeckCard, next_weight, opening_weights, pick_weighted};
use crate::effects::opponent;
use crate::rng::Rng;
use crate::state::{GameState, PastMove};

/// Return a copy of the game where everything this player can't see has been replaced by a guess.
/// The guess only uses what the player is allowed to know, so the real hidden cards never leak in.
pub fn determinize(state: &GameState, player: usize, rng: &mut Rng) -> GameState {
    let mut world = state.clone();
    world.rng = Rng::new(rng.below(1 << 32) as u64);
    world.events = None;

    world.players[player].deck = guess_own_deck(state, player, rng);

    // The opponent's hand is guessed by drawing from their deck using the guessed weights
    let other = &mut world.players[opponent(player)];
    let mut copies = guess_weights(&other.deck_list, &public_history(&other.history), rng);
    for card in &mut other.hand {
        let position = pick_weighted(rng, &copies);
        *card = copies.remove(position).card;
    }
    other.deck = copies;
    world
}

/// What the other player sees: the card for every play, and None for a cycle
fn public_history(history: &[PastMove]) -> Vec<Option<usize>> {
    let mut seen = Vec::with_capacity(history.len());
    for past_move in history {
        match past_move {
            PastMove::Play(card) => seen.push(Some(*card)),
            PastMove::Cycle(_) => seen.push(None),
        }
    }
    seen
}

/// Our own card probabilities are known
fn guess_own_deck(state: &GameState, player: usize, rng: &mut Rng) -> Vec<DeckCard> {
    let me = &state.players[player];

    let mut deck = Vec::with_capacity(me.deck_list.len());
    let mut never_drawn = Vec::with_capacity(me.deck_list.len());
    for entry in &me.deck {
        if me.history.iter().any(|past_move| past_move.card() == entry.card) {
            deck.push(*entry);
        } else {
            never_drawn.push(entry.card);
        }
    }

    // Never-drawn cards get a guessed opening spot, then one reweigh for every card we have played or cycled
    never_drawn.sort();
    let mut openings = opening_weights(me.deck_list.len());
    rng.shuffle(&mut openings);
    for i in 0..never_drawn.len() {
        let mut weight = openings[i];
        for _ in &me.history {
            weight = next_weight(weight);
        }
        deck.push(DeckCard { card: never_drawn[i], weight });
    }

    // Sort so the order of the real deck list can't leak into the guess
    deck.sort_by_key(|entry| entry.card);
    deck
}

/// Guess each card's draw weight from the deck list and the public history of plays and cycles
fn guess_weights(deck_list: &[usize], history: &[Option<usize>], rng: &mut Rng) -> Vec<DeckCard> {
    let mut order = deck_list.to_vec();
    rng.shuffle(&mut order);
    let weights = opening_weights(order.len());
    let mut copies = Vec::with_capacity(order.len());
    for i in 0..order.len() {
        copies.push(DeckCard { card: order[i], weight: weights[i] });
    }

    for seen in history {
        let returned = match seen {
            Some(card) => copies.iter().position(|copy| copy.card == *card).expect("played card is not in the deck list"),
            None => pick_weighted(rng, &copies),
        };
        for copy in &mut copies {
            copy.weight = next_weight(copy.weight);
        }
        copies[returned].weight = 1.0;
    }
    copies
}
