"""Things about a whole match: when it starts, the two factions, and the game history button."""

import time
from pathlib import Path

import cv2

from real_game.screens import best_match, has_landmark, make_gray

FACTION_FOLDER = Path(__file__).parent / "factions"

# The top left corner of the faction symbol under each player's name
FACTION_SPOTS = {"my": (397, 878), "enemy": (397, 61)}
FACTION_WIGGLE_ROOM = 8

HISTORY_BUTTON = (1884, 728)
HISTORY_TRIES = 3
HISTORY_SLIDE_SECONDS = 1

MATCH_SCREENS = ["my_turn", "enemy_turn"]


def load_factions():
    # Winter and Ironclad are both diamonds and score 0.84 on each other, so this only works with a picture of each
    factions = {}
    for path in sorted(FACTION_FOLDER.glob("*.png")):
        factions[path.stem] = cv2.imread(str(path), cv2.IMREAD_GRAYSCALE)
    return factions


FACTIONS = load_factions()


def read_faction(picture, player):
    """The faction of "my" or "enemy", or None if we don't know the symbol."""
    return best_match(make_gray(picture), FACTIONS, FACTION_SPOTS[player], FACTION_WIGGLE_ROOM)


def history_is_open(picture):
    """True or False, or None if the history button isn't on the screen."""
    gray = make_gray(picture)
    if has_landmark(gray, "history_open"):
        return True
    if has_landmark(gray, "history_closed"):
        return False
    return None


def open_history(camera, mouse):
    """Open the game history if it's closed. Returns whether it's open now."""
    for _ in range(HISTORY_TRIES):
        # The same button closes it again, so only click when we can see that it's closed
        if history_is_open(camera.look()) is False:
            mouse.click(HISTORY_BUTTON)
        time.sleep(HISTORY_SLIDE_SECONDS)
        if history_is_open(camera.look()):
            return True
    return False


class MatchTracker:
    """Notices when a new match starts."""

    def __init__(self):
        self.in_match = False

    def just_started(self, screen):
        """Call this with every screen we see. It's True once per match, on the first turn of either player."""
        if screen is None:
            # Animations between turns look like this, so it doesn't mean the match is over
            return False
        was_in_match = self.in_match
        self.in_match = screen in MATCH_SCREENS
        return self.in_match and not was_in_match
