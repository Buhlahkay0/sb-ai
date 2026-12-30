"""Keep track of the cards the opponent has played, using the game history on the right side of the screen.

    python -m real_game.history

reads the opponent's cards that are showing and prints them. This uses the real mouse, and it has to be our turn.
"""

import cv2

from real_game.board import close_card, is_dimmed, open_card
from real_game.camera import Camera
from real_game.match import history_is_open, open_history
from real_game.mouse import Mouse
from real_game.opened_card import BORDER_COLORS, COLOR_WIGGLE_ROOM
from real_game.screens import fit_to_screen, is_color, recognize

# The history shows the last five cards, with the newest on top
MOST_SHOWN = 5
TOP_CARD = (1864, 237)
CARD_SPACING = 99

# From the middle of a card to its border, and to the edge of the picture inside the border
TO_BORDER = 41
TO_PICTURE_EDGE = 34

# In our screenshots the same card scores 1.0 and different cards at most 0.17
SAME_PICTURE = 0.8


def card_spot(number):
    return TOP_CARD[0], TOP_CARD[1] + number * CARD_SPACING


def read_owner(picture, number):
    """ "my" or "enemy", or None if there's no card there."""
    x, y = card_spot(number)
    for owner, color in BORDER_COLORS.items():
        if all(is_color(picture, spot, color, COLOR_WIGGLE_ROOM) for spot in [(x - TO_BORDER, y), (x, y + TO_BORDER)]):
            return owner
    return None


def read_shown(picture):
    """The owner and the picture of every card in the history, newest first."""
    picture = fit_to_screen(picture)
    shown = []
    for number in range(MOST_SHOWN):
        owner = read_owner(picture, number)
        if owner is None:
            break
        x, y = card_spot(number)
        edge = TO_PICTURE_EDGE
        shown.append((owner, picture[y - edge : y + edge, x - edge : x + edge]))
    return shown


def is_same(card, other):
    if card[0] != other[0]:
        return False
    return cv2.matchTemplate(card[1], other[1], cv2.TM_CCOEFF_NORMED)[0, 0] >= SAME_PICTURE


def count_new(before, now):
    """How many cards were added on top since the last look."""
    for new in range(len(now)):
        if len(now) != min(len(before) + new, MOST_SHOWN):
            continue
        if all(is_same(old, card) for old, card in zip(before, now[new:])):
            return new
    return len(now)


class HistoryTracker:
    """Remembers one match, so make a new one when a match starts."""

    def __init__(self):
        self.shown = []
        self.enemy_cards = []  # ids in the order they were played, or None for a card we couldn't read
        self.enemy_levels = {}  # the level of each card we have seen them play
        self.may_have_missed = False

    def update(self, camera, mouse):
        """Read the opponent's new cards and return them, oldest first.

        Call this at the start of our turn, and again right before we end it so our own cards don't look new later.
        """
        picture = camera.look()
        if not history_is_open(picture):
            if not open_history(camera, mouse):
                raise RuntimeError("The game history won't open")
            picture = camera.look()

        now = read_shown(picture)
        new = count_new(self.shown, now)
        if self.shown and new == MOST_SHOWN:
            # None of the old cards are left, so more could have come and gone
            self.may_have_missed = True
        self.shown = now

        cards = []
        for number in reversed(range(new)):
            if now[number][0] == "enemy":
                opened = open_card(camera, mouse, card_spot(number))
                cards.append(opened.card if opened else None)
                if opened:
                    if opened.card and opened.level:
                        self.enemy_levels[opened.card] = opened.level
                    close_card(camera, mouse)
        self.enemy_cards += cards
        return cards

    def cards_with_levels(self, guess_level):
        """The opponent's cards the way the AI writes them, like "doppelbocks:3", without the ones we couldn't read.

        guess_level is for cards whose level we haven't been able to read yet.
        """
        return [f"{card}:{self.enemy_levels.get(card, guess_level)}" for card in self.enemy_cards if card]


def main():
    camera = Camera()
    mouse = Mouse(camera.monitor)
    picture = camera.look()
    if recognize(picture) != "my_turn":
        raise SystemExit("It has to be your turn in a match.")
    if is_dimmed(picture):
        close_card(camera, mouse)
    tracker = HistoryTracker()
    cards = tracker.update(camera, mouse)
    names = [f"{card} (level {tracker.enemy_levels.get(card, 'unknown')})" if card else "unknown" for card in cards]
    print("The opponent played, oldest first:", ", ".join(names) or "nothing yet")


if __name__ == "__main__":
    main()
