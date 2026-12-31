import cv2
import numpy as np
import pytest

from real_game.characters import read_character
from real_game.number_reader import DIGIT_CUTOFF, DIGITS, read_number
from tests.test_real_game_screens import load, needs_screenshots

# My mana, enemy mana, my base, enemy base. An opened card covers my base.
NUMBERS = {
    "05_my_turn_first": (3, 4, 10, 10),
    "06_my_turn_card_played": (0, 4, 10, 10),
    "07_enemy_turn": (4, 3, 10, 10),
    "08_my_turn_sidebar_open": (4, 5, 10, 10),
    "09_sidebar_card_mine": (4, 5, None, 10),
    "10_sidebar_card_enemy": (4, 5, None, 10),
    "15_unit_card_open": (6, 8, None, 10),
    "19_card_disabled": (4, 5, None, 6),
    "20_card_disabled_vitalized": (2, 6, None, 6),
    "21_card_frozen": (0, 6, None, 6),
    "22_card_confused": (5, 8, None, 6),
    "23_structure_card_open": (2, 6, None, 9),
    "24_token_card_open": (2, 6, None, 9),
    "25_ironclad_match": (3, 4, 15, 6),
    "26_match_start": (3, 4, 15, 6),
    "27_ironclad_enemy": (4, 6, 13, 5),
    "28_enemy_base_9": (2, 7, 10, 9),
    "29_two_cards_in_hand": (0, 7, 10, 7),
    "30_card_being_played": (1, 8, 10, 6),
    "31_after_card_played": (1, 8, 10, 5),
    "35_card_poisoned": (4, 0, None, 6),
    "36_level_4_card": (5, 1, None, 6),
    "37_one_card_in_hand": (0, 6, 15, 6),
    "38_enemy_base_4": (9, 10, 15, 4),
    "39_ten_mana": (10, 11, 15, 3),
    "40_structure_on_board": (0, 8, 15, 9),
    "41_enemy_base_8": (11, 12, 13, 8),
}


def read_all(picture):
    return tuple(read_number(picture, name) for name in ("my_mana", "enemy_mana", "my_base", "enemy_base"))


@needs_screenshots
@pytest.mark.parametrize("name", NUMBERS)
def test_numbers(name):
    assert read_all(load(name)) == NUMBERS[name]


@needs_screenshots
@pytest.mark.parametrize("size", [(1280, 720), (2560, 1440)])
def test_other_screen_sizes_work(size):
    for name, numbers in NUMBERS.items():
        assert read_all(cv2.resize(load(name), size, interpolation=cv2.INTER_AREA)) == numbers, name


@pytest.mark.parametrize("lettering", DIGITS)
def test_a_digit_we_have_no_picture_of_is_none(lettering):
    for name, digit in DIGITS[lettering].items():
        others = {other: known for other, known in DIGITS[lettering].items() if other != name}
        assert read_character(digit, DIGITS[lettering], DIGIT_CUTOFF) == name
        assert read_character(digit, others, DIGIT_CUTOFF) is None, f"{name} was mistaken for another digit"


def write_mana(picture, number):
    """Paint over my mana and write a different number, since we don't have a screenshot of every number."""
    gem = picture[859:887, 456:498]
    gem[:] = np.median(gem, axis=(0, 1))
    digits = [DIGITS["mana"][digit][4:-4] for digit in str(number)]
    # Cut off the empty sides, then leave a small gap after each digit like the game does
    digits = np.hstack([np.pad(digit[:, digit.any(axis=0)], ((0, 0), (0, 4))) for digit in digits])
    text = cv2.resize(digits, None, fx=23 / 32, fy=23 / 32, interpolation=cv2.INTER_AREA)
    height, width = text.shape
    left = (gem.shape[1] - width) // 2
    area = gem[2 : 2 + height, left : left + width]
    area[:] = np.maximum(area, text[:, :, np.newaxis])


@needs_screenshots
def test_mana_up_to_20():
    for number in range(21):
        picture = load("05_my_turn_first")
        write_mana(picture, number)
        assert read_number(picture, "my_mana") == number
