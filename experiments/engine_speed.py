"""How many full random Swarm games the Python engine plays per second on one core.
rust/src/bin/speed.rs does the same for the Rust engine.

Run from the repo folder, with nothing else open:
    .venv-pypy/bin/python -m experiments.engine_speed
Add a number to play for that many seconds instead of 10.
"""
import platform
import sys
import time

from engine.cards import load_cards
from engine.draw import setup_deck
from engine.rules import apply_action, legal_actions
from engine.setup import DATA_FOLDER, load_deck
from engine.state import GameState

# PyPy starts slow and speeds up as it runs
WARM_UP_SECONDS = 10


def play_games(cards, deck, seconds):
    totals = {"games": 0, "actions": 0, "turns": 0, "first_player_wins": 0}
    start = time.perf_counter()
    while time.perf_counter() - start < seconds:
        first_player = totals["games"] % 2
        state = GameState(totals["games"], cards, first_player)
        setup_deck(state, 0, deck)
        setup_deck(state, 1, deck)

        while state.winner is None:
            action = state.rng.choice(legal_actions(state))
            apply_action(state, action)
            totals["actions"] += 1

        totals["games"] += 1
        totals["turns"] += state.turn
        if state.winner == first_player:
            totals["first_player_wins"] += 1
    return totals


def main():
    seconds = 10
    if len(sys.argv) > 1:
        seconds = float(sys.argv[1])

    cards = load_cards(DATA_FOLDER / "cards.json")
    deck = load_deck(DATA_FOLDER / "decks" / "swarm.json", cards)

    play_games(cards, deck, WARM_UP_SECONDS)
    start = time.perf_counter()
    totals = play_games(cards, deck, seconds)
    elapsed = time.perf_counter() - start

    games = totals["games"]
    print(f"{platform.python_implementation()}: {games / elapsed:.0f} games per second")
    print(f"  {games} games in {elapsed:.1f} s, {totals['actions'] / elapsed:.0f} actions per second")
    print(f"  Average game: {totals['turns'] / games:.2f} turns, {totals['actions'] / games:.2f} actions. "
          f"First player won {totals['first_player_wins'] / games:.1%}")


if __name__ == "__main__":
    main()
