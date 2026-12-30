from agents.cheating_agent import CheatingISMCTSAgent
from agents.greedy_agent import GreedyAgent
from agents.ismcts_agent import ISMCTSAgent
from agents.mcts_agent import MCTSAgent
from agents.random_agent import RandomAgent
from agents.rust_agent import RustAgent

AGENTS = {
    "random": RandomAgent,
    "greedy": GreedyAgent,
    "mcts": MCTSAgent,
    "ismcts": ISMCTSAgent,
    "cheater": CheatingISMCTSAgent,
    "rust": RustAgent,
}


def make_agent(name, seed, seconds=None, worlds=None, workers=None, iterations=None, playout=None, cutoff=None,
               greedy_chance=None, exploration=None, trees=None, guess_deck=None, guess_level=None):
    agent = AGENTS[name](seed)
    if seconds is not None and hasattr(agent, "seconds"):
        agent.seconds = seconds
    if worlds is not None and hasattr(agent, "worlds"):
        agent.worlds = worlds
    if workers is not None and hasattr(agent, "workers"):
        agent.workers = workers
    if iterations is not None and hasattr(agent, "iterations"):
        agent.iterations = iterations
    if playout is not None and hasattr(agent, "playout_policy"):
        agent.playout_policy = playout
    if cutoff is not None and hasattr(agent, "cutoff"):
        agent.cutoff = cutoff
    if greedy_chance is not None and hasattr(agent, "greedy_chance"):
        agent.greedy_chance = greedy_chance
    if exploration is not None and hasattr(agent, "exploration"):
        agent.exploration = exploration
    if trees is not None and hasattr(agent, "trees"):
        agent.trees = trees
    if guess_deck is not None and hasattr(agent, "guess_deck"):
        agent.guess_deck = guess_deck
    if guess_level is not None and hasattr(agent, "guess_level"):
        agent.guess_level = guess_level
    return agent
