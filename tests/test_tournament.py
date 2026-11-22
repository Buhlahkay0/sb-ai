import pytest

from agents.random_agent import RandomAgent
from agents.registry import make_agent
from harness.tournament import margin_of_error, play_game, run_match


class SeatRecorder:
    """A random agent that remembers which seats it was asked to move for."""

    def __init__(self, seed):
        self.agent = RandomAgent(seed)
        self.seats = set()

    def choose_action(self, state):
        self.seats.add(state.current_player)
        return self.agent.choose_action(state)


def test_play_game_returns_a_winner():
    game = play_game([RandomAgent(1), RandomAgent(2)], seed=1)
    assert game["winner"] in [0, 1]
    assert game["turns"] >= 1
    assert game["first_player"] in [0, 1]


def test_wins_add_up_to_the_number_of_games():
    results = run_match(RandomAgent, RandomAgent, games=10)
    assert results["a_wins"] + results["b_wins"] + results["unfinished"] == 10


def test_seats_alternate_between_games():
    made = []

    def make_recorder(seed):
        recorder = SeatRecorder(seed)
        made.append(recorder)
        return recorder

    run_match(make_recorder, RandomAgent, games=2)
    assert made[0].seats == {0}
    assert made[1].seats == {1}


class DeckRecorder:
    """A random agent that remembers which deck it was given."""

    def __init__(self, seed):
        self.agent = RandomAgent(seed)
        self.decks = set()

    def choose_action(self, state):
        self.decks.add(tuple(state.deck_lists[state.current_player]))
        return self.agent.choose_action(state)


def test_each_agent_keeps_its_deck_when_seats_swap():
    made = []

    def make_recorder(seed):
        recorder = DeckRecorder(seed)
        made.append(recorder)
        return recorder

    run_match(make_recorder, RandomAgent, games=2, deck_a="test", deck_b="starter")
    for recorder in made:
        assert len(recorder.decks) == 1
        assert "recruits_1" in list(recorder.decks)[0]


def test_same_match_gives_same_results():
    first = run_match(RandomAgent, RandomAgent, games=10, first_seed=5)
    second = run_match(RandomAgent, RandomAgent, games=10, first_seed=5)
    assert first["a_wins"] == second["a_wins"]
    assert first["total_turns"] == second["total_turns"]


def test_margin_of_error():
    assert margin_of_error(50, 100) == pytest.approx(0.098, abs=0.001)
    assert margin_of_error(100, 100) == 0


def test_make_agent_sets_thinking_time_only_for_agents_that_think():
    assert make_agent("mcts", 1, seconds=0.3).seconds == 0.3
    assert not hasattr(make_agent("random", 1, seconds=0.3), "seconds")
