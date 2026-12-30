"""Read every unit and structure on the board by clicking the ones we see and reading the cards that open.

    python -m real_game.board

reads the board once and prints it. This uses the real mouse, and it has to be our turn.
"""

import time

import cv2

from real_game.camera import Camera
from real_game.mouse import HOME, Mouse
from real_game.opened_card import OpenedCard, read_opened_card
from real_game.ready import BUTTON_SPOTS
from real_game.screens import fit_to_screen, recognize

ROWS, COLS = 5, 4

# The middle of the top left tile, and the distance between tiles. It's the same on every board.
FIRST_TILE = (814, 290)
TILE_WIDTH, TILE_HEIGHT = 97, 85.25

# Units have a lot of sharp edges and empty tiles are almost flat. We only look at the middle of the tile, because some
# boards have decorations in the corners.
MIDDLE_WIDTH, MIDDLE_HEIGHT = 64, 56
EDGE_STRENGTH = 120, 240

# In our screenshots, at most 1.8% of an empty tile is edges, and at least 4.6% of a tile with a unit
EMPTY_PERCENT = 2.5

CARD_SECONDS = 0.5

# How much blue is in End Turn. It's 135 while a card is open and about 200 otherwise, even while it pulses green.
DIMMED_BLUE = 170

CLOSE_TRIES = 3


def tile_spot(row, col):
    """The middle of a tile on the screen. Row 0 is the enemy's side, like in the engine."""
    return round(FIRST_TILE[0] + col * TILE_WIDTH), round(FIRST_TILE[1] + row * TILE_HEIGHT)


def looks_empty(picture, row, col):
    picture = fit_to_screen(picture)
    x, y = tile_spot(row, col)
    left, top = x - MIDDLE_WIDTH // 2, y - MIDDLE_HEIGHT // 2
    edges = cv2.Canny(picture[top : top + MIDDLE_HEIGHT, left : left + MIDDLE_WIDTH], *EDGE_STRENGTH)
    return (edges > 0).mean() * 100 < EMPTY_PERCENT


def is_dimmed(picture):
    """An opened card makes End Turn darker, even if it's a card we can't read."""
    picture = fit_to_screen(picture)
    return all(picture[y, x][0] < DIMMED_BLUE for x, y in BUTTON_SPOTS)


def open_card(camera, mouse, spot):
    """Click a spot and read the card that opens, or None if nothing does."""
    mouse.click(spot)
    time.sleep(CARD_SECONDS)
    picture = camera.look()
    card = read_opened_card(picture)
    if card is None and is_dimmed(picture):
        return OpenedCard(owner=None, card=None, level=None, strength=None, effects=[])
    return card


def close_card(camera, mouse):
    for _ in range(CLOSE_TRIES):
        # Clicking anywhere beside the card closes it
        mouse.click(HOME)
        time.sleep(CARD_SECONDS)
        if not is_dimmed(camera.look()):
            return
    raise RuntimeError("The opened card won't close")


def read_board(camera, mouse):
    """The card on every tile that has one, as {(row, col): OpenedCard}. No card can be open when this starts."""
    picture = camera.look()
    board = {}
    for row in range(ROWS):
        for col in range(COLS):
            if looks_empty(picture, row, col):
                continue
            card = open_card(camera, mouse, tile_spot(row, col))
            if card is not None:
                board[row, col] = card
                close_card(camera, mouse)
    return board


def main():
    camera = Camera()
    mouse = Mouse(camera.monitor)
    picture = camera.look()
    if recognize(picture) != "my_turn":
        raise SystemExit("It has to be your turn in a match.")
    if is_dimmed(picture):
        close_card(camera, mouse)

    start = time.monotonic()
    board = read_board(camera, mouse)
    for (row, col), card in board.items():
        effects = ", ".join(card.effects) or "no effects"
        name = f"{card.owner} {card.card}, level {card.level}"
        print(f"row {row}, column {col}: {name}, strength {card.strength}, {effects}")
    print(f"{len(board)} cards in {time.monotonic() - start:.1f} seconds")


if __name__ == "__main__":
    main()
