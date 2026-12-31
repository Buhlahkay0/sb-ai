"""Read the numbers on the screen, one digit at a time.

The mana, the bases and the cards use different lettering, so each has its own folder of pictures of 0 to 9.
"""

from pathlib import Path

from real_game.characters import TextSpot, cut_characters, load_characters, read_character
from real_game.screens import fit_to_screen

DIGIT_FOLDER = Path(__file__).parent / "digits"
DIGITS = {name: load_characters(DIGIT_FOLDER / name) for name in ("mana", "base", "card")}

# The right digit scores at least 0.91 and the wrong ones at most 0.83
DIGIT_CUTOFF = 0.88

# Which digit pictures to use, and where the number is
SPOTS = {
    # The gem's edge is almost as bright as the digits and touches the 1 in 10, so only the brightest parts count
    "my_mana": ("mana", TextSpot(452, 855, 50, 36, 20, 26, cutoff=0.7)),
    "enemy_mana": ("mana", TextSpot(452, 38, 50, 36, 20, 26, cutoff=0.7)),
    # The bases move a little from board to board, so these areas are bigger
    "my_base": ("base", TextSpot(920, 690, 64, 80, 16, 24, dark_text=True)),
    "enemy_base": ("base", TextSpot(932, 42, 64, 60, 16, 24, dark_text=True)),
    "strength": ("card", TextSpot(826, 702, 60, 44, 25, 31)),
    # Just the digit after the word LEVEL
    "level": ("card", TextSpot(986, 718, 18, 24, 9, 18)),
}


def cut_digits(picture, spot):
    characters = cut_characters(picture, spot)
    # The digits of a number are level with each other, but the castle under a base's health is lower
    top = min((y for y, _ in characters), default=0)
    return [digit for y, digit in characters if y - top <= 3]


def read_number(picture, name):
    """The number at one of the SPOTS, or None if it isn't there or has a digit we don't know."""
    lettering, spot = SPOTS[name]
    picture = fit_to_screen(picture)
    digits = [read_character(digit, DIGITS[lettering], DIGIT_CUTOFF) for digit in cut_digits(picture, spot)]
    if not digits or None in digits:
        return None
    return int("".join(digits))
