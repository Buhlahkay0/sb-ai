import time

from agents.ismcts_agent import ISNode, ISMCTSAgent
from agents.mcts_agent import action_key
from agents.random_agent import RandomAgent
from agents.registry import make_agent
from engine.belief import determinize
from engine.rules import apply_action, legal_actions
from engine.setup import new_game
from engine.state import Unit
from harness.tournament import describe
from tests.test_mcts import make_state


def played_game(seed, moves):
    state = new_game(seed, "starter")
    agent = RandomAgent(seed)
    for i in range(moves):
        if state.winner is None:
            apply_action(state, agent.choose_action(state))
    return state


def legal_keys(state):
    keys = []
    for action in legal_actions(state):
        keys.append(action_key(action))
    return keys


def test_ismcts_takes_a_winning_move():
    state = make_state()
    state.players[1].base_health = 1
    state.board.place(1, 3, Unit(0, "filler0", 1))
    state.players[0].hand = ["finisher"]

    action = ISMCTSAgent(seed=1, iterations=200).choose_action(state)
    apply_action(state, action)
    assert state.winner == 0


def test_ismcts_only_chooses_legal_moves():
    state = new_game(2, "starter")
    agent = ISMCTSAgent(seed=2, iterations=50)
    for i in range(15):
        if state.winner is not None:
            break
        action = agent.choose_action(state)
        assert action_key(action) in legal_keys(state)
        apply_action(state, action)


def test_ismcts_is_repeatable():
    state = played_game(3, 6)
    first = ISMCTSAgent(seed=3, iterations=150).choose_action(state)
    second = ISMCTSAgent(seed=3, iterations=150).choose_action(state)
    assert action_key(first) == action_key(second)


def test_moves_are_never_visited_more_often_than_they_were_available():
    state = played_game(4, 6)
    agent = ISMCTSAgent(seed=4)
    root = ISNode(None, None, None)
    for i in range(300):
        agent.run_iteration(root, determinize(state, state.current_player, agent.rng))

    assert root.visits == 300
    waiting = [root]
    while len(waiting) > 0:
        node = waiting.pop()
        children_visits = 0
        for child in node.children.values():
            assert 1 <= child.visits <= child.available
            children_visits += child.visits
            waiting.append(child)
        assert children_visits <= node.visits


def test_ismcts_stays_within_its_thinking_time():
    state = played_game(5, 4)
    start = time.perf_counter()
    ISMCTSAgent(seed=5, seconds=0.2).choose_action(state)
    assert time.perf_counter() - start < 0.6


def test_parallel_ismcts_uses_every_iteration_and_is_repeatable():
    state = played_game(6, 4)
    first = ISMCTSAgent(seed=6, iterations=120, workers=2)
    second = ISMCTSAgent(seed=6, iterations=120, workers=2)
    player = state.current_player
    votes = first.collect_votes_in_parallel(state, player, time.perf_counter())
    total = 0
    for key in votes:
        total += votes[key]
    assert total == 120
    assert votes == second.collect_votes_in_parallel(state, player, time.perf_counter())


def test_ismcts_has_no_worlds_setting():
    agent = make_agent("ismcts", 1, worlds=30, iterations=500)
    assert not hasattr(agent, "worlds")
    assert describe("ismcts", agent, "swarm") == "ismcts (500 it, swarm deck)"
