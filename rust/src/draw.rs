use crate::rng::Rng;
use crate::state::GameState;

pub const HAND_SIZE: usize = 4;

#[derive(Clone, Copy)]
pub struct DeckCard {
    pub card: usize,
    pub weight: f64,
}

pub fn next_weight(weight: f64) -> f64 {
    weight * 1.6 + 100.0
}

pub fn opening_weights(count: usize) -> Vec<f64> {
    let mut weights = Vec::new();
    let mut weight = 1.0;
    for _ in 0..count {
        weights.push(weight);
        weight = next_weight(weight);
    }
    weights
}

pub fn setup_deck(state: &mut GameState, player_index: usize, cards: &[usize]) {
    state.players[player_index].deck_list = cards.to_vec();
    let mut order = cards.to_vec();
    state.rng.shuffle(&mut order);

    let weights = opening_weights(order.len());
    let player = &mut state.players[player_index];
    for i in 0..order.len() {
        player.deck.push(DeckCard { card: order[i], weight: weights[i] });
    }
    fill_hand(state, player_index);
}

pub fn fill_hand(state: &mut GameState, player_index: usize) {
    while state.players[player_index].hand.len() < HAND_SIZE && !state.players[player_index].deck.is_empty() {
        draw_card(state, player_index);
    }
}

pub fn draw_card(state: &mut GameState, player_index: usize) {
    let player = &mut state.players[player_index];
    let position = pick_weighted(&mut state.rng, &player.deck);
    let entry = player.deck.remove(position);
    player.hand.push(entry.card);
}

/// The position in the deck of a random card, where heavier cards are more likely
pub fn pick_weighted(rng: &mut Rng, deck: &[DeckCard]) -> usize {
    let mut total = 0.0;
    for entry in deck {
        total += entry.weight;
    }

    let pick = rng.random() * total;
    let mut running = 0.0;
    for (position, entry) in deck.iter().enumerate() {
        running += entry.weight;
        if pick < running {
            return position;
        }
    }
    deck.len() - 1
}

pub fn return_to_deck(state: &mut GameState, player_index: usize, card: usize) {
    let player = &mut state.players[player_index];
    for entry in &mut player.deck {
        entry.weight = next_weight(entry.weight);
    }
    player.deck.push(DeckCard { card, weight: 1.0 });
}
