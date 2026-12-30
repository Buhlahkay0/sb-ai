"""Read the whole table and ask the AI for a move.

    python -m real_game.think --deck pillar --card-level 2 --guess-level 2

prints the move the AI would make, without making it. This uses the real mouse to open cards, and it has to be our turn.
"""

import argparse
import os
import random
from dataclasses import dataclass

from agents.rust_agent import PROGRAM, RustAgent
from agents.rust_game import CARD_FILE, load_deck
from agents.rust_program import RustProgram
from real_game.board import read_board
from real_game.camera import Camera
from real_game.hand import read_hand
from real_game.match import read_faction
from real_game.mouse import Mouse
from real_game.number_reader import read_number
from real_game.position import CannotRead, MatchMemory, Table, make_position
from real_game.ready import wait_until_ready
from real_game.screens import recognize


@dataclass
class Move:
    kind: str  # "play", "cycle" or "end_turn"
    card: str | None = None
    row: int | None = None  # None for spells without a target
    col: int | None = None


class Thinker:
    """Keeps the Rust AI open during a match."""

    def __init__(self, seconds, cores=None, iterations=None):
        self.settings = RustAgent(seconds=seconds, iterations=iterations, workers=cores or os.cpu_count()).settings()
        self.program = RustProgram(PROGRAM, CARD_FILE)

    def ask(self, position, seed=None):
        seed = random.randrange(2 ** 32) if seed is None else seed
        return self.program.ask({**position, **self.settings, "seed": seed})

    def choose_move(self, position, seed=None):
        kind, card_id, row, col = self.ask(position, seed)["action"]
        return Move(kind, card_id and card_id.split(":")[0], row, col)

    def stop(self):
        self.program.stop()


def read_table(camera, mouse):
    # An opened card covers our base, so read the numbers first
    picture = camera.look()
    return Table(
        my_mana=read_number(picture, "my_mana"),
        enemy_mana=read_number(picture, "enemy_mana"),
        my_base=read_number(picture, "my_base"),
        enemy_base=read_number(picture, "enemy_base"),
        hand=[hand_card.card for hand_card in read_hand(picture)],
        board=read_board(camera, mouse),
    )


def main():
    parser = argparse.ArgumentParser(description="Print the move the AI would make in the real game.")
    parser.add_argument("--deck", required=True, help="our deck, from data/decks")
    parser.add_argument("--card-level", type=int, default=2, help="for cards without a level in the deck file")
    parser.add_argument("--guess-level", type=int, default=2, help="for enemy cards we haven't seen")
    parser.add_argument("--seconds", type=float, default=5, help="thinking time for the move, using every core")
    args = parser.parse_args()

    camera = Camera()
    mouse = Mouse(camera.monitor)
    mouse.go_home()
    if recognize(camera.look()) != "my_turn" or not wait_until_ready(camera):
        raise SystemExit("It has to be your turn in a match, with nothing open.")

    memory = MatchMemory(load_deck(args.deck, args.card_level), read_faction(camera.look(), "enemy"), args.guess_level)
    memory.enemy_history.update(camera, mouse)
    table = read_table(camera, mouse)
    print(f"Mana {table.my_mana}, base {table.my_base} against {table.enemy_base}, hand: {table.hand}")
    for (row, col), card in table.board.items():
        print(f"row {row}, column {col}: {card.owner} {card.card}, level {card.level}, strength {card.strength}")
    print("The opponent has played:", memory.enemy_history.cards_with_levels(args.guess_level))

    thinker = Thinker(args.seconds)
    try:
        print("The AI would:", thinker.choose_move(make_position(table, memory)))
    except CannotRead as error:
        raise SystemExit(f"Couldn't read {error}")
    finally:
        thinker.stop()


if __name__ == "__main__":
    main()
