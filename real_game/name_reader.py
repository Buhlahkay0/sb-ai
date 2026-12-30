"""Read a card's name one letter at a time, then find the card in our list with the closest name.

The letters don't all have to be right. If we read DOPPELROCKS, only Doppelbocks comes close.
"""

import json
from difflib import SequenceMatcher
from pathlib import Path

from real_game.characters import TextSpot, cut_characters, load_characters, read_character

LETTERS = load_characters(Path(__file__).parent / "letters")
LETTER_CUTOFF = 0.7

# Where the name is on an opened card
OPENED_NAME = TextSpot(826, 238, 278, 34, 14, 20)

# How much of the name has to be right, where 1.0 is all of it
NAME_CUTOFF = 0.6

CARD_FILE = Path(__file__).parent.parent / "data" / "all_cards.json"


def simplify(name):
    """Only the capital letters and digits, because spaces, dashes and apostrophes aren't read."""
    return "".join(character for character in name.upper() if character.isalnum())


def load_names():
    with open(CARD_FILE) as file:
        return {card: simplify(info["name"]) for card, info in json.load(file).items()}


NAMES = load_names()


def read_letters(picture, spot):
    letters = [read_character(letter, LETTERS, LETTER_CUTOFF) for _, letter in cut_characters(picture, spot)]
    return "".join(letter or "?" for letter in letters)


def closest_card(text, cutoff=NAME_CUTOFF):
    """The card with the closest name and how close it is, or None and 0 if none are close enough."""
    best_card, best_score = None, 0
    for card, name in NAMES.items():
        score = SequenceMatcher(None, text, name, autojunk=False).ratio()
        if score >= cutoff and score > best_score:
            best_card, best_score = card, score
    return best_card, best_score
