import cv2
import pytest

import real_game.ready
from real_game.ready import is_ready, wait_until_ready
from tests.test_real_game_screens import EXPECTED, load, needs_screenshots

READY = [
    "05_my_turn_first",
    "08_my_turn_sidebar_open",
    "25_ironclad_match",
    "26_match_start",
    "27_ironclad_enemy",
    "28_enemy_base_9",
    "29_two_cards_in_hand",
    "38_enemy_base_4",
    "39_ten_mana",
]


@needs_screenshots
@pytest.mark.parametrize("name", EXPECTED)
def test_ready(name):
    assert is_ready(load(name)) == (name in READY)


@needs_screenshots
@pytest.mark.parametrize("size", [(1280, 720), (2560, 1440)])
def test_other_screen_sizes_work(size):
    for name in READY:
        assert is_ready(cv2.resize(load(name), size, interpolation=cv2.INTER_AREA)), name


class PretendCamera:
    def __init__(self, names):
        self.names = names

    def look(self):
        # Keep showing the last picture once we get to it
        return load(self.names.pop(0) if len(self.names) > 1 else self.names[0])


@needs_screenshots
def test_waits_until_the_button_is_solid_again(monkeypatch):
    monkeypatch.setattr(real_game.ready, "SECONDS_BEFORE_LOOKING", 0)
    monkeypatch.setattr(real_game.ready, "SECONDS_BETWEEN_LOOKS", 0)
    not_ready = ["30_card_being_played", "06_my_turn_card_played", "31_after_card_played"]
    camera = PretendCamera(not_ready + ["28_enemy_base_9"])
    assert wait_until_ready(camera)
    assert camera.names == ["28_enemy_base_9"]
    assert not wait_until_ready(PretendCamera(["07_enemy_turn"]), most_seconds=0.2)
