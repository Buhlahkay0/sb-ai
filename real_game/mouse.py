"""Move the real mouse and click in the game.

To stop the bot at any time, push the mouse into a corner of the main screen. PyAutoGUI then stops with an error.
"""

import sys
import time

import pyautogui

from real_game.screens import HEIGHT, WIDTH

# Bottom left, where there is nothing to hover over. The exact corner is one of PyAutoGUI's emergency stops.
HOME = (10, HEIGHT - 10)

# The game can miss a click that is too short
CLICK_SECONDS = 0.05

DRAG_SECONDS = 0.3


def check_permission():
    """Without permission a Mac ignores our clicks and gives no error, so ask for it here."""
    if sys.platform != "darwin":
        return
    # Comes with PyAutoGUI, but only on a Mac
    import objc

    path = "/System/Library/Frameworks/ApplicationServices.framework"
    services = objc.loadBundle("ApplicationServices", {}, path, scan_classes=False)
    functions = {}
    objc.loadBundleFunctions(services, functions, [("AXIsProcessTrustedWithOptions", b"Z@")])
    if not functions["AXIsProcessTrustedWithOptions"]({"AXTrustedCheckOptionPrompt": True}):
        raise SystemExit(
            "This app isn't allowed to control the mouse yet. Turn it on in System Settings > "
            "Privacy & Security > Accessibility, then quit and reopen the app you ran this from."
        )


def stay_awake():
    """A Mac slows down programs in the background, which made every click take three times as long.

    This asks it not to, for as long as we keep what it returns.
    """
    if sys.platform != "darwin":
        return None
    from Foundation import NSActivityLatencyCritical, NSActivityUserInitiated, NSProcessInfo

    options = NSActivityUserInitiated | NSActivityLatencyCritical
    return NSProcessInfo.processInfo().beginActivityWithOptions_reason_(options, "Playing Stormbound")


class Mouse:
    """Uses positions on the 1920x1080 game screen, wherever the game's monitor is."""

    def __init__(self, monitor):
        check_permission()
        self.awake = stay_awake()
        self.monitor = monitor

    def on_monitor(self, spot):
        x = self.monitor["left"] + spot[0] * self.monitor["width"] / WIDTH
        y = self.monitor["top"] + spot[1] * self.monitor["height"] / HEIGHT
        return x, y

    def move(self, spot):
        pyautogui.moveTo(*self.on_monitor(spot))

    def go_home(self):
        self.move(HOME)

    def click(self, spot):
        self.move(spot)
        pyautogui.mouseDown()
        time.sleep(CLICK_SECONDS)
        pyautogui.mouseUp()
        self.go_home()

    def drag(self, start, end):
        self.move(start)
        pyautogui.mouseDown()
        try:
            # We press and let go of the button ourselves. On a Mac, dragging only works if we say which button.
            pyautogui.dragTo(*self.on_monitor(end), duration=DRAG_SECONDS, button="left", mouseDownUp=False)
        finally:
            pyautogui.mouseUp()
            self.go_home()
