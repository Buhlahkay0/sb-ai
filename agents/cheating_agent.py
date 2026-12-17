import random

from agents.ismcts_agent import ISMCTSAgent


class CheatingISMCTSAgent(ISMCTSAgent):
    """ISMCTS implementation that can see the opponents hand"""

    def make_world(self, state, player):
        world = state.clone()
        world.rng = random.Random(self.rng.randrange(2 ** 32))
        world.record_events = False
        world.events = []
        return world
