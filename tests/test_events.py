from agents.random_agent import RandomAgent
from engine.actions import Action
from engine.cards import Card
from engine.draw import DeckCard
from engine.rules import apply_action, end_turn
from engine.setup import new_game
from engine.state import BASE_HEALTH, GameState, Unit


def make_state(hand):
    cards = {
        "still": Card("still", "Still", "unit", 1, 5, 0),
        "walker": Card("walker", "Walker", "unit", 1, 5, 1),
    }
    state = GameState(seed=1, cards=cards)
    state.players[0].hand = hand
    state.record_events = True
    return state


def add_unit(state, row, col, owner, strength, unit_id):
    state.cards["test"] = Card("test", "Test", "unit", 1, 1, 1)
    unit = Unit(owner, "test", strength, unit_id)
    state.board.place(row, col, unit)
    return unit


def kinds(events):
    result = []
    for event in events:
        result.append(event["kind"])
    return result


def test_events_are_off_by_default():
    state = GameState(seed=1)
    state.players[0].hand = []
    assert state.record_events is False
    assert apply_action(state, Action("end_turn")) == []


def test_playing_a_unit_records_place_then_move():
    state = make_state(["walker"])
    events = apply_action(state, Action("play", "walker", 4, 1))
    assert kinds(events) == ["place", "move"]
    assert events[0]["at"] == [4, 1]
    assert events[1]["from"] == [4, 1]
    assert events[1]["to"] == [3, 1]


def test_units_get_new_ids_that_follow_them():
    state = make_state(["still", "walker"])
    first = apply_action(state, Action("play", "still", 4, 0))
    second = apply_action(state, Action("play", "walker", 4, 1))
    assert first[0]["unit"] == 1
    assert second[0]["unit"] == 2
    assert second[1]["unit"] == 2


def test_snapshot_shows_the_board_after_each_event():
    state = make_state(["walker"])
    events = apply_action(state, Action("play", "walker", 4, 1))
    assert events[0]["board"][4][1]["card_id"] == "walker"
    assert events[1]["board"][4][1] is None
    assert events[1]["board"][3][1]["id"] == 1


def test_winning_attack_records_attack_death_then_move():
    state = make_state(["walker"])
    add_unit(state, 3, 0, owner=1, strength=2, unit_id=50)
    events = apply_action(state, Action("play", "walker", 4, 0))
    assert kinds(events) == ["place", "attack", "die", "move"]

    attack = events[1]
    assert attack["target"] == 50
    assert attack["damage"] == 2
    assert attack["board"][3][0]["strength"] == 0
    assert attack["board"][4][0]["strength"] == 3
    assert events[2]["unit"] == 50


def test_tie_kills_the_defender_first():
    state = make_state(["walker"])
    add_unit(state, 3, 0, owner=1, strength=5, unit_id=50)
    events = apply_action(state, Action("play", "walker", 4, 0))
    assert kinds(events) == ["place", "attack", "die", "die"]
    assert events[2]["unit"] == 50
    assert events[3]["unit"] == 1


def test_base_hit_records_damage_then_death():
    state = make_state([])
    add_unit(state, 0, 2, owner=0, strength=3, unit_id=7)
    state.current_player = 1
    events = apply_action(state, Action("end_turn"))
    assert kinds(events) == ["end_turn", "turn_start", "base_hit", "die"]
    assert events[2]["target_player"] == 1
    assert events[2]["damage"] == 3
    assert events[2]["base_health"][1] == BASE_HEALTH - 3


def test_destroying_the_base_records_game_over():
    state = make_state([])
    state.players[1].base_health = 2
    add_unit(state, 0, 2, owner=0, strength=3, unit_id=7)
    state.current_player = 1
    events = apply_action(state, Action("end_turn"))
    assert kinds(events)[-1] == "game_over"
    assert events[-1]["player"] == 0


def test_cycle_is_recorded():
    state = make_state(["still"])
    state.players[0].deck = [DeckCard("walker", 1)]
    events = apply_action(state, Action("cycle", "still"))
    assert kinds(events) == ["cycle"]
    assert events[0]["card_id"] == "still"


def test_each_action_starts_with_a_fresh_event_list():
    state = make_state(["still", "walker"])
    apply_action(state, Action("play", "still", 4, 0))
    events = apply_action(state, Action("play", "walker", 4, 1))
    assert events[0]["card_id"] == "walker"


def test_recording_events_does_not_change_the_game():
    quiet = new_game(11, "test")
    loud = new_game(11, "test")
    loud.record_events = True
    quiet_agent = RandomAgent(11)
    loud_agent = RandomAgent(11)

    while quiet.winner is None:
        apply_action(quiet, quiet_agent.choose_action(quiet))
        apply_action(loud, loud_agent.choose_action(loud))

    assert loud.winner == quiet.winner
    assert loud.turn == quiet.turn
    assert loud.board.snapshot() == quiet.board.snapshot()
