"""Make moves in the real game: play a card, cycle a card or end the turn.

    python -m real_game.moves play doppelbocks 4 1
    python -m real_game.moves cycle doppelbocks
    python -m real_game.moves end

The first one plays Doppelbocks on row 4, column 1. Row 0 is the enemy's side. This uses the real mouse, and it has to
be our turn.
"""

import argparse
import time

from real_game.board import COLS, ROWS, tile_spot
from real_game.camera import Camera
from real_game.hand import read_hand
from real_game.mouse import Mouse
from real_game.number_reader import read_number
from real_game.ready import wait_until_ready
from real_game.screens import recognize

# After we cycle, the deck is bigger and further left. This spot is on the deck either way.
DECK = (655, 950)
END_TURN = (1480, 872)

END_TURN_SECONDS = 5
SECONDS_BETWEEN_LOOKS = 0.2


def find_card(picture, card):
    """Where a card is in our hand right now. The cards move whenever the number of cards changes."""
    for hand_card in read_hand(picture):
        if hand_card.card == card:
            return hand_card.spot
    raise ValueError(f"{card} isn't in our hand")


def hand_and_mana(picture):
    return [hand_card.card for hand_card in read_hand(picture)], read_number(picture, "my_mana")


def drag_card(camera, mouse, card, spot):
    """Drag a card from our hand and wait for the animations. Returns whether anything changed."""
    before = camera.look()
    mouse.drag(find_card(before, card), spot)
    wait_until_ready(camera)
    return hand_and_mana(camera.look()) != hand_and_mana(before)


def play_card(camera, mouse, card, row, col):
    return drag_card(camera, mouse, card, tile_spot(row, col))


def cycle_card(camera, mouse, card):
    return drag_card(camera, mouse, card, DECK)


def end_turn(camera, mouse):
    """Click End Turn. Returns whether our turn ended."""
    mouse.click(END_TURN)
    give_up = time.monotonic() + END_TURN_SECONDS
    while time.monotonic() < give_up:
        if recognize(camera.look()) != "my_turn":
            return True
        time.sleep(SECONDS_BETWEEN_LOOKS)
    return False


def parse_args(arguments=None):
    parser = argparse.ArgumentParser(description="Make one move in the real game.")
    moves = parser.add_subparsers(dest="move", required=True)
    play = moves.add_parser("play", help="play a card on a tile")
    play.add_argument("card")
    play.add_argument("row", type=int, choices=range(ROWS))
    play.add_argument("col", type=int, choices=range(COLS))
    cycle = moves.add_parser("cycle", help="cycle a card")
    cycle.add_argument("card")
    moves.add_parser("end", help="end the turn")
    return parser.parse_args(arguments)


def main():
    args = parse_args()
    camera = Camera()
    mouse = Mouse(camera.monitor)
    # A card gets bigger and covers the ones next to it while the mouse is over it
    mouse.go_home()
    if recognize(camera.look()) != "my_turn" or not wait_until_ready(camera):
        raise SystemExit("It has to be your turn in a match, with nothing open.")

    try:
        if args.move == "play":
            worked = play_card(camera, mouse, args.card, args.row, args.col)
        elif args.move == "cycle":
            worked = cycle_card(camera, mouse, args.card)
        else:
            worked = end_turn(camera, mouse)
    except ValueError as error:
        raise SystemExit(str(error))
    print("Done" if worked else "Nothing changed")


if __name__ == "__main__":
    main()
