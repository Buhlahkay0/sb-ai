"""Turn what we see in the real game into a position the Rust AI can search.

We are always player 0 and the opponent is player 1, because our side is at the bottom of the board.
"""

import json
from dataclasses import dataclass

from agents.rust_game import CARD_FILE, is_finished, load_deck_guess
from engine.draw import HAND_SIZE, next_weight
from engine.setup import DECK_SIZE
from real_game.history import HistoryTracker

with open(CARD_FILE) as file:
    CARDS = json.load(file)

# The engine can't do every card yet. On the board, one of these takes the place of an unfinished card. It keeps the
# real strength and status effects, and only loses its ability.
STAND_IN_STRUCTURE = "fort_of_ebonrock:1"
STAND_IN_UNIT = "token_knights"
STAND_IN_BY_TYPE = {
    card["unit_type"]: card_id for card_id, card in CARDS.items() if card.get("token") and card["type"] == "unit"
}

# We don't have a picture of poisoned yet, and it's the only effect that shows up as unknown
EFFECT_NAMES = {"unknown": "poisoned"}
EFFECTS = ["vitalized", "poisoned", "frozen", "confused", "disabled"]


class CannotRead(Exception):
    """Something the AI needs couldn't be read, so look again."""


@dataclass
class Table:
    """Everything we can see at one moment of our turn."""

    my_mana: int
    enemy_mana: int  # on our turn, the game shows what they will have on their next turn
    my_base: int
    enemy_base: int
    hand: list[str]
    board: dict  # {(row, col): OpenedCard}


class MatchMemory:
    """What we have to remember during a match, because it isn't on the screen all the time."""

    def __init__(self, my_deck, enemy_faction, guess_level):
        self.my_deck = my_deck  # with levels, like "doppelbocks:3"
        self.enemy_faction = enemy_faction
        self.guess_level = guess_level
        self.deck_guess = load_deck_guess(guess_level)
        self.enemy_history = HistoryTracker()
        self.my_moves = []
        self.start_turn(None)

    def start_turn(self, mana):
        self.max_mana = mana
        self.cycled = False
        self.front = None

    def remember_move(self, kind, card):
        """Call this after we play or cycle a card. kind is "play" or "cycle"."""
        self.my_moves.append({"kind": kind, "card_id": self.with_level(card)})
        if kind == "cycle":
            self.cycled = True

    def with_level(self, card):
        for card_id in self.my_deck:
            if card_id.split(":")[0] == card:
                return card_id
        raise CannotRead(f"{card} is in our hand but not in our deck list")

    def deck_weights(self):
        """How likely we are to draw each card we have played or cycled. The AI guesses the ones we never drew."""
        weights = {}
        for move in self.my_moves:
            for card_id in weights:
                weights[card_id] = next_weight(weights[card_id])
            weights[move["card_id"]] = 1.0
        return weights


def can_use(card):
    return card in CARDS and is_finished(CARDS[card])


def stand_in(card):
    info = CARDS.get(card, {})
    if info.get("type") == "structure":
        return STAND_IN_STRUCTURE
    types = info.get("unit_type", [])
    for unit_type in [types] if isinstance(types, str) else types:
        if unit_type in STAND_IN_BY_TYPE:
            return STAND_IN_BY_TYPE[unit_type]
    return STAND_IN_UNIT


def board_card_id(opened, guess_level):
    if not can_use(opened.card):
        return stand_in(opened.card)
    if CARDS[opened.card].get("token"):
        return opened.card
    return f"{opened.card}:{opened.level or guess_level}"


def describe_units(board, guess_level):
    units = []
    for (row, col), opened in sorted(board.items()):
        if opened.owner is None or opened.strength is None:
            raise CannotRead(f"the card on row {row}, column {col}")
        effects = [EFFECT_NAMES.get(effect, effect) for effect in opened.effects]
        units.append({
            "row": row,
            "col": col,
            "id": len(units) + 1,
            "owner": 0 if opened.owner == "my" else 1,
            "card_id": board_card_id(opened, guess_level),
            "strength": opened.strength,
            **{effect: effect in effects for effect in EFFECTS},
        })
    return units


def pretend_deck(memory):
    """The AI makes up the opponent's deck itself. It only takes the size and the faction from this one."""
    faction_cards, others = [], []
    for card_id in memory.deck_guess["cards"]:
        faction = CARDS[card_id.split(":")[0]]["faction"]
        if faction == memory.enemy_faction:
            faction_cards.append(card_id)
        elif faction == "Neutral":
            others.append(card_id)
    return (faction_cards + others)[:DECK_SIZE]


def make_position(table, memory):
    for name in ["my_mana", "enemy_mana", "my_base", "enemy_base"]:
        if getattr(table, name) is None:
            raise CannotRead(name)
    if None in table.hand:
        raise CannotRead("a card in our hand")

    # Our front line doesn't fall back during our turn, even if the unit that reached it dies
    my_rows = [row for (row, _), opened in table.board.items() if opened.owner == "my"]
    if memory.front is not None:
        my_rows.append(memory.front)
    memory.front = min(my_rows, default=None)

    hand = [memory.with_level(card) for card in table.hand]
    weights = memory.deck_weights()
    enemy_cards = [
        card_id for card_id in memory.enemy_history.cards_with_levels(memory.guess_level)
        if can_use(card_id.split(":")[0]) and not CARDS[card_id.split(":")[0]].get("token")
    ]
    units = describe_units(table.board, memory.guess_level)
    me = {
        "base_health": table.my_base,
        "mana": table.my_mana,
        "max_mana": max(memory.max_mana or 0, table.my_mana),
        "cycled_this_turn": memory.cycled,
        "hand": hand,
        "deck": [[card_id, weights.get(card_id, 1.0)] for card_id in memory.my_deck if card_id not in hand],
        "deck_list": memory.my_deck,
        "history": memory.my_moves,
    }
    enemy = {
        "base_health": table.enemy_base,
        "mana": table.enemy_mana,
        "max_mana": table.enemy_mana,
        "cycled_this_turn": False,
        "hand": [None] * HAND_SIZE,
        "deck": [],
        "deck_list": pretend_deck(memory),
        "history": [{"kind": "play", "card_id": card_id} for card_id in enemy_cards],
    }
    cards = memory.my_deck + enemy_cards + [unit["card_id"] for unit in units] + memory.deck_guess["cards"]
    return {
        "current_player": 0,
        "turn": 1,
        "next_unit_id": len(units) + 1,
        "frontline_mark": memory.front,
        "units": units,
        "players": [me, enemy],
        "cards": cards,
        "deck_guess": memory.deck_guess,
    }
