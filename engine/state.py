import copy
import random

ROWS = 5
COLS = 4
BASE_HEALTH = 20


class Unit:
    def __init__(self, owner, card_id, strength):
        self.owner = owner
        self.card_id = card_id
        self.strength = strength


class Board:
    """Row 0 is player 2's back row and row 4 is player 1's back row."""

    def __init__(self):
        self.tiles = []
        for row in range(ROWS):
            self.tiles.append([None] * COLS)

    def in_bounds(self, row, col):
        return row >= 0 and row < ROWS and col >= 0 and col < COLS

    def get(self, row, col):
        self.check_tile(row, col)
        return self.tiles[row][col]

    def place(self, row, col, unit):
        self.check_tile(row, col)
        if self.tiles[row][col] is not None:
            raise ValueError(f"tile ({row}, {col}) is already occupied")
        self.tiles[row][col] = unit

    def remove(self, row, col):
        self.check_tile(row, col)
        unit = self.tiles[row][col]
        self.tiles[row][col] = None
        return unit

    def units(self):
        found = []
        for row in range(ROWS):
            for col in range(COLS):
                unit = self.tiles[row][col]
                if unit is not None:
                    found.append((row, col, unit))
        return found

    def check_tile(self, row, col):
        # Fix Python negative indexing
        if not self.in_bounds(row, col):
            raise IndexError(f"tile ({row}, {col}) is off the board")


class PlayerState:
    def __init__(self):
        self.base_health = BASE_HEALTH
        self.mana = 0
        self.hand = []
        self.deck = {}
        self.cycled_this_turn = False


class GameState:
    def __init__(self, seed):
        self.board = Board()
        self.players = [PlayerState(), PlayerState()]
        self.rng = random.Random(seed)
        self.current_player = 0
        self.turn = 1

    def clone(self):
        return copy.deepcopy(self)
