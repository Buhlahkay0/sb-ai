"""Watch the real game and print what it shows. This only looks, it never clicks.

    python -m real_game.watch
"""

import argparse
import time

from real_game.camera import Camera
from real_game.hand import read_hand
from real_game.match import MATCH_SCREENS, MatchTracker, history_is_open, read_faction
from real_game.number_reader import read_number
from real_game.opened_card import read_opened_card
from real_game.ready import is_ready
from real_game.screens import recognize


def describe(picture):
    screen = recognize(picture)
    text = screen or "unknown"
    if is_ready(picture):
        hand = [card.card or "unknown" for card in read_hand(picture)]
        text += f", ready, hand: {' '.join(hand) or 'empty'}"
    if screen in MATCH_SCREENS:
        for name in ("my_mana", "enemy_mana", "my_base", "enemy_base"):
            text += f", {name} {read_number(picture, name)}"
    card = read_opened_card(picture)
    if card is not None:
        text += f", {card.owner} {card.card or 'unknown'} open, level {card.level}, strength {card.strength}"
        text += f", effects: {', '.join(card.effects) or 'none'}"
    return text


def describe_match(picture):
    mine = read_faction(picture, "my") or "unknown"
    enemy = read_faction(picture, "enemy") or "unknown"
    history = {True: "open", False: "closed", None: "not found"}[history_is_open(picture)]
    return f"NEW MATCH: {mine} against {enemy}, history {history}"


def main():
    parser = argparse.ArgumentParser(description="Print what the real game shows.")
    parser.add_argument("--monitor", type=int, help="which monitor the game is on, starting at 1")
    parser.add_argument("--every", type=float, default=0.5, help="seconds between looks")
    args = parser.parse_args()

    camera = Camera(args.monitor)
    print(f"Watching monitor {camera.number}. Press Ctrl+C to stop.", flush=True)
    tracker = MatchTracker()
    printed = previous = None
    while True:
        picture = camera.look()
        text = describe(picture)
        # The effects slide in just after a card opens, so wait until two looks in a row agree
        if text == previous and text != printed:
            now = time.strftime("%H:%M:%S")
            if tracker.just_started(recognize(picture)):
                print(now, describe_match(picture), flush=True)
            print(now, text, flush=True)
            printed = text
        previous = text
        time.sleep(args.every)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print()
