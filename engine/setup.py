import json
import random
from pathlib import Path

from engine.cards import load_cards
from engine.draw import setup_deck
from engine.state import GameState

DECK_SIZE = 12
DATA_FOLDER = Path(__file__).parent.parent / "data"


def load_deck(deck_path, cards):
    with open(deck_path) as file:
        data = json.load(file)

    card_ids = data["cards"]
    if len(card_ids) != DECK_SIZE:
        raise ValueError(f"deck has {len(card_ids)} cards, needs {DECK_SIZE}")
    for card_id in card_ids:
        if card_id not in cards:
            raise ValueError(f"unknown card in deck: {card_id}")
    return card_ids


def new_game(seed, deck_name, first_player=None):
    """first_player is 0 or 1, or None to pick at random."""
    all_cards = load_cards(DATA_FOLDER / "cards.json")
    card_ids = load_deck(DATA_FOLDER / "decks" / f"{deck_name}.json", all_cards)

    deck_cards = {}
    for card_id in card_ids:
        deck_cards[card_id] = all_cards[card_id]
        # Cards that spawn units need the spawned unit's card too
        spawn = all_cards[card_id].spawn
        if spawn is not None:
            deck_cards[spawn] = all_cards[spawn]

    if first_player is None:
        first_player = random.Random(seed).randrange(2)
    state = GameState(seed, deck_cards, first_player)
    setup_deck(state, 0, card_ids)
    setup_deck(state, 1, card_ids)
    return state
