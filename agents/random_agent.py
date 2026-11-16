import random

from engine.rules import legal_actions


class RandomAgent:
    def __init__(self, seed=None):
        self.rng = random.Random(seed)

    def choose_action(self, state):
        return self.rng.choice(legal_actions(state))
