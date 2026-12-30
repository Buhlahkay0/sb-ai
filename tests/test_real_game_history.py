import cv2
import numpy as np
import pytest

import real_game.board
from real_game.history import HistoryTracker, card_spot, count_new, read_shown
from real_game.mouse import HOME
from tests.test_real_game_screens import load, needs_screenshots

OWNERS = {
    "08_my_turn_sidebar_open": ["enemy", "enemy", "my"],
    "25_ironclad_match": [],
    "27_ironclad_enemy": ["my", "enemy", "my", "enemy", "my"],
    "28_enemy_base_9": ["my", "enemy", "enemy", "my", "my"],
    "31_after_card_played": ["my", "enemy", "enemy", "my", "my"],
}


class PretendGame:
    """A camera and a mouse in one. Clicking a card in the history opens the next card in the list."""

    def __init__(self, history, opens):
        self.history = history
        self.opens = list(opens)
        self.open = None
        self.clicks = []

    def look(self):
        return load(self.open or self.history)

    def click(self, spot):
        self.clicks.append(spot)
        self.open = None if self.open else self.opens.pop(0)


@pytest.fixture(autouse=True)
def no_waiting(monkeypatch):
    monkeypatch.setattr(real_game.board, "CARD_SECONDS", 0)


def pretend_cards(names):
    """Cards with random pictures. The same letter is always the same card, and capital letters are the enemy's."""
    cards = []
    for name in names:
        random = np.random.default_rng(ord(name))
        cards.append(("enemy" if name.isupper() else "my", random.integers(0, 256, (68, 68, 3), dtype=np.uint8)))
    return cards


@needs_screenshots
@pytest.mark.parametrize("name", OWNERS)
@pytest.mark.parametrize("size", [(1920, 1080), (2560, 1440)])
def test_owners(name, size):
    picture = cv2.resize(load(name), size, interpolation=cv2.INTER_AREA)
    assert [owner for owner, _ in read_shown(picture)] == OWNERS[name]


@pytest.mark.parametrize(
    "before, now, new",
    [
        ("", "", 0),
        ("", "Ab", 2),
        ("ab", "ab", 0),
        ("ab", "Cab", 1),
        ("abcde", "abcde", 0),
        ("abcde", "XYabc", 2),
        ("abcde", "VWXYZ", 5),
        # The same card again
        ("a", "aa", 1),
        ("aB", "BaB", 1),
    ],
)
def test_count_new(before, now, new):
    assert count_new(pretend_cards(before), pretend_cards(now)) == new


@needs_screenshots
def test_real_screenshots_in_a_row():
    looks = ["28_enemy_base_9", "29_two_cards_in_hand", "30_card_being_played", "31_after_card_played"]
    shown = [read_shown(load(name)) for name in looks]
    assert [count_new(before, now) for before, now in zip(shown, shown[1:])] == [1, 3, 0]


@needs_screenshots
def test_only_new_enemy_cards_are_opened():
    game = PretendGame("08_my_turn_sidebar_open", ["10_sidebar_card_enemy", "15_unit_card_open"])
    tracker = HistoryTracker()
    assert tracker.update(game, game) == ["summon_militia", "copperskin_ranger"]
    # The older one first
    assert game.clicks == [card_spot(1), HOME, card_spot(0), HOME]

    assert tracker.update(game, game) == []
    assert len(game.clicks) == 4
    assert tracker.enemy_cards == ["summon_militia", "copperskin_ranger"]
    assert tracker.enemy_levels == {"summon_militia": 2, "copperskin_ranger": 2}
    assert not tracker.may_have_missed


def test_a_level_is_guessed_until_we_see_it():
    tracker = HistoryTracker()
    tracker.enemy_cards = ["doppelbocks", None, "felflares"]
    assert tracker.cards_with_levels(guess_level=3) == ["doppelbocks:3", "felflares:3"]
    tracker.enemy_levels["doppelbocks"] = 1
    assert tracker.cards_with_levels(guess_level=3) == ["doppelbocks:1", "felflares:3"]


@needs_screenshots
def test_it_knows_when_it_may_have_missed_cards():
    tracker = HistoryTracker()
    tracker.shown = pretend_cards("abcde")
    game = PretendGame("28_enemy_base_9", ["15_unit_card_open", "15_unit_card_open"])
    assert len(tracker.update(game, game)) == 2
    assert tracker.may_have_missed
