import random

from agents.evaluation import evaluate
from engine.belief import determinize
from engine.rules import apply_action, legal_actions


class GreedyAgent:
    """Tries every legal move one step ahead and picks the one with the best score."""

    def __init__(self, seed=None):
        self.rng = random.Random(seed)

    def choose_action(self, state):
        player = state.current_player
        world = determinize(state, player, self.rng)

        best_score = None
        best_actions = []
        for action in legal_actions(world):
            after = world.clone()
            apply_action(after, action)
            score = evaluate(after, player)
            if best_score is None or score > best_score:
                best_score = score
                best_actions = [action]
            elif score == best_score:
                best_actions.append(action)
        return self.rng.choice(best_actions)
