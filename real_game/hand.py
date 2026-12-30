"""Read which cards are in our hand and where they are, so we know what to drag.

The cards are always centered on the same spot, so the number of cards tells us where each one is. We try every number
of cards and keep the one where the names match best.
"""

from dataclasses import dataclass, replace

import cv2

from real_game.characters import TextSpot
from real_game.name_reader import NAME_CUTOFF, closest_card, read_letters
from real_game.screens import fit_to_screen

HAND_CENTER = (1052, 950)
MOST_CARDS = 4
CARD_DISTANCE = 138

# The hand and the deck are drawn bigger for the rest of the turn after we cycle a card
SIZES = [1, 150 / 138]

# The name is a strip this far above the middle of the card
NAME_ABOVE_MIDDLE = 89
NAME_WIDTH, NAME_HEIGHT = 112, 18

# The letters are only 6 pixels tall, so we enlarge the strip before cutting them out
ENLARGE = 4
ENLARGED_NAME = TextSpot(0, 0, NAME_WIDTH * ENLARGE, NAME_HEIGHT * ENLARGE, 18, 36)

# We read each name twice. The first keeps thin letters whole, and the second keeps the letters of long names apart.
TEXT_CUTOFFS = [0.4, 0.5]

# Lower than for an opened card, because the letters are harder to read
HAND_NAME_CUTOFF = 0.4


@dataclass
class HandCard:
    card: str | None  # the card's id, or None if we couldn't read its name
    spot: tuple[int, int]  # the middle of the card on the 1920x1080 screen


def card_spots(count, size):
    x, y = HAND_CENTER
    return [(round(x + (number - (count - 1) / 2) * CARD_DISTANCE * size), y) for number in range(count)]


def read_card(picture, spot, size):
    """The card at a spot and how close its name is, or None and 0 if there isn't one we can read."""
    x, y = spot
    left, top = round(x - NAME_WIDTH / 2 * size), round(y - NAME_ABOVE_MIDDLE * size)
    strip = picture[top : top + round(NAME_HEIGHT * size), left : left + round(NAME_WIDTH * size)]
    strip = cv2.resize(strip, (ENLARGED_NAME.width, ENLARGED_NAME.height), interpolation=cv2.INTER_CUBIC)
    readings = [read_letters(strip, replace(ENLARGED_NAME, cutoff=cutoff)) for cutoff in TEXT_CUTOFFS]
    return max((closest_card(text, HAND_NAME_CUTOFF) for text in readings), key=lambda match: match[1])


def read_hand(picture):
    """The cards in our hand from left to right.

    At least one name has to read well, or it's just background and the hand is empty.
    """
    picture = fit_to_screen(picture)
    best_hand, best_total = [], 0
    for count in range(1, MOST_CARDS + 1):
        for size in SIZES:
            hand, scores = [], []
            for spot in card_spots(count, size):
                card, score = read_card(picture, spot, size)
                hand.append(HandCard(card, spot))
                scores.append(score)
            if max(scores) >= NAME_CUTOFF and sum(scores) > best_total:
                best_hand, best_total = hand, sum(scores)
    return best_hand
