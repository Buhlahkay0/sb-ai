import cv2
import pytest

from real_game.opened_card import EFFECT_LEFT, EFFECT_TOP, SYMBOLS, OpenedCard, read_opened_card
from tests.test_real_game_screens import EXPECTED, load, needs_screenshots

OPENED_CARDS = {
    "09_sidebar_card_mine": OpenedCard("my", "shady_ghoul", 1, []),
    "10_sidebar_card_enemy": OpenedCard("enemy", "summon_militia", None, []),
    "15_unit_card_open": OpenedCard("enemy", "copperskin_ranger", 8, ["vitalized"]),
    "19_card_disabled": OpenedCard("my", "erratic_neglects", 3, ["disabled"]),
    "20_card_disabled_vitalized": OpenedCard("my", "erratic_neglects", 11, ["disabled", "vitalized"]),
    "21_card_frozen": OpenedCard("my", "iceflakes", 4, ["frozen"]),
    "22_card_confused": OpenedCard("my", "iceflakes", 4, ["confused"]),
    "23_structure_card_open": OpenedCard("my", "the_hearth", 4, []),
    "24_token_card_open": OpenedCard("enemy", "token_satyrs", 1, []),
}


@needs_screenshots
@pytest.mark.parametrize("name", EXPECTED)
def test_opened_cards_are_read(name):
    assert read_opened_card(load(name)) == OPENED_CARDS.get(name)


@needs_screenshots
@pytest.mark.parametrize("size", [(1280, 720), (2560, 1440)])
def test_other_screen_sizes_work(size):
    for name, card in OPENED_CARDS.items():
        assert read_opened_card(cv2.resize(load(name), size, interpolation=cv2.INTER_AREA)) == card, name


@needs_screenshots
def test_a_new_symbol_is_unknown():
    picture = load("20_card_disabled_vitalized")
    height, width = SYMBOLS["disabled"].shape[:2]
    symbol = picture[EFFECT_TOP : EFFECT_TOP + height, EFFECT_LEFT : EFFECT_LEFT + width]
    symbol[:] = symbol[::-1].copy()
    assert read_opened_card(picture).effects == ["unknown", "vitalized"]
