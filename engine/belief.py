import random

from engine.draw import DeckCard, next_weight, opening_weights, pick_weighted
from engine.effects import opponent


def observation(state, player):
    """Everything this player is allowed to know. The opponent's hand, their cycled cards, and hidden weights are left out."""
    other = opponent(player)
    history = [None, None]
    history[player] = list(state.history[player])
    history[other] = public_history(state.history[other])
    return {
        "player": player,
        "board": state.board.snapshot(),
        "base_health": [state.players[0].base_health, state.players[1].base_health],
        "mana": [state.players[0].mana, state.players[1].mana],
        "max_mana": [state.players[0].max_mana, state.players[1].max_mana],
        "current_player": state.current_player,
        "turn": state.turn,
        "winner": state.winner,
        "hand": list(state.players[player].hand),
        "opponent_hand_size": len(state.players[other].hand),
        "deck_lists": [list(state.deck_lists[0]), list(state.deck_lists[1])],
        "history": history,
    }


def public_history(entries):
    """What the other player sees"""
    result = []
    for entry in entries:
        if entry["kind"] == "cycle":
            result.append({"kind": "cycle", "card_id": None})
        else:
            result.append({"kind": entry["kind"], "card_id": entry["card_id"]})
    return result


def determinize(state, player, rng):
    """Return a copy of the game where everything this player can't see has been replaced by a guess.
    The guess only uses what the player is allowed to know, so the real hidden cards never leak in.
    """
    world = state.clone()
    world.rng = random.Random(rng.randrange(2 ** 32))
    world.record_events = False
    world.events = []

    world.players[player].deck = guess_own_deck(state, player, rng)

    # The opponent's hand is guessed by drawing from their deck using the guessed weights
    other_index = opponent(player)
    other = world.players[other_index]
    history = public_history(state.history[other_index])
    copies = guess_weights(state.deck_lists[other_index], history, rng)
    hand = []
    for i in range(len(other.hand)):
        entry = pick_weighted(rng, copies)
        copies.remove(entry)
        hand.append(entry.card_id)
    other.hand = hand
    other.deck = copies
    return world


def guess_own_deck(state, player, rng):
    """Our own card probabilities are known"""
    me = state.players[player]
    returned = []
    for entry in state.history[player]:
        returned.append(entry["card_id"])

    known = []
    never_drawn = []
    for entry in me.deck:
        if entry.card_id in returned:
            known.append(DeckCard(entry.card_id, entry.weight))
        else:
            never_drawn.append(entry.card_id)

    # Never-drawn cards get a guessed opening spot, then one reweigh for every card we have played or cycled
    never_drawn.sort()
    openings = opening_weights(len(state.deck_lists[player]))
    rng.shuffle(openings)
    guessed = []
    for i in range(len(never_drawn)):
        weight = openings[i]
        for entry in state.history[player]:
            weight = next_weight(weight)
        guessed.append(DeckCard(never_drawn[i], weight))

    # Sort so the order of the real deck list can't leak into the guess
    deck = known + guessed
    deck.sort(key=card_id_of)
    return deck


def card_id_of(entry):
    return entry.card_id


def guess_weights(card_ids, history, rng):
    """Guess each card's draw weight from the deck list and the public history of plays and cycles."""
    order = list(card_ids)
    rng.shuffle(order)
    weights = opening_weights(len(order))
    copies = []
    for i in range(len(order)):
        copies.append(DeckCard(order[i], weights[i]))

    for entry in history:
        if entry["card_id"] is None:
            returned = pick_weighted(rng, copies)
        else:
            returned = find_card(copies, entry["card_id"])
        for copy in copies:
            if copy is not returned:
                copy.weight = next_weight(copy.weight)
        returned.weight = 1
    return copies


def find_card(copies, card_id):
    for copy in copies:
        if copy.card_id == card_id:
            return copy
    return None
