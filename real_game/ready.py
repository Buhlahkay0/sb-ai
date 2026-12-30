"""Tell when the game is ready for our next move.

End Turn is see-through while a card is being played and darker while a card is open. When it's ready, it's solid and
always the same color. It pulses green when we can't play anything else, but it goes back to that color every second.
"""

import time

from real_game.screens import fit_to_screen, is_color

# Blue, green, red. These spots are on the button but not on its text.
READY_COLOR = (199, 241, 253)
BUTTON_SPOTS = [(1390, 872), (1400, 858), (1470, 856), (1545, 858), (1550, 872)]

# Small, because the button is only 11 away from the ready color when it has almost finished fading in
READY_WIGGLE_ROOM = 5

# The fade might not have started yet right after we play a card
SECONDS_BEFORE_LOOKING = 1
SECONDS_BETWEEN_LOOKS = 0.2


def is_ready(picture):
    picture = fit_to_screen(picture)
    return all(is_color(picture, spot, READY_COLOR, READY_WIGGLE_ROOM) for spot in BUTTON_SPOTS)


def wait_until_ready(camera, most_seconds=15):
    """Wait for the animations to finish. Returns False if the game still isn't ready after most_seconds."""
    give_up = time.monotonic() + most_seconds
    time.sleep(SECONDS_BEFORE_LOOKING)
    while time.monotonic() < give_up:
        if is_ready(camera.look()):
            return True
        time.sleep(SECONDS_BETWEEN_LOOKS)
    return False
