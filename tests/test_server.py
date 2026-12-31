import json
import random
import subprocess
import time
from concurrent.futures import ThreadPoolExecutor

import pytest

import server
from agents import rust_game
from agents.rust_game import load_deck
from server import MAX_GAMES, app, games
from tests.test_rust_engine import REPO, cargo_path

pytestmark = pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")


@pytest.fixture(scope="module", autouse=True)
def build_the_game():
    if cargo_path() is not None:
        command = [cargo_path(), "build", "--release", "--quiet", "--manifest-path", str(REPO / "rust" / "Cargo.toml")]
        subprocess.run(command, check=True)


def both(**limit):
    """The same thinking limit for both sides."""
    return [limit, limit]


def start(mode):
    client = app.test_client()
    data = client.post("/api/games", json={"mode": mode}).get_json()
    return client, data


def test_human_game_starts_on_the_human_turn():
    client, data = start("human_vs_ai")
    state = data["state"]
    assert state["current_player"] == 0
    assert len(state["players"][0]["hand"]) == 4
    assert state["legal_actions"][-1]["kind"] == "end_turn"


def test_ai_hand_is_hidden_from_the_human():
    client, data = start("human_vs_ai")
    ai = data["state"]["players"][1]
    assert "hand" not in ai
    assert ai["hand_size"] == 4


def test_decks_are_listed():
    client = app.test_client()
    data = client.get("/api/decks").get_json()
    assert "starter" in data["decks"]
    assert "test" not in data["decks"]
    assert data["default"] == "starter"


def test_each_side_gets_the_chosen_deck():
    client = app.test_client()
    data = client.post("/api/games", json={"mode": "ai_vs_ai", "decks": ["swarm", "starter"]}).get_json()
    assert data["decks"] == ["swarm", "starter"]
    for player, deck in zip(data["state"]["players"], ["swarm", "starter"]):
        assert set(player["hand"]) <= set(load_deck(deck, 5))


def test_bad_decks_are_rejected():
    client = app.test_client()
    unknown = client.post("/api/games", json={"mode": "ai_vs_ai", "decks": ["starter", "nope"]})
    assert unknown.status_code == 400
    one_deck = client.post("/api/games", json={"mode": "ai_vs_ai", "decks": ["starter"]})
    assert one_deck.status_code == 400


def test_unknown_mode_is_rejected():
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "chess"})
    assert response.status_code == 400


def test_illegal_move_is_rejected():
    client, data = start("human_vs_ai")
    response = client.post(f"/api/games/{data['game_id']}/action", json={"kind": "play", "card_id": "felflares:1", "row": 0, "col": 0})
    assert response.status_code == 400
    assert response.get_json()["error"] == "That move isn't allowed"


def test_ending_turn_lets_the_ai_play():
    client, data = start("human_vs_ai")
    response = client.post(f"/api/games/{data['game_id']}/action", json={"kind": "end_turn"})
    result = response.get_json()
    assert response.status_code == 200
    events = result["events"]
    assert events[0]["kind"] == "end_turn"
    assert events[0]["player"] == 0
    assert events[1]["kind"] == "turn_start"
    assert events[1]["player"] == 1
    if result["state"]["winner"] is None:
        assert result["state"]["current_player"] == 0
        assert events[-1]["kind"] == "turn_start"
        assert events[-1]["player"] == 0


def test_spectator_sees_both_hands_and_steps_one_move():
    client, data = start("ai_vs_ai")
    for player in data["state"]["players"]:
        assert len(player["hand"]) == 4
    assert data["state"]["legal_actions"] == []

    result = client.post(f"/api/games/{data['game_id']}/step").get_json()
    assert len(result["events"]) >= 1


def test_human_game_cannot_be_stepped():
    client, data = start("human_vs_ai")
    response = client.post(f"/api/games/{data['game_id']}/step")
    assert response.status_code == 400


def test_unknown_game_is_404():
    client = app.test_client()
    assert client.get("/api/games/nope").status_code == 404


def test_cards_include_unit_type():
    client, data = start("human_vs_ai")
    assert data["state"]["cards"]["felflares:1"]["unit_type"] == ["Frostling"]
    assert data["state"]["cards"]["gifted_recruits:1"]["unit_type"] == ["Knight"]


def test_cards_say_which_abilities_can_still_trigger():
    client, data = start("human_vs_ai")
    cards = data["state"]["cards"]
    assert cards["green_prototypes:1"]["trigger"] == "death"
    # Felflares' ability only happens when it's played, so there's nothing left to show on the board
    assert cards["felflares:1"]["trigger"] is None


def test_events_carry_board_snapshots():
    client, data = start("human_vs_ai")
    result = client.post(f"/api/games/{data['game_id']}/action", json={"kind": "end_turn"}).get_json()
    for event in result["events"]:
        assert len(event["board"]) == 5
        assert len(event["base_health"]) == 2


def test_ai_cycles_are_hidden_from_the_human():
    client, data = start("human_vs_ai")
    cyclers = set()
    for i in range(10):
        cycle = next(action for action in data["state"]["legal_actions"] if action["kind"] == "cycle")
        for action in [cycle, {"kind": "end_turn"}]:
            data = client.post(f"/api/games/{data['game_id']}/action", json=action).get_json()
            cyclers.update(event["player"] for event in data["events"] if event["kind"] == "cycle")
        if data["state"]["winner"] is not None:
            break
    assert cyclers == {0}


def test_both_players_cycles_show_when_two_ais_play():
    client, data = start("ai_vs_ai")
    cyclers = set()
    for i in range(200):
        data = client.post(f"/api/games/{data['game_id']}/step").get_json()
        cyclers.update(event["player"] for event in data["events"] if event["kind"] == "cycle")
        if data["state"]["winner"] is not None:
            break
    assert cyclers == {0, 1}


def test_ai_discards_are_hidden_from_the_human():
    client = app.test_client()
    settings = {"mode": "human_vs_ai", "opponent": "random", "decks": ["new_rush", "new_rush"]}
    discards = {0: [], 1: []}
    for i in range(10):
        data = client.post("/api/games", json=settings).get_json()
        while data["state"]["winner"] is None:
            plays = [action for action in data["state"]["legal_actions"] if action["kind"] == "play"]
            action = plays[0] if plays else {"kind": "end_turn"}
            data = client.post(f"/api/games/{data['game_id']}/action", json=action).get_json()
            for event in data["events"]:
                if event["kind"] == "discard":
                    discards[event["player"]].append(event["card_id"])
    assert discards[0] and None not in discards[0]
    assert discards[1] and set(discards[1]) == {None}


def test_agents_endpoint_lists_the_ai_types():
    client = app.test_client()
    names = client.get("/api/agents").get_json()["agents"]
    assert names == ["rust", "random"]


def test_spectator_can_pick_both_players():
    client = app.test_client()
    settings = {"mode": "ai_vs_ai", "players": ["rust", "random"], "limits": both(seconds=0.05)}
    data = client.post("/api/games", json=settings).get_json()
    assert data["agents"] == ["rust", "random"]
    result = client.post(f"/api/games/{data['game_id']}/step").get_json()
    assert len(result["events"]) >= 1


def test_unknown_ai_is_rejected():
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "human_vs_ai", "opponent": "skynet"})
    assert response.status_code == 400


def test_bad_thinking_time_is_rejected():
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "human_vs_ai", "opponent": "rust", "limits": both(seconds=-1)})
    assert response.status_code == 400
    assert "Thinking time" in response.get_json()["error"]


def test_ai_can_be_chosen_to_go_first():
    client = app.test_client()
    data = client.post("/api/games", json={"mode": "human_vs_ai", "first_player": 1}).get_json()
    assert data["events"][0]["player"] == 1
    assert data["state"]["turn"] == 2
    assert data["state"]["players"][1]["max_mana"] == 4


def test_spectator_can_choose_player_two_to_go_first():
    client = app.test_client()
    data = client.post("/api/games", json={"mode": "ai_vs_ai", "first_player": 1}).get_json()
    assert data["state"]["current_player"] == 1


def test_bad_first_player_is_rejected():
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "ai_vs_ai", "first_player": 2})
    assert response.status_code == 400


def test_bad_cores_setting_is_rejected():
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "ai_vs_ai", "workers": 0})
    assert response.status_code == 400


def test_first_player_is_random_and_gets_three_mana():
    client = app.test_client()
    firsts = set()
    for i in range(20):
        state = client.post("/api/games", json={"mode": "ai_vs_ai"}).get_json()["state"]
        first = state["current_player"]
        firsts.add(first)
        assert state["players"][first]["max_mana"] == 3
        assert state["players"][1 - first]["max_mana"] == 4
    assert firsts == {0, 1}


@pytest.mark.parametrize("opponent", ["rust", "random"])
def test_whole_games_against_the_ai(opponent):
    """Play random legal moves to the end. The last event always has to match the final board."""
    client = app.test_client()
    settings = {"mode": "human_vs_ai", "opponent": opponent, "limits": both(seconds=0.01),
                "decks": ["swarm", "swarm"]}
    rng = random.Random(1)
    for i in range(5):
        data = client.post("/api/games", json=settings).get_json()
        assert data["agents"] == [None, opponent]
        while data["state"]["winner"] is None:
            action = rng.choice(data["state"]["legal_actions"])
            response = client.post(f"/api/games/{data['game_id']}/action", json=action)
            assert response.status_code == 200
            data = response.get_json()
            last = data["events"][-1]
            assert last["board"] == data["state"]["board"]
            assert last["frontlines"] == data["state"]["frontlines"]
            assert last["base_health"] == [player["base_health"] for player in data["state"]["players"]]
            assert "hand" not in data["state"]["players"][1]
        winners = [event["player"] for event in data["events"] if event["kind"] == "game_over"]
        assert winners == [data["state"]["winner"]]
        assert data["state"]["legal_actions"] == []


def test_looking_at_a_game_does_not_change_it():
    client, data = start("human_vs_ai")
    looked = client.get(f"/api/games/{data['game_id']}").get_json()
    assert looked["state"] == data["state"]
    assert looked["events"] == []


def test_ai_games_do_not_take_moves_from_a_person():
    client, data = start("ai_vs_ai")
    response = client.post(f"/api/games/{data['game_id']}/action", json={"kind": "end_turn"})
    assert response.status_code == 400
    assert response.get_json()["error"] == "It's not your turn"


def test_the_ai_gets_the_chosen_settings():
    client = app.test_client()
    settings = {"mode": "ai_vs_ai", "players": ["rust", "rust"], "limits": both(seconds=0.1), "workers": 2}
    setup = games[client.post("/api/games", json=settings).get_json()["game_id"]].game.setup
    for agent in setup["agents"]:
        assert (agent["name"], agent["seconds"], agent["cores"]) == ("rust", 0.1, 2)
        assert (agent["playout"], agent["exploration"], agent["shared_tree"]) == ("smart", 0.35, True)


def test_the_oldest_game_closes_when_there_are_too_many():
    client, data = start("human_vs_ai")
    oldest = games[data["game_id"]]
    for i in range(MAX_GAMES):
        start("human_vs_ai")
    assert len(games) == MAX_GAMES
    assert client.get(f"/api/games/{data['game_id']}").status_code == 404
    assert oldest.game.program.process.wait(timeout=5) != 0


def test_a_missing_build_says_how_to_build_it(monkeypatch, tmp_path):
    monkeypatch.setattr(rust_game, "PROGRAMS", tmp_path)
    response = app.test_client().post("/api/games", json={"mode": "human_vs_ai"})
    assert response.status_code == 500
    assert "cargo build" in response.get_json()["error"]


@pytest.fixture
def my_deck(monkeypatch, tmp_path):
    """Writes a deck called mine, filled up to 12 cards with Gifted Recruits."""
    (tmp_path / "decks").mkdir()
    monkeypatch.setattr(rust_game, "DATA_FOLDER", tmp_path)
    monkeypatch.setattr(server, "deck_names", lambda: ["mine"])

    def write(cards, size=12):
        cards = cards + ["gifted_recruits"] * (size - len(cards))
        (tmp_path / "decks" / "mine.json").write_text(json.dumps({"name": "Mine", "cards": cards}))

    return write


def start_mine(**settings):
    return app.test_client().post("/api/games", json={"mode": "ai_vs_ai", "decks": ["mine", "mine"], **settings})


def test_cards_use_the_level_from_the_page_unless_the_deck_says_otherwise(my_deck):
    my_deck(["doppelbocks:3"])
    cards = start_mine(card_level=2).get_json()["state"]["cards"]
    # Doppelbocks spawns a Satyr token, which doesn't have a level
    assert set(cards) == {"doppelbocks:3", "gifted_recruits:2", "token_satyrs"}
    assert cards["gifted_recruits:2"]["strength"] == 2
    assert (cards["gifted_recruits:2"]["level"], cards["doppelbocks:3"]["level"]) == (2, 3)


def test_cards_are_level_five_unless_told_otherwise(my_deck):
    my_deck([])
    assert set(start_mine().get_json()["state"]["cards"]) == {"gifted_recruits:5"}


def test_the_starter_deck_is_always_level_one():
    assert all(card_id.endswith(":1") for card_id in load_deck("starter", 4))


def test_base_health_is_for_both_players():
    client = app.test_client()
    state = client.post("/api/games", json={"mode": "ai_vs_ai", "base_health": 7}).get_json()["state"]
    assert [player["base_health"] for player in state["players"]] == [7, 7]
    assert state["max_base_health"] == 7
    assert client.post("/api/games", json={"mode": "ai_vs_ai"}).get_json()["state"]["max_base_health"] == 20


@pytest.mark.parametrize("settings", [{"card_level": 0}, {"card_level": 6}, {"card_level": "x"}, {"base_health": 0},
                                      {"base_health": 101}, {"base_health": 2.5}])
def test_bad_levels_and_base_health_are_rejected(settings):
    response = app.test_client().post("/api/games", json={"mode": "ai_vs_ai", **settings})
    assert response.status_code == 400


@pytest.mark.parametrize("cards, size, problem", [
    (["made_up"], 12, "unknown card: made_up"),
    (["token_satyrs"], 12, "unknown card: token_satyrs"),
    (["doppelbocks:6"], 12, "level from 1 to 5 for doppelbocks, not 6"),
    (["doppelbocks:"], 12, "level from 1 to 5"),
    (["broodmother_qordia"], 12, "isn't in the Rust engine yet"),
    ([], 11, "has 11 cards, but it needs 12"),
])
def test_a_broken_deck_file_says_what_is_wrong(my_deck, cards, size, problem):
    my_deck(cards, size)
    response = start_mine()
    assert response.status_code == 400
    assert problem in response.get_json()["error"]


def searches(events):
    return [event["search"] for event in events if "search" in event]


def test_the_ai_stops_after_the_chosen_iterations():
    client = app.test_client()
    settings = {"mode": "ai_vs_ai", "players": ["rust", "rust"], "limits": both(iterations=700), "workers": 2}
    game_id = client.post("/api/games", json=settings).get_json()["game_id"]
    counts = []
    for i in range(12):
        events = client.post(f"/api/games/{game_id}/step").get_json()["events"]
        # The numbers go with the move itself, not with anything it caused
        assert events[0]["kind"] in ["place", "cast", "cycle", "end_turn"]
        assert "search" in events[0]
        counts += [search["iterations"] for search in searches(events)]
    assert len(counts) == 12
    # 0 is for moves that didn't need a search
    assert set(counts) <= {0, 700}
    assert 700 in counts


def test_a_thinking_time_shows_how_many_iterations_fit():
    client = app.test_client()
    settings = {"mode": "ai_vs_ai", "players": ["rust", "random"], "limits": both(seconds=0.05), "first_player": 0}
    game_id = client.post("/api/games", json=settings).get_json()["game_id"]
    search = client.post(f"/api/games/{game_id}/step").get_json()["events"][0]["search"]
    assert search["iterations"] > 100
    assert 0.05 <= search["seconds"] < 1


def test_every_ai_move_against_a_person_says_how_long_it_thought():
    client = app.test_client()
    settings = {"mode": "human_vs_ai", "opponent": "rust", "limits": both(iterations=50), "first_player": 0}
    game_id = client.post("/api/games", json=settings).get_json()["game_id"]
    events = client.post(f"/api/games/{game_id}/action", json={"kind": "end_turn"}).get_json()["events"]
    for event in events:
        is_ai_move = event["kind"] in ["place", "cast", "cycle", "end_turn"] and event["player"] == 1
        assert ("search" in event) == is_ai_move
    assert len(searches(events)) >= 1


def test_the_random_ai_does_not_think():
    client, data = start("ai_vs_ai")
    events = client.post(f"/api/games/{data['game_id']}/step").get_json()["events"]
    assert searches(events) == []


@pytest.mark.parametrize("iterations", [0, -5, 1.5, "many", 40_000_001])
def test_bad_iterations_are_rejected(iterations):
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "human_vs_ai", "limits": both(iterations=iterations)})
    assert response.status_code == 400
    assert "Iterations must be" in response.get_json()["error"]


def test_each_ai_can_have_its_own_limit():
    client = app.test_client()
    settings = {"mode": "ai_vs_ai", "players": ["rust", "rust"], "limits": [{"seconds": 0.02}, {"iterations": 60}],
                "decks": ["swarm", "swarm"]}
    game_id = client.post("/api/games", json=settings).get_json()["game_id"]
    counts = [set(), set()]
    for i in range(30):
        for event in client.post(f"/api/games/{game_id}/step").get_json()["events"]:
            if "search" in event:
                counts[event["player"]].add(event["search"]["iterations"])
    assert max(counts[0]) > 60
    assert counts[1] <= {0, 60}
    assert 60 in counts[1]


@pytest.mark.parametrize("limits", [
    [{"seconds": 1}],
    [None, {"seconds": 1}],
    [{"seconds": 1}, {"seconds": 1, "iterations": 5}],
    [{"seconds": 1}, {}],
    {"seconds": 1},
])
def test_each_ai_needs_exactly_one_limit(limits):
    client = app.test_client()
    response = client.post("/api/games", json={"mode": "ai_vs_ai", "players": ["rust", "rust"], "limits": limits})
    assert response.status_code == 400


def test_stopping_a_game_closes_its_program_even_while_the_ai_thinks():
    client = app.test_client()
    settings = {"mode": "ai_vs_ai", "players": ["rust", "rust"], "limits": both(seconds=30),
                "decks": ["swarm", "swarm"]}
    game_id = client.post("/api/games", json=settings).get_json()["game_id"]
    program = games[game_id].game.program.process
    with ThreadPoolExecutor() as pool:
        thinking = pool.submit(app.test_client().post, f"/api/games/{game_id}/step")
        time.sleep(0.3)
        assert not thinking.done()
        start_time = time.perf_counter()
        assert client.post(f"/api/games/{game_id}/stop").status_code == 200
        assert thinking.result(timeout=5).status_code == 500
        assert time.perf_counter() - start_time < 2
    assert program.poll() is not None
    assert client.get(f"/api/games/{game_id}").status_code == 404
    assert client.post(f"/api/games/{game_id}/stop").status_code == 404
