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


def deck_names():
    """The names of every deck file in data/decks, like "starter"."""
    names = []
    for path in sorted((DATA_FOLDER / "decks").glob("*.json")):
        names.append(path.stem)
    return names


def new_game(seed, decks, first_player=None):
    """decks is one deck name for both players, or a list with a deck name for each player.
    first_player is 0 or 1, or None to pick at random.
    """
    if isinstance(decks, str):
        decks = [decks, decks]
    all_cards = load_cards(DATA_FOLDER / "cards.json")

    deck_lists = []
    game_cards = {}
    for deck_name in decks:
        card_ids = load_deck(DATA_FOLDER / "decks" / f"{deck_name}.json", all_cards)
        deck_lists.append(card_ids)
        for card_id in card_ids:
            game_cards[card_id] = all_cards[card_id]
            # Cards that spawn units need the spawned unit's card too
            spawn = all_cards[card_id].spawn
            if spawn is not None:
                game_cards[spawn] = all_cards[spawn]

    if first_player is None:
        first_player = random.Random(seed).randrange(2)
    state = GameState(seed, game_cards, first_player)
    setup_deck(state, 0, deck_lists[0])
    setup_deck(state, 1, deck_lists[1])
    return state
