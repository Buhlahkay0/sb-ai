use std::fs;

use serde_json::Value;

use stormbound::belief::determinize;
use stormbound::cards::{Card, load_cards};
use stormbound::draw::{DeckCard, setup_deck};
use stormbound::rng::Rng;
use stormbound::rules::{apply_action, legal_actions};
use stormbound::state::{GameState, PastMove};

fn swarm_cards() -> (Vec<Card>, Vec<usize>) {
    let text = fs::read_to_string("../data/decks/swarm.json").unwrap();
    let data: Value = serde_json::from_str(&text).unwrap();
    let mut card_ids = Vec::new();
    for card_id in data["cards"].as_array().unwrap() {
        card_ids.push(card_id.as_str().unwrap().to_string());
    }
    let deck = (0..card_ids.len()).collect();
    (load_cards("../data/cards.json", &card_ids), deck)
}

fn played_game(seed: u64, moves: usize, cards: &[Card], deck: &[usize]) -> GameState {
    let mut state = GameState::new(0, Rng::new(seed));
    setup_deck(&mut state, 0, deck);
    setup_deck(&mut state, 1, deck);
    for _ in 0..moves {
        if state.winner.is_none() {
            let actions = legal_actions(&state, cards);
            let action = actions[state.rng.below(actions.len())];
            apply_action(&mut state, cards, action);
        }
    }
    state
}

/// Change everything player 0 can't see: the opponent's hand, deck, weights and cycled cards, the weights of
/// player 0's never-drawn cards, and the random generator
fn swap_hidden_cards(state: &mut GameState) {
    let mut shuffler = Rng::new(99);
    let enemy = &mut state.players[1];
    let hand_size = enemy.hand.len();
    let mut pile = enemy.deck_list.clone();
    shuffler.shuffle(&mut pile);
    enemy.hand = pile[..hand_size].to_vec();
    enemy.deck.clear();
    for &card in &pile[hand_size..] {
        enemy.deck.push(DeckCard { card, weight: shuffler.random() * 1000.0 });
    }
    for past_move in &mut enemy.history {
        if let PastMove::Cycle(card) = past_move {
            *card = (*card + 1) % pile.len();
        }
    }

    let me = &mut state.players[0];
    let mut never_drawn = Vec::new();
    for entry in &me.deck {
        if !me.history.iter().any(|past_move| past_move.card() == entry.card) {
            never_drawn.push(entry.card);
        }
    }
    for entry in &mut me.deck {
        if never_drawn.contains(&entry.card) {
            entry.weight = shuffler.random() * 1000.0;
        }
    }
    me.deck.reverse();
    state.rng = Rng::new(12345);
}

fn guess(state: &GameState, cards: &[Card], seed: u64) -> (Vec<usize>, Vec<(usize, f64)>, Vec<(usize, f64)>, f64) {
    let mut world = determinize(state, cards, 0, None, &mut Rng::new(seed));
    let mut decks = Vec::new();
    for player in &world.players {
        decks.push(player.deck.iter().map(|entry| (entry.card, entry.weight)).collect::<Vec<_>>());
    }
    let enemy_deck = decks.pop().unwrap();
    let my_deck = decks.pop().unwrap();
    (world.players[1].hand.clone(), my_deck, enemy_deck, world.rng.random())
}

#[test]
fn real_hidden_cards_never_leak_into_the_guess() {
    let (cards, deck) = swarm_cards();
    let mut enemy_cycles = 0;
    let mut hands_changed = 0;
    for seed in 0..200 {
        let real = played_game(seed, 5 + seed as usize % 25, &cards, &deck);
        let mut swapped = real.clone();
        swap_hidden_cards(&mut swapped);

        assert!(guess(&real, &cards, seed) == guess(&swapped, &cards, seed), "the guess changed in game {seed}");
        enemy_cycles += real.players[1].history.iter().filter(|past| matches!(past, PastMove::Cycle(_))).count();
        if real.players[1].hand != swapped.players[1].hand {
            hands_changed += 1;
        }
    }
    // Make sure there really was something hidden to leak
    assert!(enemy_cycles > 0);
    assert!(hands_changed > 100);
}
