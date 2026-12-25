"""How many actions ahead the Rust ISMCTS tree looks in each turn, with different exploration constants (C).

Every setting searches the same Swarm positions, a few from early, middle and late in a game. Each search is one core.
Ending the turn counts as an action.

Average    where a typical iteration left the tree and random moves took over
Main line  following the most tried move, until a move was tried fewer than 100 times
Deepest    the furthest any iteration got

Run from the repo folder, with nothing else open (about 4 minutes):
    caffeinate -i .venv-pypy/bin/python -m experiments.rust_tree_depth
Add iteration counts to use those instead of 43200 and 1080000.
"""
import sys
from concurrent.futures import ProcessPoolExecutor

from agents.rust_agent import RustAgent, ask_rust, visible_position
from engine.rules import apply_action
from engine.setup import new_game

ITERATIONS = [43200, 1080000]
C_VALUES = [0.35, 0.7, 1.4, 2.8]
TURNS = [1, 6, 11]
POSITIONS_PER_TURN = 4
JOBS = 6


def measure(state, exploration, iterations):
    """The depth of one search, or None if the move was too obvious to need one."""
    position = visible_position(state, state.current_player)
    position.update(seed=0, seconds=None, iterations=iterations, exploration=exploration, measure_depth=True)
    return ask_rust(position).get("depth")


def positions_at_turn(turn):
    """The start of this turn in different games, skipping any with nothing to search."""
    positions = []
    seed = 0
    while len(positions) < POSITIONS_PER_TURN:
        state = new_game(seed, "swarm")
        player = RustAgent(seed, iterations=2000)
        while state.winner is None and state.turn < turn:
            apply_action(state, player.choose_action(state))
        if state.winner is None and measure(state, 1.4, 1) is not None:
            positions.append(state)
        seed += 1
    return positions


def print_table(title, results, name, turns, budgets):
    """One row for each setting, averaged over its positions."""
    print()
    print(title)
    print("iterations     C    total   this turn   opponent   next turn   later")
    for iterations in budgets:
        for c in C_VALUES:
            depths = []
            for turn in turns:
                depths += results[iterations, c, turn]
            by_turn = []
            for i in range(4):
                by_turn.append(sum(depth[name][i] for depth in depths) / len(depths))
            if name == "ended_in":
                by_turn = [100 * share for share in by_turn]
            print(f"{iterations:10,}  {c:4}   {sum(by_turn):6.1f}   {by_turn[0]:9.1f}   {by_turn[1]:8.1f}"
                  f"   {by_turn[2]:9.1f}   {by_turn[3]:5.1f}")


def main():
    budgets = ITERATIONS
    if len(sys.argv) > 1:
        budgets = [int(number) for number in sys.argv[1:]]

    with ProcessPoolExecutor(max_workers=JOBS) as pool:
        jobs = {}
        for turn in TURNS:
            positions = positions_at_turn(turn)
            for iterations in budgets:
                for c in C_VALUES:
                    jobs[iterations, c, turn] = [pool.submit(measure, state, c, iterations) for state in positions]
        results = {}
        for setting in jobs:
            results[setting] = [job.result() for job in jobs[setting]]

    print_table("Average, in actions", results, "average", TURNS, budgets)
    print_table("Main line, in actions", results, "main_line", TURNS, budgets)
    print_table("Deepest, in actions", results, "deepest", TURNS, budgets)
    print_table("Where iterations left the tree, in percent", results, "ended_in", TURNS, budgets)
    for turn in TURNS:
        print_table(f"Average at game turn {turn}, in actions", results, "average", [turn], budgets)


if __name__ == "__main__":
    main()
