"""Play the real game. So far it only gets a match ready: it reads the factions and opens the history.

    python -m real_game.play
"""

import argparse
import time

from real_game.camera import Camera
from real_game.match import MatchTracker, open_history, read_faction
from real_game.mouse import Mouse
from real_game.screens import recognize

SECONDS_BETWEEN_LOOKS = 0.5


def start_match(camera, mouse):
    picture = camera.look()
    mine = read_faction(picture, "my") or "unknown"
    enemy = read_faction(picture, "enemy") or "unknown"
    print(f"New match: {mine} against {enemy}", flush=True)
    print("History is open" if open_history(camera, mouse) else "Couldn't open the history", flush=True)


def main():
    parser = argparse.ArgumentParser(description="Play the real game.")
    parser.add_argument("--monitor", type=int, help="which monitor the game is on, starting at 1")
    args = parser.parse_args()

    camera = Camera(args.monitor)
    mouse = Mouse(camera.monitor)
    tracker = MatchTracker()
    print("Waiting for a match. Press Ctrl+C to stop.", flush=True)
    while True:
        if tracker.just_started(recognize(camera.look())):
            start_match(camera, mouse)
        time.sleep(SECONDS_BETWEEN_LOOKS)


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print()
