"""How many ISMCTS iterations one action gets on 6 cores, compared with 1 core.

A 90-second turn has about 2.5 searched actions, so each action gets 36 seconds.

Run from the repo folder, with nothing else open:
    caffeinate -i .venv-pypy/bin/python -m experiments.six_core_speed
Add a number to search for that many seconds instead of 36.
"""
import sys
import time

from agents.ismcts_agent import ISMCTSAgent
from engine.rules import apply_action, legal_actions
from engine.setup import new_game

CORES = 6
WARM_UP_SECONDS = 30
# Game speed changes as the board fills up, so measure an early, a middle and a late position
TURNS = [1, 6, 11]
TOURNAMENT_BUDGET = 43200


def position_at_turn(turn):
    """Play a quick game up to this turn. Tries other seeds if the game ends first."""
    seed = 0
    while True:
        state = new_game(seed, "swarm")
        player = ISMCTSAgent(seed, iterations=200)
        while state.winner is None and state.turn < turn:
            apply_action(state, player.choose_action(state))
        if state.winner is None and len(legal_actions(state)) > 1:
            return state
        seed += 1


def count_iterations(state, seconds, cores):
    """Every iteration adds one vote, so the total votes are the iterations done."""
    agent = ISMCTSAgent(0, seconds=seconds, workers=cores)
    start = time.perf_counter()
    if cores == 1:
        votes = agent.collect_votes(state, state.current_player, start)
    else:
        votes = agent.collect_votes_in_parallel(state, state.current_player, start)
    return sum(votes.values()), time.perf_counter() - start


def measure(positions, seconds, cores):
    """Average iterations over the positions, after one throwaway search of each."""
    print(f"{cores} core(s)")
    # PyPy starts slow and speeds up as it runs. The same processes are reused, so they stay warm for the real runs.
    for i in range(len(positions)):
        iterations, elapsed = count_iterations(positions[i], min(WARM_UP_SECONDS, seconds), cores)
        print(f"  throwaway, turn {TURNS[i]}: {iterations / elapsed:,.0f} per second", flush=True)

    total = 0
    for i in range(len(positions)):
        iterations, elapsed = count_iterations(positions[i], seconds, cores)
        total += iterations
        print(f"  counted, turn {TURNS[i]}: {iterations / elapsed:,.0f} per second, "
              f"{iterations:,} in {elapsed:.1f} s", flush=True)
    return total / len(positions)


def main():
    seconds = 36
    if len(sys.argv) > 1:
        seconds = float(sys.argv[1])

    positions = []
    for turn in TURNS:
        positions.append(position_at_turn(turn))

    six_cores = measure(positions, seconds, CORES)
    one_core = measure(positions, seconds, 1)

    print()
    print(f"Average in {seconds:g} s on {CORES} cores: {six_cores:,.0f} iterations")
    print(f"Average in {seconds:g} s on 1 core: {one_core:,.0f} iterations")
    print(f"{CORES} cores did {six_cores / one_core:.1f} times as many")
    print(f"The 6-core search is {six_cores / TOURNAMENT_BUDGET:.1f} times the {TOURNAMENT_BUDGET:,} tournament budget")


if __name__ == "__main__":
    main()
