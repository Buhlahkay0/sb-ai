from pathlib import Path

import cv2
import numpy as np
import pytest

from real_game.screens import LANDMARK_SPOTS, SCREENS, recognize

SCREENSHOTS = Path(__file__).parent.parent / "screenshots"

EXPECTED = {
    "01_main_menu": "main_menu",
    "02_ranked": "ranked",
    "03_searching": "searching",
    "04_versus": None,
    "05_my_turn_first": "my_turn",
    "06_my_turn_card_played": "my_turn",
    "07_enemy_turn": "enemy_turn",
    "08_my_turn_sidebar_open": "my_turn",
    "09_sidebar_card_mine": "my_turn",
    "10_sidebar_card_enemy": "my_turn",
    "11_victory": "victory",
    "12_rank_stars": "after_match",
    "13_fortress_level": "after_match",
    "14_ranked_after_win": "ranked",
    "15_unit_card_open": "my_turn",
    "16_defeat": "defeat",
    "17_friends": "friends",
    "18_cpu_settings": "cpu_settings",
    "19_card_disabled": "my_turn",
    "20_card_disabled_vitalized": "my_turn",
    "21_card_frozen": "my_turn",
    "22_card_confused": "my_turn",
    "23_structure_card_open": "my_turn",
    "24_token_card_open": "my_turn",
    "25_ironclad_match": "my_turn",
    "26_match_start": "my_turn",
    "27_ironclad_enemy": "my_turn",
    "28_enemy_base_9": "my_turn",
    "29_two_cards_in_hand": "my_turn",
    "30_card_being_played": "my_turn",
    "31_after_card_played": "my_turn",
    "35_card_poisoned": "enemy_turn",
    "36_level_4_card": "enemy_turn",
    "37_one_card_in_hand": "my_turn",
    "38_enemy_base_4": "my_turn",
    "39_ten_mana": "my_turn",
    "40_structure_on_board": "my_turn",
    # The button says YOUR TURN for a moment
    "41_enemy_base_8": None,
}

# The screenshots show player names, so they aren't in git
needs_screenshots = pytest.mark.skipif(not SCREENSHOTS.exists(), reason="no screenshots folder")


def load(name):
    return cv2.imread(str(SCREENSHOTS / f"{name}.png"))


@needs_screenshots
@pytest.mark.parametrize("name, screen", EXPECTED.items())
def test_every_screenshot_is_recognized(name, screen):
    assert recognize(load(name)) == screen


@needs_screenshots
@pytest.mark.parametrize("size", [(1280, 720), (2560, 1440)])
def test_other_screen_sizes_work(size):
    for name, screen in EXPECTED.items():
        assert recognize(cv2.resize(load(name), size, interpolation=cv2.INTER_AREA)) == screen, name


def test_a_blank_screen_is_unknown():
    assert recognize(np.zeros((1080, 1920, 3), np.uint8)) is None


def test_screens_only_use_landmarks_that_exist():
    for names in SCREENS.values():
        assert set(names) <= set(LANDMARK_SPOTS)
