import cv2
import pytest

from real_game.hand import read_hand
from tests.test_real_game_screens import load, needs_screenshots

HANDS = {
    "01_main_menu": [],
    "05_my_turn_first": ["doppelbocks", "head_start", "shady_ghoul", "first_mutineer"],
    "06_my_turn_card_played": ["doppelbocks", "head_start", "first_mutineer"],
    "08_my_turn_sidebar_open": ["doppelbocks", "head_start", "first_mutineer", "gifted_recruits"],
    "15_unit_card_open": ["shady_ghoul", "sparkly_kitties", "vindicators"],
    "19_card_disabled": ["lost_psyches", "personal_servers", "stoic_protectors", "demotivating_strike"],
    "20_card_disabled_vitalized": ["stoic_protectors", "demotivating_strike", "iceflakes"],
    "21_card_frozen": ["stoic_protectors", "demotivating_strike"],
    "22_card_confused": ["stoic_protectors", "demotivating_strike", "lost_psyches"],
    "23_structure_card_open": ["stoic_protectors", "potion_of_growth", "erratic_neglects"],
    "25_ironclad_match": ["erratic_neglects", "sparkly_kitties", "project_ph03_nix", "confinement"],
    "26_match_start": ["beards_of_crowglyph", "wild_saberpaws", "excited_mousers", "project_ph03_nix"],
    "27_ironclad_enemy": ["vindicators", "first_mutineer", "green_prototypes"],
    "28_enemy_base_9": ["vindicators", "head_start", "wild_saberpaws"],
    "29_two_cards_in_hand": ["vindicators", "shady_ghoul"],
    "31_after_card_played": ["shady_ghoul", "wild_saberpaws", "first_mutineer"],
    "32_after_cycling": ["restless_goats", "sparkly_kitties", "wild_saberpaws", "vindicators"],
    "33_three_cards_after_cycling": ["restless_goats", "sparkly_kitties", "vindicators"],
    "34_two_cards_after_cycling": ["restless_goats", "vindicators"],
    "37_one_card_in_hand": ["copperskin_ranger"],
    "38_enemy_base_4": ["green_prototypes", "toxic_sacrifice", "brood_sages", "sweetcap_kittens"],
    "39_ten_mana": ["acid_greenhorns", "copperskin_ranger", "gifted_recruits", "erratic_neglects"],
    "40_structure_on_board": ["sparkly_kitties"],
}


def names(hand):
    return [card.card for card in hand]


@needs_screenshots
@pytest.mark.parametrize("name", HANDS)
def test_hands(name):
    assert names(read_hand(load(name))) == HANDS[name]


@needs_screenshots
def test_a_bigger_screen_works():
    # The names are too small to read on a 1280x720 screen
    for name, hand in HANDS.items():
        picture = cv2.resize(load(name), (2560, 1440), interpolation=cv2.INTER_AREA)
        assert names(read_hand(picture)) == hand, name


@needs_screenshots
def test_spots_are_where_the_cards_are():
    assert [card.spot[0] for card in read_hand(load("05_my_turn_first"))] == [845, 983, 1121, 1259]
    assert [card.spot[0] for card in read_hand(load("29_two_cards_in_hand"))] == [977, 1127]
    # The cards are further apart after cycling
    assert [card.spot[0] for card in read_hand(load("32_after_cycling"))] == [827, 977, 1127, 1277]


@needs_screenshots
def test_a_name_we_cannot_read_is_none():
    picture = load("05_my_turn_first")
    # Cover the name of the second card
    picture[855:885, 920:1045] = picture[900, 925]
    assert names(read_hand(picture)) == ["doppelbocks", None, "shady_ghoul", "first_mutineer"]
