import pytest

import real_game.board
from agents.rust_game import load_deck
from engine.draw import next_weight
from real_game.opened_card import OpenedCard
from real_game.position import CannotRead, MatchMemory, Table, board_card_id, can_use, make_position, stand_in
from real_game.think import Move, Thinker, read_table
from tests.test_real_game_board import PretendGame
from tests.test_real_game_screens import needs_screenshots
from tests.test_rust_agent import build_the_agent, needs_rust  # noqa: F401


def memory_with(enemy_cards=(), enemy_levels=None):
    memory = MatchMemory(load_deck("swarm", 3), "Winter", guess_level=2)
    memory.enemy_history.enemy_cards = list(enemy_cards)
    memory.enemy_history.enemy_levels = enemy_levels or {}
    memory.start_turn(5)
    return memory


def table_with(board=None, **changes):
    memory = memory_with()
    hand = [card_id.split(":")[0] for card_id in memory.my_deck[:4]]
    settings = {"my_mana": 5, "enemy_mana": 6, "my_base": 10, "enemy_base": 10, "hand": hand, "board": board or {}}
    return Table(**{**settings, **changes})


def test_unfinished_cards_get_a_stand_in():
    assert not can_use("northsea_dogs")
    assert stand_in("northsea_dogs") == "token_pirates"
    # The first type that has a token
    assert stand_in("laurus_king_in_exile") == "token_felines"
    assert stand_in("temple_of_time") == "fort_of_ebonrock:1"
    assert stand_in(None) == "token_knights"


def test_cards_on_the_board_keep_their_level():
    assert board_card_id(OpenedCard("enemy", "doppelbocks", 4, 3, []), guess_level=2) == "doppelbocks:4"
    assert board_card_id(OpenedCard("enemy", "doppelbocks", None, 3, []), guess_level=2) == "doppelbocks:2"
    assert board_card_id(OpenedCard("enemy", "token_satyrs", None, 1, []), guess_level=2) == "token_satyrs"


def test_the_board():
    board = {
        (3, 1): OpenedCard("my", "doppelbocks", 3, 2, ["vitalized"]),
        (0, 2): OpenedCard("enemy", "northsea_dogs", 1, 7, ["poisoned", "frozen"]),
    }
    position = make_position(table_with(board), memory_with())
    enemy, mine = position["units"]
    assert (enemy["owner"], enemy["card_id"], enemy["strength"]) == (1, "token_pirates", 7)
    assert enemy["poisoned"] and enemy["frozen"] and not enemy["vitalized"]
    assert (mine["owner"], mine["row"], mine["col"], mine["vitalized"]) == (0, 3, 1, True)


def test_the_front_line_does_not_fall_back_until_the_next_turn():
    memory = memory_with()
    unit = OpenedCard("my", "doppelbocks", 3, 2, [])
    assert make_position(table_with({(2, 0): unit}), memory)["frontline_mark"] == 2
    assert make_position(table_with({(4, 0): unit}), memory)["frontline_mark"] == 2
    memory.start_turn(6)
    assert make_position(table_with({(4, 0): unit}), memory)["frontline_mark"] == 4


def test_our_deck():
    memory = memory_with()
    first, second = memory.my_deck[4], memory.my_deck[5]
    memory.remember_move("play", first.split(":")[0])
    memory.remember_move("cycle", second.split(":")[0])
    me = make_position(table_with(my_mana=2), memory)["players"][0]
    assert me["cycled_this_turn"]
    assert (me["mana"], me["max_mana"]) == (2, 5)
    assert me["hand"] == memory.my_deck[:4]
    weights = dict(me["deck"])
    assert len(weights) == 8
    assert (weights[first], weights[second]) == (next_weight(1.0), 1.0)


def test_enemy_cards_keep_the_level_we_saw():
    memory = memory_with(["icicle_burst", "northsea_dogs", None, "gifted_recruits"], {"icicle_burst": 4})
    enemy = make_position(table_with(), memory)["players"][1]
    # Northsea Dogs isn't finished, so the AI doesn't hear about it
    assert [move["card_id"] for move in enemy["history"]] == ["icicle_burst:4", "gifted_recruits:2"]
    assert len(enemy["deck_list"]) == 12


@pytest.mark.parametrize(
    "changes",
    [{"enemy_base": None}, {"hand": ["doppelbocks", None]}, {"hand": ["icicle_burst"]},
     {"board": {(1, 1): OpenedCard(None, None, None, None, [])}},
     {"board": {(1, 1): OpenedCard("my", "doppelbocks", 3, 2, ["unknown"])}}],
)
def test_it_says_when_something_could_not_be_read(changes):
    with pytest.raises(CannotRead):
        make_position(table_with(**changes), memory_with())


@needs_screenshots
def test_read_table(monkeypatch):
    monkeypatch.setattr(real_game.board, "CARD_SECONDS", 0)
    game = PretendGame({(0, 1): "15_unit_card_open"})
    table = read_table(game, game)
    assert (table.my_mana, table.enemy_mana, table.my_base, table.enemy_base) == (3, 4, 10, 10)
    assert table.hand == ["doppelbocks", "head_start", "shady_ghoul", "first_mutineer"]
    assert table.board == {(0, 1): OpenedCard("enemy", "copperskin_ranger", 2, 8, ["vitalized"])}


@pytest.fixture
def thinker():
    thinker = Thinker(seconds=None, cores=1, iterations=300)
    yield thinker
    thinker.stop()


@needs_rust
def test_the_ai_takes_a_win(thinker):
    # Shady Ghoul moves 2, so it only reaches the enemy's base from the front line on row 1
    board = {(1, 0): OpenedCard("my", "doppelbocks", 3, 2, [])}
    table = table_with(board, enemy_base=1, hand=["doppelbocks", "shady_ghoul"])
    move = thinker.choose_move(make_position(table, memory_with()))
    assert (move.kind, move.card, move.row) == ("play", "shady_ghoul", 1)


@needs_rust
def test_the_ai_ends_the_turn_when_there_is_nothing_else(thinker):
    memory = memory_with()
    memory.cycled = True
    assert thinker.choose_move(make_position(table_with(my_mana=0), memory)) == Move("end_turn")


@needs_rust
def test_the_ai_plays_new_rush(thinker):
    memory = MatchMemory(load_deck("new_rush", 1), "Winter", guess_level=2)
    memory.start_turn(5)
    for kind, card in [("play", "first_mutineer"), ("discard", "vindicators"), ("cycle", "restless_goats")]:
        memory.remember_move(kind, card)
    table = table_with(hand=["first_mutineer", "doppelbocks", "head_start"])
    assert isinstance(thinker.choose_move(make_position(table, memory)), Move)


@needs_rust
def test_the_ai_sees_status_effects(thinker):
    def votes(effects):
        board = {(1, 0): OpenedCard("my", "doppelbocks", 3, 4, effects), (0, 3): OpenedCard("enemy", None, None, 5, [])}
        return thinker.ask(make_position(table_with(board), memory_with()), seed=1)["votes"]

    assert votes([]) == votes([])
    for effect in ["frozen", "confused", "poisoned"]:
        assert votes([effect]) != votes([])
