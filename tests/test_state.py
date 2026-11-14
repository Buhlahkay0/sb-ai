import pytest

from engine.render import render
from engine.state import BASE_HEALTH, COLS, ROWS, GameState, Unit


def test_new_game_starts_with_empty_board():
    state = GameState(seed=1)
    assert state.board.units() == []
    assert state.players[0].base_health == BASE_HEALTH
    assert state.players[1].base_health == BASE_HEALTH
    assert state.current_player == 0
    assert state.turn == 1


def test_place_and_remove_unit():
    state = GameState(seed=1)
    unit = Unit(owner=0, card_id="test", strength=3)
    state.board.place(4, 1, unit)
    assert state.board.get(4, 1) is unit
    assert state.board.units() == [(4, 1, unit)]
    assert state.board.remove(4, 1) is unit
    assert state.board.get(4, 1) is None


def test_cannot_place_on_occupied_tile():
    state = GameState(seed=1)
    state.board.place(2, 2, Unit(owner=0, card_id="test", strength=1))
    with pytest.raises(ValueError):
        state.board.place(2, 2, Unit(owner=1, card_id="test", strength=1))


def test_off_board_tiles_raise():
    state = GameState(seed=1)
    with pytest.raises(IndexError):
        state.board.get(-1, 0)
    with pytest.raises(IndexError):
        state.board.get(0, -1)
    with pytest.raises(IndexError):
        state.board.get(ROWS, 0)
    with pytest.raises(IndexError):
        state.board.get(0, COLS)


def test_clone_is_independent():
    state = GameState(seed=1)
    copy = state.clone()
    copy.board.place(0, 0, Unit(owner=1, card_id="test", strength=2))
    copy.players[0].hand.append("test")
    copy.players[1].base_health -= 5

    assert state.board.get(0, 0) is None
    assert state.players[0].hand == []
    assert state.players[1].base_health == BASE_HEALTH


def test_clone_copies_random_generator_state():
    state = GameState(seed=1)
    copy = state.clone()
    assert copy.rng.random() == state.rng.random()


def test_render_shows_board_and_units():
    state = GameState(seed=1)
    state.board.place(4, 1, Unit(owner=0, card_id="test", strength=5))
    state.board.place(0, 3, Unit(owner=1, card_id="test", strength=12))
    text = render(state)
    assert "P1:5" in text
    assert "P2:12" in text
    assert len(text.splitlines()) == ROWS + 4
