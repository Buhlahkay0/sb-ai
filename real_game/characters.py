"""Cut text on the screen into single letters or digits and compare each one to our pictures of them."""

from dataclasses import dataclass

import cv2
import numpy as np

# Every character is resized to this height and put in the middle of an empty picture
CHARACTER_HEIGHT = 32
PICTURE_HEIGHT, PICTURE_WIDTH = 40, 52
WIGGLE_ROOM = 2


@dataclass
class TextSpot:
    left: int
    top: int
    width: int
    height: int
    shortest: int  # how tall a character can be, in pixels
    tallest: int
    dark_text: bool = False
    cutoff: float = 0.5  # how bright a pixel has to be to count as text, from 0 to 1


def load_characters(folder):
    return {path.stem: cv2.imread(str(path), cv2.IMREAD_GRAYSCALE) for path in sorted(folder.glob("*.png"))}


def bring_out_text(picture, spot):
    """The spot as a gray picture where the background is black and the text is white."""
    area = picture[spot.top : spot.top + spot.height, spot.left : spot.left + spot.width]
    # The text is white or black, so it stands out most in the weakest or strongest of the three colors
    gray = 255 - area.max(axis=2) if spot.dark_text else area.min(axis=2)
    gray = gray.astype(float)
    background = np.median(gray)
    text = max(gray.max(), background + 1)
    return (255 * np.clip((gray - background) / (text - background), 0, 1)).astype(np.uint8)


def resize_character(character):
    height, width = character.shape
    new_width = min(PICTURE_WIDTH - 2 * WIGGLE_ROOM, max(1, round(width * CHARACTER_HEIGHT / height)))
    shrinking = height > CHARACTER_HEIGHT
    character = cv2.resize(
        character, (new_width, CHARACTER_HEIGHT), interpolation=cv2.INTER_AREA if shrinking else cv2.INTER_LINEAR
    )
    result = np.zeros((PICTURE_HEIGHT, PICTURE_WIDTH), np.uint8)
    top, left = (PICTURE_HEIGHT - CHARACTER_HEIGHT) // 2, (PICTURE_WIDTH - new_width) // 2
    result[top : top + CHARACTER_HEIGHT, left : left + new_width] = character
    return result


def cut_characters(picture, spot):
    """How far down each character starts and a picture of it, from left to right."""
    gray = bring_out_text(picture, spot)
    # This finds every separate white shape and the box around it
    _, _, boxes, _ = cv2.connectedComponentsWithStats((gray > spot.cutoff * 255).astype(np.uint8))
    found = []
    for x, y, width, height, _ in sorted(boxes[1:].tolist()):
        touches_side = x == 0 or x + width == spot.width
        if spot.shortest <= height <= spot.tallest and not touches_side:
            found.append((y, resize_character(gray[y : y + height, x : x + width])))
    return found


def character_score(character, known):
    known = known[WIGGLE_ROOM:-WIGGLE_ROOM, WIGGLE_ROOM:-WIGGLE_ROOM]
    return float(cv2.matchTemplate(character, known, cv2.TM_CCOEFF_NORMED).max())


def read_character(character, known_characters, cutoff):
    scores = {name: character_score(character, known) for name, known in known_characters.items()}
    best = max(scores, key=scores.get)
    return best if scores[best] >= cutoff else None
