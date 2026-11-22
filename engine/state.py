import copy
import random

ROWS = 5
COLS = 4
BASE_HEALTH = 20
FIRST_PLAYER_MANA = 3
SECOND_PLAYER_MANA = 4
MANA_CAP = 99


class Unit:
    def __init__(self, owner, card_id, strength, unit_id=None):
        self.owner = owner
        self.card_id = card_id
        self.strength = strength
        self.unit_id = unit_id
        self.vitalized = False
        self.disabled = False
        self.extra_movement = 0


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

    def snapshot(self):
        rows = []
        for row in range(ROWS):
            line = []
            for col in range(COLS):
                unit = self.tiles[row][col]
                if unit is None:
                    line.append(None)
                else:
                    line.append({
                        "id": unit.unit_id,
                        "owner": unit.owner,
                        "card_id": unit.card_id,
                        "strength": unit.strength,
                        "vitalized": unit.vitalized,
                        "disabled": unit.disabled,
                    })
            rows.append(line)
        return rows

    def check_tile(self, row, col):
        # Fix Python negative indexing
        if not self.in_bounds(row, col):
            raise IndexError(f"tile ({row}, {col}) is off the board")


class PlayerState:
    def __init__(self, max_mana):
        self.base_health = BASE_HEALTH
        self.max_mana = max_mana
        self.mana = max_mana
        self.hand = []
        self.deck = []
        self.cycled_this_turn = False


class GameState:
    def __init__(self, seed, cards=None, first_player=0):
        if cards is None:
            cards = {}
        self.cards = cards
        self.board = Board()
        if first_player == 0:
            self.players = [PlayerState(FIRST_PLAYER_MANA), PlayerState(SECOND_PLAYER_MANA)]
        else:
            self.players = [PlayerState(SECOND_PLAYER_MANA), PlayerState(FIRST_PLAYER_MANA)]
        self.rng = random.Random(seed)
        self.current_player = first_player
        self.turn = 1
        self.winner = None
        self.next_unit_id = 1

        # On your own turn your front line can't fall back until the turn ends, so remember how far it reached
        self.frontline_mark = None

        # Public information: each player's deck list and the cards they have played or cycled, in order
        self.deck_lists = [[], []]
        self.history = [[], []]

        # Units that took damage and the amount, waiting for the rules to run "after surviving damage" abilities
        self.damaged = []

        # Turn events off for search
        self.record_events = False
        self.events = []

    def record(self, event):
        event["board"] = self.board.snapshot()
        event["base_health"] = [self.players[0].base_health, self.players[1].base_health]
        self.events.append(event)

    def clone(self):
        return copy.deepcopy(self)
