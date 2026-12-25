"""How many full random Swarm games the Python engine plays per second on one core, and how fast ISMCTS searches.
rust/src/bin/speed.rs does the same for the Rust engine.

Run from the repo folder, with nothing else open:
    .venv-pypy/bin/python -m experiments.engine_speed
Add a number to play for that many seconds instead of 10.
"""
import platform
import sys
import time

from agents.ismcts_agent import ISMCTSAgent
from engine.cards import load_cards
from engine.draw import setup_deck
from engine.rules import apply_action, legal_actions
from engine.setup import DATA_FOLDER, load_deck
from engine.state import GameState

# PyPy starts slow and speeds up as it runs
WARM_UP_SECONDS = 10
# Search speed changes as the game goes on, so search after this many random moves in several games
SEARCH_AFTER = [0, 10, 20, 30]
SEARCH_GAMES = 5
SEARCH_ITERATIONS = 1000


def new_state(cards, deck, seed):
    state = GameState(seed, cards, seed % 2)
    setup_deck(state, 0, deck)
    setup_deck(state, 1, deck)
    return state


def play_random_move(state):
    apply_action(state, state.rng.choice(legal_actions(state)))


def play_games(cards, deck, seconds):
    totals = {"games": 0, "actions": 0, "turns": 0, "first_player_wins": 0}
    start = time.perf_counter()
    while time.perf_counter() - start < seconds:
        first_player = totals["games"] % 2
        state = new_state(cards, deck, totals["games"])
        while state.winner is None:
            play_random_move(state)
            totals["actions"] += 1

        totals["games"] += 1
        totals["turns"] += state.turn
        if state.winner == first_player:
            totals["first_player_wins"] += 1
    return totals


def search_positions(cards, deck):
    positions = []
    for moves in SEARCH_AFTER:
        found = 0
        seed = 0
        while found < SEARCH_GAMES:
            state = new_state(cards, deck, seed)
            for i in range(moves):
                if state.winner is None:
                    play_random_move(state)
            if state.winner is None:
                positions.append(state)
                found += 1
            seed += 1
    return positions


def search_speed(positions):
    """Iterations per second. Every position gets the same number, so quick late-game searches don't count for more."""
    start = time.perf_counter()
    for i in range(len(positions)):
        agent = ISMCTSAgent(i, iterations=SEARCH_ITERATIONS)
        agent.collect_votes(positions[i], positions[i].current_player, start)
    return SEARCH_ITERATIONS * len(positions) / (time.perf_counter() - start)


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

    positions = search_positions(cards, deck)
    search_speed(positions)
    print(f"  ISMCTS: {search_speed(positions):.0f} iterations per second")


if __name__ == "__main__":
    main()
