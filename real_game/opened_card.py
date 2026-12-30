"""Read the big card that opens when you click a unit or a card in the sidebar."""

from dataclasses import dataclass
from pathlib import Path

import cv2

from real_game.name_reader import OPENED_NAME, closest_card, read_letters
from real_game.number_reader import read_number
from real_game.screens import best_match, fit_to_screen, is_color

EFFECT_FOLDER = Path(__file__).parent / "effects"

# Colors are blue, green, red, because that's the order OpenCV uses
BORDER_COLORS = {"my": (205, 118, 57), "enemy": (51, 58, 196)}
EFFECT_BOX_COLOR = (63, 54, 26)
COLOR_WIGGLE_ROOM = 12

# Spots on the left, right and bottom of the border
BORDER_SPOTS = [(791, 300), (791, 460), (791, 600), (1138, 300), (1138, 600), (900, 756)]

# The effects are in a column to the right of the card, and the box grows with each one
EFFECT_LEFT, EFFECT_TOP = 1152, 294
EFFECT_HEIGHT = 88
EFFECT_SPACING = 96
EFFECT_BOX_EDGE = 1149
SYMBOL_WIGGLE_ROOM = 6

# Poisoned and vitalized cancel each other, so a unit never has all five
MOST_EFFECTS = 4


@dataclass
class OpenedCard:
    owner: str | None  # "my" or "enemy", or None if we couldn't tell
    card: str | None  # the card's id, or None if we couldn't read its name
    level: int | None  # tokens don't have one
    strength: int | None  # spells don't have one, and it's also None if there's a digit we don't know
    effects: list[str]


def load_symbols():
    # We don't have a picture of poisoned yet, so it shows up as "unknown"
    symbols = {}
    for path in sorted(EFFECT_FOLDER.glob("*.png")):
        symbols[path.stem] = cv2.imread(str(path))
    return symbols


SYMBOLS = load_symbols()


def read_owner(picture):
    for owner, color in BORDER_COLORS.items():
        if all(is_color(picture, spot, color, COLOR_WIGGLE_ROOM) for spot in BORDER_SPOTS):
            return owner
    return None


def read_effects(picture):
    effects = []
    for number in range(MOST_EFFECTS):
        top = EFFECT_TOP + number * EFFECT_SPACING
        box_edge = (EFFECT_BOX_EDGE, top + EFFECT_HEIGHT // 2)
        if not is_color(picture, box_edge, EFFECT_BOX_COLOR, COLOR_WIGGLE_ROOM):
            break
        effect = best_match(picture, SYMBOLS, (EFFECT_LEFT, top), SYMBOL_WIGGLE_ROOM)
        effects.append(effect or "unknown")
    return effects


def read_opened_card(picture):
    """The opened card in a color screenshot, or None if no card is open."""
    picture = fit_to_screen(picture)
    owner = read_owner(picture)
    if owner is None:
        return None
    card, _ = closest_card(read_letters(picture, OPENED_NAME))
    level, strength = read_number(picture, "level"), read_number(picture, "strength")
    return OpenedCard(owner, card, level, strength, read_effects(picture))
