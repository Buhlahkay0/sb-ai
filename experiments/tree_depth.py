"""How far ahead the ISMCTS tree reaches with different exploration constants (C).

Each search is one tree of 43,200 iterations on one core, the tournament budget for one action.
Every node is sorted by the turn its move is made in: the agent's current turn, the opponent's reply,
the agent's next turn, or later.

Run from the repo folder:
    .venv-pypy/bin/python -m experiments.tree_depth
Add a number to use that many iterations instead of 43,200.
"""
import sys
import time

from agents.ismcts_agent import ISMCTSAgent, ISNode
from experiments.six_core_speed import TURNS, position_at_turn

ITERATIONS = 43200
C_VALUES = [0.35, 0.7, 1.4, 2.8]


def build_tree(state, exploration, iterations):
    agent = ISMCTSAgent(0, iterations=iterations, exploration=exploration)
    root = ISNode(None, None, None)
    for i in range(iterations):
        world = agent.make_world(state, state.current_player)
        agent.run_iteration(root, world)
    return root


def describe_tree(root):
    """Count the nodes made in each turn, and find the deepest node."""
    turn_counts = [0, 0, 0, 0]
    deepest = 0
    waiting = []
    for child in root.children.values():
        waiting.append((child, 1, 0))

    while len(waiting) > 0:
        node, depth, turn = waiting.pop()
        turn_counts[min(turn, 3)] += 1
        deepest = max(deepest, depth)

        next_turn = turn
        if node.action.kind == "end_turn":
            next_turn = turn + 1
        for child in node.children.values():
            waiting.append((child, depth + 1, next_turn))
    return turn_counts, deepest


def top_move_share(root):
    """How much of the search went to the move the agent would play."""
    total = 0
    most = 0
    for child in root.children.values():
        total += child.visits
        most = max(most, child.visits)
    return most / total


def main():
    iterations = ITERATIONS
    if len(sys.argv) > 1:
        iterations = int(sys.argv[1])
    print(f"One tree of {iterations:,} iterations per search, one core")

    for turn in TURNS:
        state = position_at_turn(turn)
        print()
        print(f"Game turn {turn}")
        print("     C   this turn   opponent   next turn   later   deepest   top move   seconds")
        for c in C_VALUES:
            start = time.perf_counter()
            root = build_tree(state, c, iterations)
            seconds = time.perf_counter() - start

            turn_counts, deepest = describe_tree(root)
            nodes = sum(turn_counts)
            shares = []
            for count in turn_counts:
                shares.append(100 * count / nodes)
            print(f"  {c:4}   {shares[0]:8.1f}%  {shares[1]:8.1f}%  {shares[2]:9.1f}%  {shares[3]:5.1f}%"
                  f"   {deepest:7}   {100 * top_move_share(root):7.0f}%   {seconds:7.1f}", flush=True)


if __name__ == "__main__":
    main()
