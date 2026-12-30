import pytest

import real_game.moves
import real_game.ready
from real_game.board import tile_spot
from real_game.moves import DECK, END_TURN, cycle_card, end_turn, find_card, parse_args, play_card
from tests.test_real_game_screens import load, needs_screenshots

THREE_CARDS, TWO_CARDS = "28_enemy_base_9", "29_two_cards_in_hand"
MY_TURN, ENEMY_TURN = "05_my_turn_first", "07_enemy_turn"


class PretendGame:
    """A camera and a mouse in one. Every click or drag switches to the next screenshot in the list."""

    def __init__(self, *screens):
        self.screens = list(screens)
        self.moves = []

    def look(self):
        return load(self.screens[0])

    def do(self, move):
        self.moves.append(move)
        if len(self.screens) > 1:
            self.screens.pop(0)

    def click(self, spot):
        self.do(spot)

    def drag(self, start, end):
        self.do((start, end))


@pytest.fixture(autouse=True)
def no_waiting(monkeypatch):
    monkeypatch.setattr(real_game.ready, "SECONDS_BEFORE_LOOKING", 0)
    monkeypatch.setattr(real_game.moves, "END_TURN_SECONDS", 0.5)


@needs_screenshots
def test_cards_are_found_wherever_they_are():
    # Vindicators is the first card in both of these hands
    assert find_card(load(THREE_CARDS), "vindicators") == (914, 950)
    assert find_card(load(TWO_CARDS), "vindicators") == (977, 950)
    with pytest.raises(ValueError):
        find_card(load(TWO_CARDS), "doppelbocks")


@needs_screenshots
def test_play_card():
    game = PretendGame(THREE_CARDS, TWO_CARDS)
    assert play_card(game, game, "wild_saberpaws", 4, 1)
    assert game.moves == [((1190, 950), tile_spot(4, 1))]


@needs_screenshots
def test_the_next_move_uses_the_new_spots():
    game = PretendGame(THREE_CARDS, TWO_CARDS, MY_TURN)
    play_card(game, game, "wild_saberpaws", 4, 1)
    assert cycle_card(game, game, "vindicators")
    assert game.moves[1] == ((977, 950), DECK)


@needs_screenshots
def test_a_move_that_does_nothing():
    game = PretendGame(THREE_CARDS)
    assert not play_card(game, game, "vindicators", 0, 0)


@needs_screenshots
def test_end_turn():
    game = PretendGame(MY_TURN, ENEMY_TURN)
    assert end_turn(game, game)
    assert game.moves == [END_TURN]
    game = PretendGame(MY_TURN)
    assert not end_turn(game, game)


def test_parse_args():
    args = parse_args(["play", "doppelbocks", "4", "1"])
    assert (args.move, args.card, args.row, args.col) == ("play", "doppelbocks", 4, 1)
    for arguments in [[], ["play", "doppelbocks"], ["play", "doppelbocks", "5", "0"], ["cycle"]]:
        with pytest.raises(SystemExit):
            parse_args(arguments)
