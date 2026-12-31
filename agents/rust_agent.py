import random
from threading import Lock

from agents.rust_program import PROGRAMS, RustProgram
from engine.belief import public_history
from engine.effects import opponent
from engine.rules import find_action
from engine.setup import DATA_FOLDER

PROGRAM = PROGRAMS / "agent"

# Greedy playouts are only in the Python ISMCTS
PLAYOUTS_IN_RUST = ["random", "smart"]
DEFAULT_PLAYOUT = "smart"
DEFAULT_EXPLORATION = 0.35

# The Rust program is started once and reused for every move. The lock keeps two games from starting it at once.
program = None
program_lock = Lock()


class RustAgent:
    """The same search as ISMCTSAgent, but done by the Rust engine.

    All the workers grow one tree together, and the budget is for the whole tree. With more than one worker the same
    seed can give different moves, depending on which worker gets somewhere first.

    Setting `trees` builds that many separate trees instead, which each get the whole budget and vote on the move.
    `workers` is then how many are built at the same time, which changes the speed but not the move.

    With `guess_deck` it isn't told the opponent's deck list, only their faction, and makes up the cards it hasn't seen.
    `guess_level` is the level it expects those cards to be, or None for the same level as the rest of the match. This
    only works in RustGame.
    """

    def __init__(self, seed=None, seconds=1.0, iterations=None, exploration=DEFAULT_EXPLORATION,
                 playout_policy=DEFAULT_PLAYOUT, trees=None, workers=1, guess_deck=False, guess_level=None):
        self.rng = random.Random(seed)
        self.seconds = seconds
        self.iterations = iterations
        self.exploration = exploration
        self.playout_policy = playout_policy
        self.trees = trees
        self.workers = workers
        self.guess_deck = guess_deck
        self.guess_level = guess_level

    def choose_action(self, state):
        answer = self.search(state, self.rng.randrange(2 ** 32))
        kind, card_id, row, col = answer["action"]
        return find_action(state, kind, card_id, row, col)

    def search(self, state, seed, measure_depth=False):
        """The chosen move and every move's votes. Measuring the depth adds how far ahead the search looked."""
        if self.guess_deck:
            raise ValueError("Guessing the opponent's deck only works in RustGame")
        position = visible_position(state, state.current_player)
        position["seed"] = seed
        position["measure_depth"] = measure_depth
        position.update(self.settings())
        return ask_rust(position)

    def settings(self):
        """How to search, with the names the Rust programs use."""
        return {
            "seconds": self.seconds,
            "iterations": self.iterations,
            "exploration": self.exploration,
            "playout": self.playout_policy,
            "trees": self.tree_count(),
            "cores": self.workers,
            "shared_tree": self.trees is None,
        }

    def tree_count(self):
        if self.trees is None:
            return 1
        return self.trees


def ask_rust(position):
    global program
    with program_lock:
        if program is None:
            program = RustProgram(PROGRAM, DATA_FOLDER / "cards.json")
        try:
            return program.ask(position)
        except RuntimeError:
            # Start a new one next time
            program = None
            raise


def visible_position(state, player):
    """The game as this player sees it. The opponent's hand, deck weights and cycles are never sent."""
    units = []
    for row, col, unit in state.board.units():
        units.append({
            "row": row,
            "col": col,
            "id": unit.unit_id,
            "owner": unit.owner,
            "card_id": unit.card_id,
            "strength": unit.strength,
            "vitalized": unit.vitalized,
            "disabled": unit.disabled,
        })

    players = []
    for index in range(2):
        someone = state.players[index]
        players.append({
            "base_health": someone.base_health,
            "mana": someone.mana,
            "max_mana": someone.max_mana,
            "cycled_this_turn": someone.cycled_this_turn,
            "hand": list(someone.hand),
            "deck": [[entry.card_id, entry.weight] for entry in someone.deck],
            "deck_list": state.deck_lists[index],
            "history": state.history[index],
        })
    other = players[opponent(player)]
    other["hand"] = [None] * len(other["hand"])
    other["deck"] = []
    other["history"] = public_history(other["history"])
    other["cycled_this_turn"] = False

    return {
        "current_player": state.current_player,
        "turn": state.turn,
        "next_unit_id": state.next_unit_id,
        "frontline_mark": state.frontline_mark,
        "units": units,
        "players": players,
    }
