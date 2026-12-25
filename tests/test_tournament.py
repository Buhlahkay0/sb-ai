import csv
from functools import partial

import pytest

from agents.random_agent import RandomAgent
from agents.registry import make_agent
from harness.tournament import (
    RESULT_COLUMNS,
    agent_settings,
    describe,
    elo_difference,
    margin_of_error,
    parse_args,
    play_game,
    run_match,
    save_results,
    side_value,
)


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


def test_make_agent_sets_iterations():
    assert make_agent("mcts", 1, iterations=500).iterations == 500


def test_playing_games_at_once_gives_the_same_results():
    one_at_a_time = run_match(RandomAgent, RandomAgent, games=6, first_seed=3)
    at_once = run_match(RandomAgent, RandomAgent, games=6, first_seed=3, jobs=3)
    for key in ["a_wins", "b_wins", "unfinished", "first_player_wins", "total_turns"]:
        assert one_at_a_time[key] == at_once[key]


def test_mcts_games_can_be_played_at_once():
    make_mcts = partial(make_agent, "mcts", iterations=10, worlds=2)
    results = run_match(make_mcts, RandomAgent, games=2, jobs=2)
    assert results["a_wins"] + results["b_wins"] + results["unfinished"] == 2


def test_shared_options_apply_to_both_agents_and_one_side_options_win():
    args = parse_args(["mcts", "mcts", "--worlds", "12", "--iterations-a", "2000", "--iterations-b", "4000"])
    assert side_value(args, "worlds", "a") == 12
    assert side_value(args, "worlds", "b") == 12
    assert side_value(args, "iterations", "a") == 2000
    assert side_value(args, "iterations", "b") == 4000
    assert side_value(args, "deck", "a") == "starter"


def test_bad_options_are_rejected():
    with pytest.raises(SystemExit):
        parse_args(["mcts", "mcts", "--jobs", "6", "--cores", "6"])
    with pytest.raises(SystemExit):
        parse_args(["mcts", "mcts", "--deck", "nonsense"])
    with pytest.raises(SystemExit):
        parse_args(["mcts", "nobody"])


def test_labels_show_the_settings_that_matter():
    mcts = make_agent("mcts", 1, seconds=5, worlds=12, iterations=2000)
    assert describe("mcts", mcts, "swarm") == "mcts (2000 it, 12 worlds, swarm deck)"
    timed = make_agent("mcts", 1, seconds=2.0)
    assert describe("mcts", timed, "starter") == "mcts (2.0 s, auto worlds, starter deck)"
    assert describe("random", RandomAgent(1), "starter") == "random (starter deck)"


def test_elo_difference():
    assert elo_difference({"games": 10, "a_wins": 5, "b_wins": 5, "unfinished": 0}) == pytest.approx(0)
    assert elo_difference({"games": 4, "a_wins": 3, "b_wins": 1, "unfinished": 0}) == pytest.approx(191, abs=1)
    assert elo_difference({"games": 4, "a_wins": 4, "b_wins": 0, "unfinished": 0}) is None


def test_results_are_added_to_a_csv_file(tmp_path):
    path = tmp_path / "results.csv"
    results = run_match(RandomAgent, RandomAgent, games=4)
    settings = [agent_settings(RandomAgent(1)), agent_settings(make_agent("mcts", 1, iterations=100))]
    for repeat in range(2):
        save_results(path, ["random", "mcts"], settings, ["starter", "swarm"], 1, 0, results)

    with path.open() as file:
        rows = list(csv.DictReader(file))
    assert len(rows) == 2
    assert list(rows[0].keys()) == RESULT_COLUMNS
    assert rows[0]["agent_b"] == "mcts"
    assert rows[0]["iterations_b"] == "100"
    assert rows[0]["deck_b"] == "swarm"
    assert rows[0]["games"] == "4"


def test_older_csv_files_get_the_new_columns(tmp_path):
    path = tmp_path / "results.csv"
    path.write_text("date,commit,agent_a\n2026-12-05,abc1234,ismcts\n")
    results = run_match(RandomAgent, RandomAgent, games=2)
    settings = [agent_settings(RandomAgent(1)), agent_settings(make_agent("ismcts", 1, playout="smart"))]
    save_results(path, ["random", "ismcts"], settings, ["starter", "starter"], 1, 0, results)

    with path.open() as file:
        rows = list(csv.DictReader(file))
    assert list(rows[0].keys()) == RESULT_COLUMNS
    assert rows[0]["commit"] == "abc1234"
    assert rows[0]["playout_b"] == ""
    assert rows[1]["playout_b"] == "smart"
