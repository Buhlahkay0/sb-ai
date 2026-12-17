import math
import random
import time

from agents.mcts_agent import EXPLORATION, MAX_PLAYOUT_TURNS, MCTSAgent, action_key, split
from agents.playouts import playout_move, score_for_player_0
from engine.belief import determinize
from engine.rules import apply_action, legal_actions


class ISNode:

    def __init__(self, action, parent, mover):
        self.action = action
        self.parent = parent
        self.mover = mover
        self.children = {}
        self.visits = 0
        self.wins = 0
        self.available = 0


class ISMCTSAgent(MCTSAgent):

    def __init__(self, seed=None, seconds=1.0, iterations=None, workers=1, playout_policy="random", cutoff=None,
                 greedy_chance=1.0, exploration=EXPLORATION):
        self.rng = random.Random(seed)
        self.seconds = seconds
        self.iterations = iterations
        self.workers = workers
        self.playout_policy = playout_policy
        self.cutoff = cutoff
        self.greedy_chance = greedy_chance
        self.exploration = exploration

    def collect_votes(self, state, player, start):
        root = ISNode(None, None, None)
        count = 0
        while self.keep_searching(count, start):
            world = self.make_world(state, player)
            self.run_iteration(root, world)
            count += 1

        votes = {}
        for key in root.children:
            votes[key] = root.children[key].visits
        return votes

    def make_world(self, state, player):
        return determinize(state, player, self.rng)

    def keep_searching(self, count, start):
        if self.iterations is not None:
            return count < self.iterations
        return count == 0 or time.perf_counter() < start + self.seconds

    def make_worker(self, seconds, share):
        iterations = None
        if self.iterations is not None:
            iterations = split(self.iterations, self.workers, share)
            if iterations == 0:
                return None
        return type(self)(self.rng.randrange(2 ** 32), seconds, iterations, 1, self.playout_policy, self.cutoff,
                          self.greedy_chance, self.exploration)

    def run_iteration(self, root, world):
        state = world
        node = root

        while state.winner is None:
            available, untried = split_moves(node, legal_actions(state))
            for child in available:
                child.available += 1

            if len(untried) > 0:
                action = untried[self.rng.randrange(len(untried))]
                child = ISNode(action, node, state.current_player)
                child.available = 1
                node.children[action_key(action)] = child
                apply_action(state, action)
                node = child
                break

            node = best_child(available, self.exploration)
            apply_action(state, node.action)

        score = self.playout_score(state)

        while node is not None:
            node.visits += 1
            if node.mover == 0:
                node.wins += score
            else:
                node.wins += 1 - score
            node = node.parent

    def playout_score(self, state):
        turns = MAX_PLAYOUT_TURNS
        if self.cutoff is not None:
            turns = self.cutoff
        last_turn = state.turn + turns
        while state.winner is None and state.turn <= last_turn:
            apply_action(state, playout_move(state, self.playout_policy, self.greedy_chance, self.rng))
        return score_for_player_0(state, self.cutoff is not None)


def split_moves(node, actions):
    available = []
    untried = []
    for action in actions:
        key = action_key(action)
        if key in node.children:
            available.append(node.children[key])
        else:
            untried.append(action)
    return available, untried


def best_child(children, exploration):
    """UCT, but measured against how often each move was available instead of how often the parent was visited"""
    best = None
    best_value = None
    for child in children:
        win_rate = child.wins / child.visits
        value = win_rate + exploration * math.sqrt(math.log(child.available) / child.visits)
        if best_value is None or value > best_value:
            best = child
            best_value = value
    return best
