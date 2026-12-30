import pytest

import real_game.match
import real_game.mouse
from real_game.match import HISTORY_BUTTON, HISTORY_TRIES, open_history
from real_game.mouse import HOME, Mouse
from tests.test_real_game_screens import load, needs_screenshots

CLOSED, OPEN, NO_BUTTON = "05_my_turn_first", "08_my_turn_sidebar_open", "01_main_menu"


class PretendGame:
    """A camera and a mouse in one. It shows the history closed until it has been clicked enough times."""

    def __init__(self, start, clicks_needed=1):
        self.start = start
        self.clicks_needed = clicks_needed
        self.clicks = []

    def look(self):
        if self.start == CLOSED and len(self.clicks) >= self.clicks_needed:
            return load(OPEN)
        return load(self.start)

    def click(self, spot):
        self.clicks.append(spot)


@needs_screenshots
@pytest.mark.parametrize(
    "start, clicks_needed, opened, clicks",
    [
        (OPEN, 0, True, 0),
        (CLOSED, 1, True, 1),
        (CLOSED, 2, True, 2),
        (CLOSED, 99, False, HISTORY_TRIES),
        (NO_BUTTON, 0, False, 0),
    ],
)
def test_open_history(monkeypatch, start, clicks_needed, opened, clicks):
    monkeypatch.setattr(real_game.match, "HISTORY_SLIDE_SECONDS", 0)
    game = PretendGame(start, clicks_needed)
    assert open_history(game, game) == opened
    assert game.clicks == [HISTORY_BUTTON] * clicks


def test_a_click_lands_on_the_right_monitor_and_then_goes_home(monkeypatch):
    done = []
    monkeypatch.setattr(real_game.mouse, "check_permission", lambda: None)
    monkeypatch.setattr(real_game.mouse.pyautogui, "moveTo", lambda x, y: done.append((x, y)))
    monkeypatch.setattr(real_game.mouse.pyautogui, "mouseDown", lambda: done.append("down"))
    monkeypatch.setattr(real_game.mouse.pyautogui, "mouseUp", lambda: done.append("up"))

    # A second monitor, half the size of the game's usual screen
    Mouse({"left": 1000, "top": 200, "width": 960, "height": 540}).click((400, 100))
    assert done == [(1200, 250), "down", "up", (1000 + HOME[0] / 2, 200 + HOME[1] / 2)]


def test_dragging_holds_the_button_the_whole_way(monkeypatch):
    done = []
    monkeypatch.setattr(real_game.mouse, "check_permission", lambda: None)
    monkeypatch.setattr(real_game.mouse, "stay_awake", lambda: None)
    monkeypatch.setattr(real_game.mouse.pyautogui, "moveTo", lambda x, y: done.append(("move", x, y)))
    monkeypatch.setattr(
        real_game.mouse.pyautogui, "dragTo", lambda x, y, **options: done.append(("drag", x, y, options["button"]))
    )
    monkeypatch.setattr(real_game.mouse.pyautogui, "mouseDown", lambda: done.append("down"))
    monkeypatch.setattr(real_game.mouse.pyautogui, "mouseUp", lambda: done.append("up"))
    # A second monitor to the right of a 1512 wide one
    mouse = Mouse({"left": 1512, "top": 0, "width": 1920, "height": 1080})
    mouse.drag((100, 200), (300, 400))
    assert done == [("move", 1612, 200), "down", ("drag", 1812, 400, "left"), "up", ("move", 1512 + HOME[0], HOME[1])]
