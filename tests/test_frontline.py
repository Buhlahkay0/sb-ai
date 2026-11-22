from engine.actions import Action
from engine.cards import Card
from engine.frontline import frontline, placement_tiles
from engine.rules import apply_action
from engine.state import GameState, Unit


def make_state(hand):
    cards = {"walker": Card("walker", "Walker", "unit", 1, 2, 1)}
    state = GameState(seed=1, cards=cards)
    state.players[0].hand = hand
    state.record_events = True
    return state


def test_front_line_holds_after_our_last_forward_unit_dies():
    state = make_state(["walker"])
    state.board.place(2, 0, Unit(0, "walker", 1, 1))
    state.board.place(1, 0, Unit(1, "walker", 5, 2))

    # Start of our turn: our 1 walks into their 5 and dies
    state.current_player = 1
    apply_action(state, Action("end_turn"))
    assert state.board.get(2, 0) is None
    assert frontline(state, 0) == 2
    assert (2, 3) in placement_tiles(state, 0)


def test_front_line_falls_back_once_the_turn_ends():
    state = make_state([])
    state.board.place(2, 0, Unit(0, "walker", 1, 1))
    state.board.place(1, 0, Unit(1, "walker", 5, 2))
    state.current_player = 1
    apply_action(state, Action("end_turn"))
    assert frontline(state, 0) == 2

    apply_action(state, Action("end_turn"))
    assert frontline(state, 0) == 4


def test_opponent_front_line_falls_back_right_away_on_our_turn():
    state = make_state(["walker"])
    state.board.place(3, 1, Unit(1, "walker", 1, 2))
    assert frontline(state, 1) == 3

    # Our walker attacks their only unit during our turn and wins
    apply_action(state, Action("play", "walker", 4, 1))
    assert state.board.get(3, 1).owner == 0
    assert frontline(state, 1) == 0


def test_events_carry_front_lines():
    state = make_state(["walker"])
    events = apply_action(state, Action("play", "walker", 4, 0))
    assert events[0]["frontlines"] == [4, 0]
    assert events[-1]["frontlines"] == [3, 0]
