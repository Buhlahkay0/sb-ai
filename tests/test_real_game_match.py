import json

import pytest

from real_game.match import FACTIONS, MATCH_SCREENS, MatchTracker, history_is_open, read_faction
from tests.test_real_game_screens import EXPECTED, load, needs_screenshots

# My faction, then the enemy's
FACTIONS_SHOWN = {
    "05_my_turn_first": ("Swarm", "Shadowfen"),
    "06_my_turn_card_played": ("Swarm", "Shadowfen"),
    "07_enemy_turn": ("Swarm", "Shadowfen"),
    "08_my_turn_sidebar_open": ("Swarm", "Shadowfen"),
    "09_sidebar_card_mine": ("Swarm", "Shadowfen"),
    "10_sidebar_card_enemy": ("Swarm", "Shadowfen"),
    "15_unit_card_open": ("Swarm", "Shadowfen"),
    "19_card_disabled": ("Winter", "Swarm"),
    "20_card_disabled_vitalized": ("Winter", "Swarm"),
    "21_card_frozen": ("Winter", "Swarm"),
    "22_card_confused": ("Winter", "Swarm"),
    "23_structure_card_open": ("Winter", "Swarm"),
    "24_token_card_open": ("Winter", "Swarm"),
    "25_ironclad_match": ("Ironclad", "Swarm"),
    "26_match_start": ("Ironclad", "Swarm"),
    "27_ironclad_enemy": ("Swarm", "Ironclad"),
    "28_enemy_base_9": ("Swarm", "Shadowfen"),
    "29_two_cards_in_hand": ("Swarm", "Shadowfen"),
    "30_card_being_played": ("Swarm", "Shadowfen"),
    "31_after_card_played": ("Swarm", "Shadowfen"),
    "39_ten_mana": ("Shadowfen", "Shadowfen"),
    "40_structure_on_board": ("Shadowfen", "Ironclad"),
}

HISTORY_OPEN = [
    "08_my_turn_sidebar_open",
    "09_sidebar_card_mine",
    "10_sidebar_card_enemy",
    "15_unit_card_open",
    "25_ironclad_match",
    "26_match_start",
    "27_ironclad_enemy",
    "28_enemy_base_9",
    "29_two_cards_in_hand",
    "30_card_being_played",
    "31_after_card_played",
    "35_card_poisoned",
    "36_level_4_card",
    "37_one_card_in_hand",
    "38_enemy_base_4",
    "39_ten_mana",
    "40_structure_on_board",
    "41_enemy_base_8",
]


@needs_screenshots
@pytest.mark.parametrize("name", FACTIONS_SHOWN)
def test_factions(name):
    picture = load(name)
    assert (read_faction(picture, "my"), read_faction(picture, "enemy")) == FACTIONS_SHOWN[name]


@needs_screenshots
def test_an_unknown_faction_symbol_is_none():
    picture = load("05_my_turn_first")
    picture[61:89, 397:425] = picture[840:868, 640:668].copy()
    assert read_faction(picture, "enemy") is None
    assert read_faction(picture, "my") == "Swarm"


@needs_screenshots
@pytest.mark.parametrize("name", EXPECTED)
def test_history_button(name):
    if EXPECTED[name] in MATCH_SCREENS or name in HISTORY_OPEN:
        assert history_is_open(load(name)) == (name in HISTORY_OPEN)
    else:
        assert history_is_open(load(name)) is None


def test_every_faction_in_the_card_file_has_a_symbol():
    with open("data/all_cards.json") as file:
        card_factions = {card["faction"] for card in json.load(file).values()}
    assert set(FACTIONS) == card_factions - {"Neutral"}


def starts(screens):
    tracker = MatchTracker()
    return [screen for screen in screens if tracker.just_started(screen)]


@pytest.mark.parametrize("first, second", [("my_turn", "enemy_turn"), ("enemy_turn", "my_turn")])
def test_a_match_starts_once_whoever_goes_first(first, second):
    assert starts(["ranked", "searching", None, first, None, second, None, first, second]) == [first]


def test_the_next_match_starts_again():
    match = ["my_turn", "enemy_turn", "victory", "after_match", "ranked", "searching", None]
    assert starts(match * 2) == ["my_turn", "my_turn"]
