import subprocess

import pytest

import agents.rust_agent
from agents.rust_agent import RustAgent, rust_can_play, visible_position
from engine.frontline import frontline, frontline_from_board
from engine.rules import apply_action, legal_actions
from engine.setup import new_game
from harness.tournament import parse_args, play_game
from server import app
from tests.test_rust_engine import (
    REPO,
    SEARCH_ITERATIONS,
    cargo_path,
    describe_action,
    same_luck,
    search_in_python,
)

needs_rust = pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")


@pytest.fixture(scope="module", autouse=True)
def build_the_agent():
    if cargo_path() is not None:
        command = [cargo_path(), "build", "--release", "--quiet", "--manifest-path", str(REPO / "rust" / "Cargo.toml")]
        subprocess.run(command, check=True)


def played_swarm_game(seed, moves):
    state = new_game(seed, "swarm")
    for i in range(moves):
        apply_action(state, state.rng.choice(legal_actions(state)))
    return state


def has_bucks(state, disabled):
    """Bucks of Wasteland with another unit on its side, so its ability has someone to help."""
    for row, col, unit in state.board.units():
        if unit.card_id == "bucks_of_wasteland" and unit.disabled == disabled:
            friends = [other for _, _, other in state.board.units() if other.owner == unit.owner]
            return len(friends) > 1
    return False


def has_vitalized(state):
    return any(unit.vitalized for row, col, unit in state.board.units())


def front_line_is_held(state):
    """The front line stays where it was after your units die, but only until your turn ends."""
    return frontline(state, state.current_player) != frontline_from_board(state, state.current_player)


def find_positions(count, wanted):
    """Positions from different random games where wanted(state) is true."""
    found = []
    seed = 0
    while len(found) < count:
        state = new_game(seed, "swarm")
        while state.winner is None:
            if len(legal_actions(state)) > 1 and wanted(state):
                found.append(state)
                break
            apply_action(state, state.rng.choice(legal_actions(state)))
        seed += 1
    return found


def positions_to_search():
    positions = []
    for turn in [1, 5, 9, 13]:
        positions += find_positions(1, lambda state: state.turn == turn)
    positions += find_positions(3, lambda state: has_bucks(state, disabled=False))
    positions += find_positions(4, lambda state: has_bucks(state, disabled=True))
    positions += find_positions(3, front_line_is_held)
    positions += find_positions(6, has_vitalized)
    positions += find_positions(2, lambda state: state.players[state.current_player].cycled_this_turn)
    return positions


@needs_rust
def test_rust_agent_votes_exactly_like_python(same_luck):
    agent = RustAgent(iterations=SEARCH_ITERATIONS)
    for seed, state in enumerate(positions_to_search()):
        expected = search_in_python(state, seed, SEARCH_ITERATIONS)
        answer = agent.search(state, seed)
        assert answer["action"] == expected["chosen"]
        assert answer["votes"] == expected["votes"]


@needs_rust
def test_rust_agent_plays_a_whole_game():
    result = play_game([RustAgent(1, iterations=300), RustAgent(2, iterations=300)], 5, ["swarm", "swarm"])
    assert result["winner"] in [0, 1]


@needs_rust
def test_rust_agent_is_repeatable():
    state = played_swarm_game(3, 8)
    first = RustAgent(3, iterations=500).choose_action(state)
    second = RustAgent(3, iterations=500).choose_action(state)
    assert describe_action(first) == describe_action(second)


@needs_rust
def test_rust_agent_uses_its_settings():
    state = new_game(4, "swarm")
    few = RustAgent(iterations=100).search(state, 1)
    assert sum(visits for action, visits in few["votes"]) == 100
    timed = RustAgent(seconds=0.05).search(state, 1)
    assert sum(visits for action, visits in timed["votes"]) > 100
    curious = RustAgent(iterations=5000, exploration=5).search(state, 1)
    focused = RustAgent(iterations=5000, exploration=0.3).search(state, 1)
    assert most_votes(focused) > most_votes(curious)


def most_votes(answer):
    return max(visits for action, visits in answer["votes"])


def test_hidden_cards_are_never_sent():
    state = played_swarm_game(6, 14)
    for player in range(2):
        other = visible_position(state, player)["players"][1 - player]
        assert other["hand"] == [None] * len(state.players[1 - player].hand)
        assert other["deck"] == []
        for past_move in other["history"]:
            assert past_move["kind"] == "play" or past_move["card_id"] is None


@needs_rust
def test_a_card_rust_does_not_know_gives_a_clear_error_and_the_next_game_still_works():
    with pytest.raises(RuntimeError, match="can't do the ability"):
        RustAgent(iterations=10).choose_action(new_game(1, "starter"))
    RustAgent(iterations=10).choose_action(new_game(1, "swarm"))


def test_a_missing_build_says_how_to_build_it(monkeypatch, tmp_path):
    monkeypatch.setattr(agents.rust_agent, "program", None)
    monkeypatch.setattr(agents.rust_agent, "PROGRAM", tmp_path / "agent")
    with pytest.raises(RuntimeError, match="cargo build"):
        RustAgent(iterations=10).choose_action(new_game(1, "swarm"))


def test_only_decks_rust_knows_are_allowed():
    assert rust_can_play("swarm")
    assert not rust_can_play("starter")
    with pytest.raises(SystemExit):
        parse_args(["rust", "greedy"])
    parse_args(["rust", "greedy", "--deck", "swarm"])

    settings = {"mode": "human_vs_ai", "opponent": "rust", "decks": ["starter", "swarm"]}
    response = app.test_client().post("/api/games", json=settings)
    assert response.status_code == 400
    assert "starter" in response.json["error"]
