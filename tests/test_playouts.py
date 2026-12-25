import random

from agents.ismcts_agent import ISMCTSAgent
from agents.mcts_agent import action_key
from agents.playouts import greedy_move, score_for_player_0, smart_move
from agents.registry import make_agent
from engine.rules import apply_action, legal_actions
from harness.tournament import describe
from tests.test_ismcts import played_game
from tests.test_mcts import make_state as make_finisher_state
from tests.test_swarm import add, make_state
from engine.state import Unit


def test_finished_games_score_for_certain():
    state = make_state([])
    state.winner = 0
    assert score_for_player_0(state, True) == 1
    state.winner = 1
    assert score_for_player_0(state, False) == 0


def test_cut_short_playouts_are_judged_by_the_position():
    state = make_state([])
    assert score_for_player_0(state, True) == 0.5
    add(state, 2, 1, 0, "gifted_recruits", 10)
    ahead = score_for_player_0(state, True)
    assert 0.5 < ahead < 1
    assert score_for_player_0(state, False) == 0.5


def test_smart_playouts_aim_either_side_spells_at_enemies():
    state = make_state(["demotivating_strike"])
    add(state, 3, 0, 0, "gifted_recruits", 5)
    add(state, 1, 1, 1, "gifted_recruits", 5)
    rng = random.Random(1)
    for i in range(20):
        action = smart_move(state, rng)
        assert (action.row, action.col) == (1, 1)


def test_smart_playouts_put_units_as_far_forward_as_they_can():
    state = make_state(["gifted_recruits"])
    add(state, 2, 3, 0, "gifted_recruits", 5)
    rng = random.Random(2)
    for i in range(20):
        action = smart_move(state, rng)
        assert action.kind == "play"
        assert action.row == 2


def test_smart_playouts_only_cycle_or_end_the_turn_when_nothing_is_playable():
    state = make_state(["gifted_recruits"])
    rng = random.Random(3)
    for i in range(20):
        assert smart_move(state, rng).kind == "play"
    state.players[0].mana = 0
    kinds = set()
    for i in range(20):
        kinds.add(smart_move(state, rng).kind)
    assert kinds == {"cycle", "end_turn"}


def test_greedy_playouts_take_a_winning_move():
    state = make_finisher_state()
    state.players[1].base_health = 1
    state.board.place(1, 3, Unit(0, "filler0", 1))
    state.players[0].hand = ["finisher"]
    apply_action(state, greedy_move(state, random.Random(4)))
    assert state.winner == 0


def test_ismcts_defaults_are_the_original_random_playouts():
    agent = ISMCTSAgent(1)
    assert agent.playout_policy == "random"
    assert agent.cutoff is None
    assert agent.exploration == 1.4


def test_ismcts_with_each_playout_option_chooses_legal_moves():
    state = played_game(5, 6)
    options = [
        {"playout_policy": "smart", "cutoff": 2},
        {"playout_policy": "greedy", "greedy_chance": 0.5, "cutoff": 0},
        {"cutoff": 3, "exploration": 0.7},
    ]
    legal_keys = []
    for action in legal_actions(state):
        legal_keys.append(action_key(action))
    for settings in options:
        action = ISMCTSAgent(5, iterations=20, **settings).choose_action(state)
        assert action_key(action) in legal_keys


def test_parallel_helpers_keep_the_playout_settings():
    agent = ISMCTSAgent(1, iterations=100, workers=2, playout_policy="greedy", cutoff=3, greedy_chance=0.25,
                        exploration=0.7)
    helper = agent.make_worker(1.0, 0)
    assert helper.iterations == 50
    assert helper.playout_policy == "greedy"
    assert helper.cutoff == 3
    assert helper.greedy_chance == 0.25
    assert helper.exploration == 0.7


def test_make_agent_sets_playout_options_and_labels_show_them():
    agent = make_agent("ismcts", 1, iterations=500, playout="greedy", cutoff=4, greedy_chance=0.5, exploration=0.7)
    assert describe("ismcts", agent, "swarm") == "ismcts (500 it, greedy 0.5, cutoff 4, exploration 0.7, swarm deck)"
    smart = make_agent("ismcts", 1, iterations=500, playout="smart")
    assert describe("ismcts", smart, "swarm") == "ismcts (500 it, smart, swarm deck)"
    mcts = make_agent("mcts", 1, iterations=500, playout="smart", cutoff=4)
    assert not hasattr(mcts, "cutoff")
