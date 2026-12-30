"""Work out which screen of the real game we are looking at.

Each screen has something on it that no other screen has, like the End Turn button.
We call that a landmark, and only look for it near the spot where it belongs.
"""

from pathlib import Path

import cv2
import numpy as np

WIDTH, HEIGHT = 1920, 1080
LANDMARK_FOLDER = Path(__file__).parent / "landmarks"

# How far a landmark can be from its usual spot, in pixels
WIGGLE_ROOM = 25

# 1.0 is a perfect match. Right screens score about 1.0 and wrong ones stay under 0.4.
MATCH_CUTOFF = 0.8

# The top left corner of each landmark on a 1920x1080 screen
LANDMARK_SPOTS = {
    "campaign": (886, 702),
    "season_resets": (838, 66),
    "battle": (906, 1008),
    "searching_for": (900, 80),
    "end_turn": (1406, 856),
    "enemy_turn": (1392, 856),
    "victory": (896, 520),
    "defeat": (872, 530),
    "skip": (928, 1004),
    "friends_title": (900, 22),
    "card_level_cap": (724, 386),
    "history_closed": (1860, 703),
    "history_open": (1872, 708),
}

# A screen needs all of its landmarks. Victory and defeat also have a Skip button, so they come before after_match.
SCREENS = {
    "main_menu": ["campaign"],
    "ranked": ["season_resets", "battle"],
    "friends": ["friends_title"],
    "cpu_settings": ["card_level_cap", "battle"],
    "searching": ["searching_for"],
    "my_turn": ["end_turn"],
    "enemy_turn": ["enemy_turn"],
    "victory": ["victory"],
    "defeat": ["defeat"],
    "after_match": ["skip"],
}


def load_landmarks():
    landmarks = {}
    for name in LANDMARK_SPOTS:
        picture = cv2.imread(str(LANDMARK_FOLDER / f"{name}.png"), cv2.IMREAD_GRAYSCALE)
        if picture is None:
            raise FileNotFoundError(f"missing landmark picture: {name}.png")
        landmarks[name] = picture
    return landmarks


LANDMARKS = load_landmarks()


def fit_to_screen(picture):
    """Resize a screenshot to 1920x1080, which all of our positions are measured on."""
    if picture.shape[:2] == (HEIGHT, WIDTH):
        return picture
    return cv2.resize(picture, (WIDTH, HEIGHT), interpolation=cv2.INTER_AREA)


def match_score(picture, piece, spot, wiggle_room):
    """How well a small picture matches the screen near a spot, where 1.0 is perfect."""
    height, width = piece.shape[:2]
    x, y = spot
    left, top = max(0, x - wiggle_room), max(0, y - wiggle_room)
    area = picture[top : y + height + wiggle_room, left : x + width + wiggle_room]
    return float(cv2.matchTemplate(area, piece, cv2.TM_CCOEFF_NORMED).max())


def best_match(picture, pieces, spot, wiggle_room):
    """The name of the small picture that matches a spot best, or None if none of them match."""
    best_name, best_score = None, MATCH_CUTOFF
    for name, piece in pieces.items():
        score = match_score(picture, piece, spot, wiggle_room)
        if score >= best_score:
            best_name, best_score = name, score
    return best_name


def is_color(picture, spot, color, wiggle_room):
    """Whether one pixel is close to a color. Colors are blue, green, red, because that's the order OpenCV uses."""
    x, y = spot
    difference = np.abs(picture[y, x].astype(int) - color)
    return bool(difference.max() <= wiggle_room)


def has_landmark(gray, name):
    return match_score(gray, LANDMARKS[name], LANDMARK_SPOTS[name], WIGGLE_ROOM) >= MATCH_CUTOFF


def make_gray(picture):
    return cv2.cvtColor(fit_to_screen(picture), cv2.COLOR_BGR2GRAY)


def recognize(picture):
    """The name of the screen in a color screenshot, or None if it isn't one we know."""
    gray = make_gray(picture)
    for screen, names in SCREENS.items():
        if all(has_landmark(gray, name) for name in names):
            return screen
    return None
