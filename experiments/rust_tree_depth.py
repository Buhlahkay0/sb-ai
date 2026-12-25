"""How many actions ahead the Rust ISMCTS tree looks in each turn, with different exploration constants (C).

Every setting searches the same Swarm positions, a few from early, middle and late in a game. Each search is one core.
Ending the turn counts as an action.

Average    where a typical iteration left the tree and random moves took over
Main line  following the most tried move, until a move was tried fewer than 100 times
Deepest    the furthest any iteration got

Run from the repo folder, with nothing else open (about 4 minutes):
    caffeinate -i .venv-pypy/bin/python -m experiments.rust_tree_depth
Add iteration counts to use those instead of 43200 and 1080000. Other options:
    --shared       all 6 cores grow one tree together. The iterations are for the whole tree.
    --smart        smart playouts instead of random
    --c 0.35 1.4   only these values of C
    --positions 2  how many positions to use from each part of the game

There is no option for root voting, because each voting tree is as deep as a normal tree with the same iterations.
"""
import argparse
from concurrent.futures import ProcessPoolExecutor

from agents.rust_agent import RustAgent, SharedTreeRustAgent
from engine.rules import apply_action
from engine.setup import new_game

ITERATIONS = [43200, 1080000]
C_VALUES = [0.35, 0.7, 1.4, 2.8]
TURNS = [1, 6, 11]
POSITIONS_PER_TURN = 4
CORES = 6


def measure(state, exploration, iterations, playout="random", shared=False):
    """The depth of one search, or None if the move was too obvious to need one."""
    if shared:
        agent = SharedTreeRustAgent(iterations=iterations, exploration=exploration, playout_policy=playout, workers=CORES)
    else:
        agent = RustAgent(iterations=iterations, exploration=exploration, playout_policy=playout)
    return agent.search(state, 0, measure_depth=True).get("depth")


def positions_at_turn(turn, count):
    """The start of this turn in different games, skipping any with nothing to search."""
    positions = []
    seed = 0
    while len(positions) < count:
        state = new_game(seed, "swarm")
        player = RustAgent(seed, iterations=2000)
        while state.winner is None and state.turn < turn:
            apply_action(state, player.choose_action(state))
        if state.winner is None and measure(state, 1.4, 1) is not None:
            positions.append(state)
        seed += 1
    return positions


def print_table(title, results, name, turns, args):
    """One row for each setting, averaged over its positions."""
    print()
    print(title)
    print("iterations     C    total   this turn   opponent   next turn   later")
    for iterations in args.iterations:
        for c in args.c:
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
    parser = argparse.ArgumentParser(prog="python -m experiments.rust_tree_depth")
    parser.add_argument("iterations", type=int, nargs="*", default=ITERATIONS)
    parser.add_argument("--shared", action="store_true")
    parser.add_argument("--smart", action="store_true")
    parser.add_argument("--c", type=float, nargs="+", default=C_VALUES)
    parser.add_argument("--positions", type=int, default=POSITIONS_PER_TURN)
    args = parser.parse_args()
    playout = "smart" if args.smart else "random"
    # A shared tree already uses every core, so search those one at a time
    jobs_at_once = 1 if args.shared else CORES

    with ProcessPoolExecutor(max_workers=jobs_at_once) as pool:
        jobs = {}
        for turn in TURNS:
            positions = positions_at_turn(turn, args.positions)
            for iterations in args.iterations:
                for c in args.c:
                    jobs[iterations, c, turn] = [pool.submit(measure, state, c, iterations, playout, args.shared)
                                                 for state in positions]
        results = {}
        for setting in jobs:
            results[setting] = [job.result() for job in jobs[setting]]

    print_table("Average, in actions", results, "average", TURNS, args)
    print_table("Main line, in actions", results, "main_line", TURNS, args)
    print_table("Deepest, in actions", results, "deepest", TURNS, args)
    print_table("Where iterations left the tree, in percent", results, "ended_in", TURNS, args)
    for turn in TURNS:
        print_table(f"Average at game turn {turn}, in actions", results, "average", [turn], args)


if __name__ == "__main__":
    main()
