from agents.cheating_agent import CheatingISMCTSAgent
from agents.registry import make_agent
from tests.test_ismcts import legal_keys, played_game
from agents.mcts_agent import action_key


def test_cheater_sees_the_real_opponent_hand():
    state = played_game(4, 6)
    player = state.current_player
    agent = CheatingISMCTSAgent(seed=1)

    world = agent.make_world(state, player)
    assert world.players[1 - player].hand == state.players[1 - player].hand
    assert world.rng is not state.rng


def test_cheater_chooses_legal_moves():
    state = played_game(5, 8)
    agent = make_agent("cheater", 3, iterations=100)
    action = agent.choose_action(state)
    assert action_key(action) in legal_keys(state)


def test_cheater_workers_are_cheaters_too():
    agent = CheatingISMCTSAgent(seed=2, iterations=10, workers=2, playout_policy="smart")
    worker = agent.make_worker(1.0, 0)
    assert type(worker) == CheatingISMCTSAgent
    assert worker.playout_policy == "smart"
