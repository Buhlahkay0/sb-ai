import math
import random
import time
from concurrent.futures import ProcessPoolExecutor

from engine.belief import determinize
from engine.rules import apply_action, legal_actions

EXPLORATION = 1.4
ITERATIONS_PER_WORLD = 200
MAX_PLAYOUT_TURNS = 40
# Time kept back when searching in other processes, for sending the work out and the votes back
PARALLEL_MARGIN = 0.05

# The helper processes are started once and reused for every move
pool = None
pool_size = 0


class Node:
    """One position in the search tree, reached by playing `action` from the parent."""

    def __init__(self, action, parent, mover, untried):
        self.action = action
        self.parent = parent
        self.mover = mover
        self.untried = untried
        self.children = []
        self.visits = 0
        self.wins = 0


class MCTSAgent:
    """Monte Carlo tree search over several guessed worlds, combined by voting.

    It thinks for `seconds` per move, or for exactly `iterations` if that is set (used for repeatable
    tests and tournaments).

    If `worlds` is None, each guessed world gets ITERATIONS_PER_WORLD iterations, so more thinking time
    means more worlds. If `worlds` is set, the thinking budget is split evenly across that many worlds.

    With `workers` above 1, the worlds are shared out between that many processes that search at the same time.
    `workers` = 1 searches everything in this process, the original way.
    """

    def __init__(self, seed=None, seconds=1.0, iterations=None, worlds=None, workers=1):
        self.rng = random.Random(seed)
        self.seconds = seconds
        self.iterations = iterations
        self.worlds = worlds
        self.workers = workers

    def choose_action(self, state):
        actions = legal_actions(state)
        if len(actions) == 1:
            return actions[0]

        player = state.current_player
        start = time.perf_counter()

        # MCTS treats a win later the same as a win now, so take an immediate win if there is one
        world = determinize(state, player, self.rng)
        for action in legal_actions(world):
            after = world.clone()
            apply_action(after, action)
            if after.winner == player:
                return action

        if self.workers > 1:
            votes = self.collect_votes_in_parallel(state, player, start)
        else:
            votes = self.collect_votes(state, player, start)

        best_key = None
        for key in votes:
            if best_key is None or votes[key] > votes[best_key]:
                best_key = key
        for action in actions:
            if action_key(action) == best_key:
                return action
        return actions[0]

    def collect_votes(self, state, player, start):
        """Search guessed worlds one after another and add up how often each move was visited."""
        world_number = 0
        iterations_done = 0
        votes = {}

        # The opponent's hand is hidden, so search guessed worlds one after another and add up their votes
        while self.more_worlds(world_number, iterations_done, start):
            world = determinize(state, player, self.rng)
            root = Node(None, None, None, legal_actions(world))
            limit, deadline = self.world_budget(world_number, iterations_done, start)
            count = 0
            while count < limit and (count == 0 or time.perf_counter() < deadline):
                self.run_iteration(root, world)
                count += 1
            iterations_done += count
            world_number += 1

            for child in root.children:
                key = action_key(child.action)
                votes[key] = votes.get(key, 0) + child.visits
        return votes

    def collect_votes_in_parallel(self, state, player, start):
        """Give each helper process its share of the worlds, search them all at once, and add up the votes."""
        seconds_left = max(0.01, self.seconds - (time.perf_counter() - start) - PARALLEL_MARGIN)
        search_state = state.clone()
        search_state.record_events = False
        search_state.events = []

        jobs = []
        for share in range(self.workers):
            helper = self.make_worker(seconds_left, share)
            if helper is not None:
                jobs.append(worker_pool(self.workers).submit(helper_votes, helper, search_state, player))

        votes = {}
        for job in jobs:
            helper_result = job.result()
            for key in helper_result:
                votes[key] = votes.get(key, 0) + helper_result[key]
        return votes

    def make_worker(self, seconds, share):
        """An agent that searches share number `share` of this agent's work in another process. None if that share is empty."""
        worlds = None
        if self.worlds is not None:
            worlds = split(self.worlds, self.workers, share)
        iterations = None
        if self.iterations is not None:
            iterations = split(self.iterations, self.workers, share)
        if worlds == 0 or iterations == 0:
            return None
        return MCTSAgent(self.rng.randrange(2 ** 32), seconds, iterations, worlds)

    def more_worlds(self, world_number, iterations_done, start):
        if self.worlds is not None:
            return world_number < self.worlds
        if self.iterations is not None:
            return iterations_done < self.iterations
        return world_number == 0 or time.perf_counter() < start + self.seconds

    def world_budget(self, world_number, iterations_done, start):
        """How many iterations this world may use, and the time it must stop by."""
        if self.worlds is not None:
            if self.iterations is not None:
                return max(1, self.iterations // self.worlds), math.inf
            return math.inf, start + self.seconds * (world_number + 1) / self.worlds
        if self.iterations is not None:
            return min(ITERATIONS_PER_WORLD, self.iterations - iterations_done), math.inf
        return ITERATIONS_PER_WORLD, start + self.seconds

    def run_iteration(self, root, world):
        state = world.clone()
        node = root

        # 1. Select: walk down through moves that are already in the tree
        while len(node.untried) == 0 and len(node.children) > 0 and state.winner is None:
            node = best_child(node)
            apply_action(state, node.action)

        # 2. Expand: add one new move to the tree
        if len(node.untried) > 0 and state.winner is None:
            action = node.untried.pop(self.rng.randrange(len(node.untried)))
            mover = state.current_player
            apply_action(state, action)
            child = Node(action, node, mover, legal_actions(state))
            node.children.append(child)
            node = child

        # 3. Playout: finish the game with random moves
        winner = self.playout(state)

        # 4. Update: every node on the way back up records the result for the player who moved into it
        while node is not None:
            node.visits += 1
            if winner is None:
                node.wins += 0.5
            elif winner == node.mover:
                node.wins += 1
            node = node.parent

    def playout(self, state):
        last_turn = state.turn + MAX_PLAYOUT_TURNS
        while state.winner is None and state.turn <= last_turn:
            apply_action(state, self.rng.choice(legal_actions(state)))
        return state.winner


def split(total, parts, index):
    """Share `total` out as evenly as possible between `parts`. Returns the share for part number `index`."""
    share = total // parts
    if index < total % parts:
        share += 1
    return share


def helper_votes(helper, state, player):
    """Runs inside a helper process."""
    return helper.collect_votes(state, player, time.perf_counter())


def worker_pool(size):
    global pool, pool_size
    if pool is None or pool_size != size:
        if pool is not None:
            pool.shutdown()
        pool = ProcessPoolExecutor(max_workers=size)
        pool_size = size
    return pool


def best_child(node):
    """Pick the child with the best balance of win rate and how little it has been explored (UCT)."""
    best = None
    best_value = None
    for child in node.children:
        win_rate = child.wins / child.visits
        exploration = EXPLORATION * math.sqrt(math.log(node.visits) / child.visits)
        value = win_rate + exploration
        if best_value is None or value > best_value:
            best = child
            best_value = value
    return best


def action_key(action):
    # The same move in different guessed worlds is a different Action object, so compare by its details
    return (action.kind, action.card_id, action.row, action.col)
