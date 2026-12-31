use crate::cards::{Card, UnitType};
use crate::deck_guess::DeckGuesser;
use crate::draw::{DeckCard, HAND_SIZE, next_weight, opening_weights, pick_weighted};
use crate::effects::opponent;
use crate::rng::Rng;
use crate::state::{GameState, PastMove};

/// Return a copy of the game where everything this player can't see has been replaced by a guess.
/// The guess only uses what the player is allowed to know, so the real hidden cards never leak in.
/// Without a guesser, the player knows the opponent's deck list.
pub fn determinize(
    state: &GameState,
    cards: &[Card],
    player: usize,
    guesser: Option<&DeckGuesser>,
    rng: &mut Rng,
) -> GameState {
    let mut world = state.clone();
    world.rng = Rng::new(rng.below(1 << 32) as u64);
    world.events = None;

    world.players[player].deck = guess_own_deck(state, player, rng);

    // The opponent's hand is guessed by drawing from their deck using the guessed weights
    let other = &mut world.players[opponent(player)];
    if let Some(guesser) = guesser {
        other.deck_list = guesser.guess(rng);
    }
    let (mut copies, known) = guess_weights(cards, &other.deck_list, &public_history(&other.history), rng);
    let hand_size = other.hand.len();
    other.hand.clear();
    other.hand.extend(known);
    while other.hand.len() < hand_size {
        let position = pick_weighted(rng, &copies);
        other.hand.push(copies.remove(position).card);
    }
    other.deck = copies;
    world
}

/// What the other player sees of a move
enum Seen {
    Play(usize),
    Cycle,
    Discard,
    Return(usize),
}

fn public_history(history: &[PastMove]) -> Vec<Seen> {
    let mut seen = Vec::with_capacity(history.len());
    for past_move in history {
        seen.push(match past_move {
            PastMove::Play(card) => Seen::Play(*card),
            PastMove::Cycle(_) => Seen::Cycle,
            PastMove::Discard(_) => Seen::Discard,
            PastMove::Return(card) => Seen::Return(*card),
        });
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

    // Never-drawn cards get a guessed opening spot, then one reweigh for every card we have sent back
    never_drawn.sort();
    let mut openings = opening_weights(me.deck_list.len());
    rng.shuffle(&mut openings);
    for i in 0..never_drawn.len() {
        let mut weight = openings[i];
        for past_move in &me.history {
            if !matches!(past_move, PastMove::Return(_)) {
                weight = next_weight(weight);
            }
        }
        deck.push(DeckCard { card: never_drawn[i], weight });
    }

    // Sort so the order of the real deck list can't leak into the guess
    deck.sort_by_key(|entry| entry.card);
    deck
}

/// Guess each card's draw weight from the deck list and the public history of plays, cycles and discards.
/// Also returns a card that must be in the hand, if there is one: a cheaper copy that came back and wasn't used yet.
fn guess_weights(
    cards: &[Card],
    deck_list: &[usize],
    history: &[Seen],
    rng: &mut Rng,
) -> (Vec<DeckCard>, Option<usize>) {
    let mut order = deck_list.to_vec();
    rng.shuffle(&mut order);
    let weights = opening_weights(order.len());
    let mut copies = Vec::with_capacity(order.len());
    for i in 0..order.len() {
        copies.push(DeckCard { card: order[i], weight: weights[i] });
    }

    let mut known = None;
    for seen in history {
        let returned = match seen {
            Seen::Return(copy) => {
                let original = cards[*copy].copy_of.unwrap();
                copies.remove(find(&copies, original));
                known = Some(*copy);
                continue;
            }
            Seen::Play(card) => {
                let position = match known {
                    Some(copy) if copy == *card => put_back(&mut copies, &mut known),
                    _ => find(&copies, *card),
                };
                // A cheaper copy goes back to its normal cost once it's played
                copies[position].card = cards[*card].copy_of.unwrap_or(*card);
                position
            }
            // Any card in their hand could be the one they cycled
            Seen::Cycle if known.is_some() && rng.below(HAND_SIZE) == 0 => put_back(&mut copies, &mut known),
            Seen::Cycle => pick_weighted(rng, &copies),
            // The card that discards is already played, so there's one card less to pick from
            Seen::Discard if known.is_some() && rng.below(HAND_SIZE - 1) == 0 => put_back(&mut copies, &mut known),
            Seen::Discard => pick_discard(rng, &copies, cards),
        };
        for copy in &mut copies {
            copy.weight = next_weight(copy.weight);
        }
        copies[returned].weight = 1.0;
    }
    (copies, known)
}

/// Any card could be the one they discarded, except a Pirate
fn pick_discard(rng: &mut Rng, copies: &[DeckCard], cards: &[Card]) -> usize {
    let mut choices = copies.to_vec();
    for choice in &mut choices {
        if cards[choice.card].unit_types.contains(&UnitType::Pirate) {
            choice.weight = 0.0;
        }
    }
    pick_weighted(rng, &choices)
}

fn find(copies: &[DeckCard], card: usize) -> usize {
    copies.iter().position(|copy| copy.card == card).expect("played card is not in the deck list")
}

/// Put the known card back with the rest and return its position
fn put_back(copies: &mut Vec<DeckCard>, known: &mut Option<usize>) -> usize {
    copies.push(DeckCard { card: known.take().unwrap(), weight: 1.0 });
    copies.len() - 1
}
