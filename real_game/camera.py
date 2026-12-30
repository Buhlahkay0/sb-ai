"""Take screenshots of the monitor the real game is on."""

import ctypes
import sys

import mss
import numpy as np

from real_game.screens import HEIGHT, WIDTH


def check_permission():
    """Without permission a Mac gives us blank screenshots and no error, so ask for it here."""
    if sys.platform != "darwin":
        return
    graphics = ctypes.CDLL("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
    graphics.CGRequestScreenCaptureAccess.restype = ctypes.c_bool
    if not graphics.CGRequestScreenCaptureAccess():
        raise SystemExit(
            "This app isn't allowed to record the screen yet. Turn it on in System Settings > "
            "Privacy & Security > Screen Recording, then quit and reopen the app you ran this from."
        )


def find_monitor(monitors):
    """The first monitor shaped like the game's 1920x1080 screen."""
    # mss puts all the monitors combined at position 0
    for number in range(1, len(monitors)):
        if monitors[number]["width"] * HEIGHT == monitors[number]["height"] * WIDTH:
            return number
    raise SystemExit("No monitor has the same shape as 1920x1080. Pick one with --monitor.")


class Camera:
    def __init__(self, monitor=None):
        check_permission()
        self.mss = mss.MSS()
        self.number = monitor or find_monitor(self.mss.monitors)
        self.monitor = self.mss.monitors[self.number]

    def look(self):
        # mss adds a fourth channel that OpenCV doesn't need
        return np.array(self.mss.grab(self.monitor))[:, :, :3]
