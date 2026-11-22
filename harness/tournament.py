import math
import sys
import time

from agents.registry import AGENTS, make_agent
from engine.rules import apply_action
from engine.setup import deck_names, new_game

DECK = "starter"
MAX_TURNS = 50


def play_game(seat_agents, seed, seat_decks=None):
    """seat_agents[0] plays seat 0 and seat_agents[1] plays seat 1. seat_decks works the same way.

    A game that passes MAX_TURNS stops with no winner, so a stuck game can't hang the tournament.
    """
    if seat_decks is None:
        seat_decks = [DECK, DECK]
    state = new_game(seed, seat_decks)
    first_player = state.current_player
    while state.winner is None and state.turn <= MAX_TURNS:
        agent = seat_agents[state.current_player]
        apply_action(state, agent.choose_action(state))
    return {"winner": state.winner, "turns": state.turn, "first_player": first_player}


def run_match(make_a, make_b, games, first_seed=0, deck_a=DECK, deck_b=DECK):
    """Play agent A against agent B, swapping seats every game. Each agent keeps its own deck when seats swap.
    The same seeds always give the same results.
    """
    results = {
        "games": games,
        "a_wins": 0,
        "b_wins": 0,
        "unfinished": 0,
        "first_player_wins": 0,
        "total_turns": 0,
        "total_seconds": 0,
    }

    for i in range(games):
        seed = first_seed + i
        agent_a = make_a(seed)
        agent_b = make_b(seed + 1)
        if i % 2 == 0:
            a_seat = 0
            seat_agents = [agent_a, agent_b]
            seat_decks = [deck_a, deck_b]
        else:
            a_seat = 1
            seat_agents = [agent_b, agent_a]
            seat_decks = [deck_b, deck_a]

        start = time.perf_counter()
        game = play_game(seat_agents, seed, seat_decks)
        results["total_seconds"] += time.perf_counter() - start
        results["total_turns"] += game["turns"]

        if game["winner"] is None:
            results["unfinished"] += 1
        elif game["winner"] == a_seat:
            results["a_wins"] += 1
        else:
            results["b_wins"] += 1
        if game["winner"] == game["first_player"]:
            results["first_player_wins"] += 1

    return results


def margin_of_error(wins, games):
    """How far the win rate could be off from luck alone (a 95% confidence interval, as a fraction)."""
    rate = wins / games
    return 1.96 * math.sqrt(rate * (1 - rate) / games)


def print_results(name_a, name_b, results):
    games = results["games"]
    a_rate = results["a_wins"] / games
    margin = margin_of_error(results["a_wins"], games)
    print(f"{name_a} vs {name_b}, {games} games")
    print(f"{name_a}: {results['a_wins']} wins ({100 * a_rate:.1f}% ± {100 * margin:.1f}%)")
    print(f"{name_b}: {results['b_wins']} wins")
    if results["unfinished"] > 0:
        print(f"unfinished (over {MAX_TURNS} turns): {results['unfinished']}")
    print(f"first player won {100 * results['first_player_wins'] / games:.0f}% of games")
    print(f"average game: {results['total_turns'] / games:.0f} turns, {results['total_seconds'] / games:.2f} seconds")


def main():
    if len(sys.argv) < 3:
        print("Usage: python -m harness.tournament AGENT_A AGENT_B [GAMES] [SECONDS_PER_MOVE] [DECK_A] [DECK_B] [CORES]")
        print(f"Agents: {', '.join(AGENTS)}")
        return

    name_a = sys.argv[1]
    name_b = sys.argv[2]
    games = 100
    if len(sys.argv) > 3:
        games = int(sys.argv[3])
    seconds = None
    if len(sys.argv) > 4:
        seconds = float(sys.argv[4])
    deck_a = DECK
    if len(sys.argv) > 5:
        deck_a = sys.argv[5]
    deck_b = deck_a
    if len(sys.argv) > 6:
        deck_b = sys.argv[6]

    # CORES is how many processes each MCTS move may use. Leaving it out (or 1) keeps everything in one process.
    workers = 1
    if len(sys.argv) > 7:
        workers = int(sys.argv[7])

    for deck in [deck_a, deck_b]:
        if deck not in deck_names():
            print(f"Unknown deck: {deck}. Choose from: {', '.join(deck_names())}")
            return

    for name in [name_a, name_b]:
        if name not in AGENTS:
            print(f"Unknown agent: {name}. Choose from: {', '.join(AGENTS)}")
            return

    def make_a(seed):
        return make_agent(name_a, seed, seconds, None, workers)

    def make_b(seed):
        return make_agent(name_b, seed, seconds, None, workers)

    results = run_match(make_a, make_b, games, 0, deck_a, deck_b)
    print_results(name_a, name_b, results)


if __name__ == "__main__":
    main()
