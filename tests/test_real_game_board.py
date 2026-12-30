import pytest

import real_game.board
from real_game.board import CLOSE_TRIES, close_card, is_dimmed, read_board, tile_spot
from real_game.mouse import HOME
from real_game.opened_card import OpenedCard
from tests.test_real_game_screens import load, needs_screenshots

EMPTY_BOARD = "05_my_turn_first"


class PretendGame:
    """A camera and a mouse in one. Clicking a tile with a card on it opens that card."""

    def __init__(self, cards, closes=True):
        self.cards = {tile_spot(row, col): name for (row, col), name in cards.items()}
        self.closes = closes
        self.hide_border = False
        self.showing = EMPTY_BOARD
        self.clicks = []

    def look(self):
        picture = load(self.showing)
        if self.hide_border:
            # Cover the left side of the border, which is how we tell whose card it is
            picture[:, 785:797] = 0
        return picture

    def click(self, spot):
        self.clicks.append(spot)
        if self.showing == EMPTY_BOARD:
            self.showing = self.cards.get(spot, EMPTY_BOARD)
        elif self.closes:
            # While a card is open, clicking only closes it
            self.showing = EMPTY_BOARD


@pytest.fixture(autouse=True)
def no_waiting(monkeypatch):
    monkeypatch.setattr(real_game.board, "CARD_SECONDS", 0)


def test_tiles_are_in_the_right_place():
    assert tile_spot(0, 0) == (814, 290)
    assert tile_spot(4, 3) == (1105, 631)


@needs_screenshots
def test_only_an_open_card_dims_the_screen():
    assert is_dimmed(load("15_unit_card_open"))
    assert is_dimmed(load("10_sidebar_card_enemy"))
    assert not is_dimmed(load("05_my_turn_first"))
    # End Turn is green here
    assert not is_dimmed(load("06_my_turn_card_played"))


@needs_screenshots
def test_read_board():
    game = PretendGame({(0, 1): "15_unit_card_open", (2, 2): "23_structure_card_open", (4, 3): "21_card_frozen"})
    board = read_board(game, game)
    assert {tile: card.card for tile, card in board.items()} == {
        (0, 1): "copperskin_ranger",
        (2, 2): "the_hearth",
        (4, 3): "iceflakes",
    }
    # Every tile once, plus closing each of the three cards
    assert len(game.clicks) == 20 + 3
    assert game.clicks.count(HOME) == 3


@needs_screenshots
def test_a_card_we_cannot_read_is_not_an_empty_tile():
    game = PretendGame({(1, 1): "15_unit_card_open"})
    game.hide_border = True
    assert read_board(game, game) == {(1, 1): OpenedCard(None, None, None, [])}


@needs_screenshots
def test_an_empty_board():
    game = PretendGame({})
    assert read_board(game, game) == {}


@needs_screenshots
def test_a_card_that_never_closes_stops_the_bot():
    game = PretendGame({}, closes=False)
    game.showing = "15_unit_card_open"
    with pytest.raises(RuntimeError):
        close_card(game, game)
    assert len(game.clicks) == CLOSE_TRIES
