from agents.greedy_agent import GreedyAgent
from agents.mcts_agent import MCTSAgent
from agents.random_agent import RandomAgent

# Add new agents here to make them available in the tournament and the web interface
AGENTS = {
    "random": RandomAgent,
    "greedy": GreedyAgent,
    "mcts": MCTSAgent,
}


def make_agent(name, seed, seconds=None, worlds=None, workers=None, iterations=None):
    """Create an agent by name. The other settings only apply to agents that use them (like MCTS)."""
    agent = AGENTS[name](seed)
    if seconds is not None and hasattr(agent, "seconds"):
        agent.seconds = seconds
    if worlds is not None and hasattr(agent, "worlds"):
        agent.worlds = worlds
    if workers is not None and hasattr(agent, "workers"):
        agent.workers = workers
    if iterations is not None and hasattr(agent, "iterations"):
        agent.iterations = iterations
    return agent
