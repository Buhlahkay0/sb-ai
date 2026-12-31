import cv2
import pytest

import real_game.board
from real_game.board import CLOSE_TRIES, COLS, ROWS, close_card, is_dimmed, looks_empty, read_board, tile_spot
from real_game.mouse import HOME
from real_game.opened_card import OpenedCard
from tests.test_real_game_screens import load, needs_screenshots

EMPTY_BOARD = "05_my_turn_first"

# The tiles that have a unit on them
UNITS = {
    "05_my_turn_first": [],
    "06_my_turn_card_played": [(2, 1)],
    "08_my_turn_sidebar_open": [(0, 0), (1, 1), (1, 3)],
    "25_ironclad_match": [],
    "26_match_start": [],
    "27_ironclad_enemy": [(0, 0)],
    "28_enemy_base_9": [(0, 2)],
    "31_after_card_played": [(0, 3), (1, 0), (1, 2), (2, 1)],
    "37_one_card_in_hand": [(1, 2), (2, 2), (3, 1), (3, 2), (4, 1), (4, 2)],
    "38_enemy_base_4": [(0, 1), (0, 2), (1, 3), (2, 3), (3, 3), (4, 1)],
    "39_ten_mana": [(1, 1), (2, 3), (3, 1), (3, 3)],
    "40_structure_on_board": [(1, 0), (1, 2), (1, 3)],
}


def draw_unit(picture, spot):
    """Copy a unit from another screenshot onto a tile."""
    x, y = tile_spot(1, 1)
    unit = load("08_my_turn_sidebar_open")[y - 30 : y + 30, x - 35 : x + 35]
    picture[spot[1] - 30 : spot[1] + 30, spot[0] - 35 : spot[0] + 35] = unit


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
        if self.showing == EMPTY_BOARD:
            for spot in self.cards:
                draw_unit(picture, spot)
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
@pytest.mark.parametrize("name", UNITS)
@pytest.mark.parametrize("size", [(1920, 1080), (2560, 1440)])
def test_units_are_the_only_tiles_that_do_not_look_empty(name, size):
    picture = cv2.resize(load(name), size, interpolation=cv2.INTER_AREA)
    found = [(row, col) for row in range(ROWS) for col in range(COLS) if not looks_empty(picture, row, col)]
    assert found == UNITS[name]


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
    # Opening and closing each of the three cards, and none of the empty tiles
    assert len(game.clicks) == 3 + 3
    assert game.clicks.count(HOME) == 3


@needs_screenshots
def test_a_card_we_cannot_read_is_not_an_empty_tile():
    game = PretendGame({(1, 1): "15_unit_card_open"})
    game.hide_border = True
    assert read_board(game, game) == {(1, 1): OpenedCard(None, None, None, None, [])}


@needs_screenshots
def test_an_empty_board():
    game = PretendGame({})
    assert read_board(game, game) == {}
    assert game.clicks == []


@needs_screenshots
def test_a_card_that_never_closes_stops_the_bot():
    game = PretendGame({}, closes=False)
    game.showing = "15_unit_card_open"
    with pytest.raises(RuntimeError):
        close_card(game, game)
    assert len(game.clicks) == CLOSE_TRIES
