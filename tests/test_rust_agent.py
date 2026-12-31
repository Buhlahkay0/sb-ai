import subprocess
import time
from types import SimpleNamespace

import pytest

import agents.ismcts_agent
import agents.mcts_agent
import agents.rust_agent
from agents.ismcts_agent import ISMCTSAgent
from agents.mcts_agent import EXPLORATION
from agents.registry import make_agent
from agents.rust_agent import PLAYOUTS_IN_RUST, RustAgent, visible_position
from engine.frontline import frontline, frontline_from_board
from engine.rules import apply_action, legal_actions
from engine.setup import new_game
from harness.tournament import agent_settings, describe, parse_args, play_game
from tests.test_rust_engine import (
    REPO,
    SEARCH_ITERATIONS,
    RustRandom,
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
@pytest.mark.parametrize("playout", PLAYOUTS_IN_RUST)
def test_rust_agent_votes_exactly_like_python(same_luck, playout):
    agent = RustAgent(iterations=SEARCH_ITERATIONS, exploration=EXPLORATION, playout_policy=playout)
    for seed, state in enumerate(positions_to_search()):
        expected = search_in_python(state, seed, SEARCH_ITERATIONS, playout)
        answer = agent.search(state, seed)
        assert answer["action"] == expected["chosen"]
        assert answer["votes"] == expected["votes"]


class PoolInThisProcess:
    """Stands in for Python's helper processes, which would not get the matching luck."""

    def submit(self, function, *inputs):
        result = function(*inputs)
        return SimpleNamespace(result=lambda: result)


class VoteKeeper(ISMCTSAgent):
    votes = {}

    def collect_votes_in_parallel(self, state, player, start):
        self.votes = super().collect_votes_in_parallel(state, player, start)
        return self.votes


@needs_rust
@pytest.mark.parametrize("playout", PLAYOUTS_IN_RUST)
def test_trees_vote_exactly_like_python(same_luck, monkeypatch, playout):
    monkeypatch.setattr(agents.ismcts_agent, "random", SimpleNamespace(Random=RustRandom))
    monkeypatch.setattr(agents.mcts_agent, "worker_pool", lambda size: PoolInThisProcess())
    trees = 3
    for seed, state in enumerate(positions_to_search()[::2]):
        # Python shares its iterations out between the trees, and Rust gives every tree the whole number
        python = VoteKeeper(seed, iterations=100 * trees, workers=trees, exploration=0.7, playout_policy=playout)
        chosen = python.choose_action(state)
        rust = RustAgent(iterations=100, trees=trees, exploration=0.7, playout_policy=playout)
        answer = rust.search(state, seed)
        assert answer["action"] == describe_action(chosen)
        assert answer["votes"] == [[list(key), python.votes[key]] for key in python.votes]


@needs_rust
def test_cores_change_the_speed_but_not_the_votes():
    state = new_game(4, "swarm")
    one_core = RustAgent(iterations=2000, trees=6, workers=1).search(state, 1)
    for cores in [2, 4, 6, 8]:
        assert RustAgent(iterations=2000, trees=6, workers=cores).search(state, 1) == one_core
    assert sum(visits for action, visits in one_core["votes"]) == 12000


@needs_rust
def test_trees_share_the_time_when_there_are_not_enough_cores():
    start = time.perf_counter()
    RustAgent(seconds=0.4, trees=4, workers=2).search(new_game(4, "swarm"), 1)
    assert 0.35 < time.perf_counter() - start < 0.7


@needs_rust
@pytest.mark.parametrize("playout", PLAYOUTS_IN_RUST)
def test_one_core_on_a_shared_tree_does_the_normal_search(playout):
    for seed, state in enumerate(positions_to_search()):
        settings = {"iterations": 3000, "exploration": 0.7, "playout_policy": playout}
        shared = RustAgent(**settings).search(state, seed, measure_depth=True)
        assert shared == RustAgent(trees=1, **settings).search(state, seed, measure_depth=True)


@needs_rust
def test_cores_on_a_shared_tree_never_lose_or_repeat_an_iteration():
    state = new_game(4, "swarm")
    for seed in range(20):
        answer = RustAgent(iterations=5000, workers=6).search(state, seed)
        assert sum(visits for action, visits in answer["votes"]) == 5000


@needs_rust
def test_a_shared_tree_agrees_with_one_core_on_how_good_moves_are():
    """The cores change the order things happen in, so the votes only have to be close."""
    state = new_game(4, "swarm")
    settings = {"iterations": 60000, "exploration": 1.4, "playout_policy": "random"}
    alone = dict_of_votes(RustAgent(workers=1, **settings).search(state, 1))
    together = dict_of_votes(RustAgent(workers=6, **settings).search(state, 1))
    assert together.keys() == alone.keys()
    difference = sum(abs(together[move] - alone[move]) for move in alone)
    assert difference / 60000 < 0.4


def dict_of_votes(answer):
    return {tuple(action): visits for action, visits in answer["votes"]}


@needs_rust
def test_a_shared_tree_stops_on_time():
    start = time.perf_counter()
    RustAgent(seconds=0.3, workers=6).search(new_game(4, "swarm"), 1)
    assert 0.25 < time.perf_counter() - start < 0.6


class TreeKeeper(ISMCTSAgent):
    def run_iteration(self, root, world):
        self.root = root
        super().run_iteration(root, world)


def actions_by_turn(kinds):
    """How many actions are in this turn, the opponent's, the next turn and later."""
    counts = [0, 0, 0, 0]
    turn = 0
    for kind in kinds:
        counts[min(turn, 3)] += 1
        if kind == "end_turn":
            turn += 1
    return counts


def depth_in_python(root):
    """The numbers rust/src/depth.rs reports, worked out by following every node back to the start."""
    stops = []
    waiting = list(root.children.values())
    while len(waiting) > 0:
        node = waiting.pop()
        waiting += node.children.values()
        kinds = []
        step = node
        while step is not root:
            kinds.insert(0, step.action.kind)
            step = step.parent
        stopped = node.visits - sum(child.visits for child in node.children.values())
        stops += [(actions_by_turn(kinds), kinds[:-1].count("end_turn"))] * stopped

    main_line = []
    node = root
    while len(node.children) > 0:
        node = max(node.children.values(), key=lambda child: child.visits)
        if node.visits < 100:
            break
        main_line.append(node.action.kind)

    average = []
    ended_in = []
    for turn in range(4):
        average.append(sum(counts[turn] for counts, ended in stops) / len(stops))
        ended_in.append(sum(min(ended, 3) == turn for counts, ended in stops) / len(stops))
    return {
        "average": average,
        "main_line": actions_by_turn(main_line),
        "deepest": max(sum(counts) for counts, ended in stops),
        "ended_in": ended_in,
    }


@needs_rust
def test_measured_depth_matches_python(same_luck):
    for seed, state in enumerate(positions_to_search()):
        python = TreeKeeper(iterations=400, exploration=0.35, playout_policy="random")
        python.rng = RustRandom(seed)
        python.root = None
        python.choose_action(state)
        agent = RustAgent(iterations=400, exploration=0.35, playout_policy="random")
        depth = agent.search(state, seed, measure_depth=True).get("depth")
        if python.root is None:
            assert depth is None
            continue

        expected = depth_in_python(python.root)
        assert depth["average"] == pytest.approx(expected["average"])
        assert depth["main_line"] == expected["main_line"]
        assert depth["ended_in"] == pytest.approx(expected["ended_in"])
        # Several paths can be equally deep, so only the length has to match
        assert sum(depth["deepest"]) == expected["deepest"]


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
    assert "cycle" in [past_move["kind"] for history in state.history for past_move in history]
    for player in range(2):
        other = visible_position(state, player)["players"][1 - player]
        assert other["hand"] == [None] * len(state.players[1 - player].hand)
        assert other["deck"] == []
        assert not other["cycled_this_turn"]
        assert all(past_move["kind"] == "play" for past_move in other["history"])


@needs_rust
def test_a_card_rust_does_not_know_gives_a_clear_error_and_the_next_game_still_works():
    state = new_game(1, "swarm")
    state.deck_lists[0][0] = "made_up_card"
    with pytest.raises(RuntimeError, match="made_up_card is missing"):
        RustAgent(iterations=10).choose_action(state)
    RustAgent(iterations=10).choose_action(new_game(1, "swarm"))


def test_a_missing_build_says_how_to_build_it(monkeypatch, tmp_path):
    monkeypatch.setattr(agents.rust_agent, "program", None)
    monkeypatch.setattr(agents.rust_agent, "PROGRAM", tmp_path / "agent")
    with pytest.raises(RuntimeError, match="cargo build"):
        RustAgent(iterations=10).choose_action(new_game(1, "swarm"))


@needs_rust
@pytest.mark.parametrize("deck", ["starter", "swarm"])
def test_plays_whole_games_with_both_decks(deck):
    players = [RustAgent(seed=1, iterations=50), RustAgent(seed=2, iterations=50, playout_policy="random")]
    state = new_game(3, deck)
    while state.winner is None:
        apply_action(state, players[state.current_player].choose_action(state))


def test_tournaments_refuse_playouts_rust_does_not_have(capsys):
    command = ["rust", "ismcts", "--deck", "swarm"]
    assert parse_args(command + ["--playout-a", "smart", "--playout-b", "greedy"]).playout_a == "smart"
    with pytest.raises(SystemExit):
        parse_args(command + ["--playout", "greedy"])
    assert "doesn't have greedy playouts" in capsys.readouterr().err


def test_tournaments_set_the_number_of_trees(capsys):
    command = ["rust", "rust", "--deck", "swarm", "--trees-a", "6"]
    args = parse_args(command)
    assert (args.trees_a, args.trees) == (6, None)
    voter = make_agent("rust", 0, trees=6, iterations=100)
    assert agent_settings(voter)["trees"] == 6
    assert describe("rust", voter, "swarm") == "rust (100 it, 6 trees, swarm deck)"
    assert agent_settings(make_agent("rust", 0))["trees"] == 1
    assert agent_settings(make_agent("ismcts", 0))["trees"] is None
    with pytest.raises(SystemExit):
        parse_args(["rust", "rust", "--deck", "swarm", "--trees", "0"])


@needs_rust
def test_the_defaults_are_a_shared_tree_with_smart_playouts_and_a_low_c(monkeypatch):
    sent = []
    ask_rust = agents.rust_agent.ask_rust
    monkeypatch.setattr(agents.rust_agent, "ask_rust", lambda position: sent.append(position) or ask_rust(position))
    state = new_game(4, "swarm")
    make_agent("rust", 0, iterations=100, workers=6).choose_action(state)
    make_agent("rust", 0, iterations=100, workers=6, trees=6).choose_action(state)
    assert [(position["shared_tree"], position["trees"]) for position in sent] == [(True, 1), (False, 6)]
    assert (sent[0]["playout"], sent[0]["exploration"]) == ("smart", 0.35)

    # The Python ISMCTS keeps the settings its results were measured with
    python = make_agent("ismcts", 0)
    assert (python.playout_policy, python.exploration) == ("random", 1.4)


def test_labels_show_settings_that_are_not_the_defaults():
    assert describe("rust", make_agent("rust", 0, iterations=100), "swarm") == "rust (100 it, swarm deck)"
    old = make_agent("rust", 0, iterations=100, playout="random", exploration=1.4)
    assert describe("rust", old, "swarm") == "rust (100 it, random, exploration 1.4, swarm deck)"
