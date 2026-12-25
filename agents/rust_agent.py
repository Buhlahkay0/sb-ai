import json
import random
import subprocess
from pathlib import Path
from threading import Lock

from agents.mcts_agent import EXPLORATION
from engine.belief import public_history
from engine.cards import load_cards
from engine.effects import opponent
from engine.rules import find_action
from engine.setup import DATA_FOLDER, load_deck

REPO = Path(__file__).parent.parent
PROGRAM = REPO / "rust" / "target" / "release" / "agent"

# Starter deck abilities that are only in the Python engine
NOT_IN_RUST = ["conflicted_drakes", "felflares", "personal_servers", "execution", "call_for_aid"]

# Greedy playouts are only in the Python ISMCTS
PLAYOUTS_IN_RUST = ["random", "smart"]

# Their names in agents/registry.py
RUST_AGENTS = ["rust", "rust_shared"]

# The Rust program is started once and reused for every move. The lock keeps two games from talking to it at once.
program = None
program_lock = Lock()


class RustAgent:
    """The same search as ISMCTSAgent, but done by the Rust engine.

    With `trees` above 1, that many separate trees each get the whole budget and vote on the move. `workers` is how
    many are built at the same time, which changes the speed but not the move. Leave out `trees` for one per worker.
    """
    shared_tree = False

    def __init__(self, seed=None, seconds=1.0, iterations=None, exploration=EXPLORATION, playout_policy="random",
                 trees=None, workers=1):
        self.rng = random.Random(seed)
        self.seconds = seconds
        self.iterations = iterations
        self.exploration = exploration
        self.playout_policy = playout_policy
        self.trees = trees
        self.workers = workers

    def choose_action(self, state):
        answer = self.search(state, self.rng.randrange(2 ** 32))
        kind, card_id, row, col = answer["action"]
        return find_action(state, kind, card_id, row, col)

    def search(self, state, seed, measure_depth=False):
        """The chosen move and every move's votes. Measuring the depth adds how far ahead the search looked."""
        position = visible_position(state, state.current_player)
        position["seed"] = seed
        position["seconds"] = self.seconds
        position["iterations"] = self.iterations
        position["exploration"] = self.exploration
        position["playout"] = self.playout_policy
        position["trees"] = self.tree_count()
        position["cores"] = self.workers
        position["shared_tree"] = self.shared_tree
        position["measure_depth"] = measure_depth
        return ask_rust(position)

    def tree_count(self):
        if self.trees is None:
            return self.workers
        return self.trees


class SharedTreeRustAgent(RustAgent):
    """All the workers grow one tree together, instead of a tree each. The budget is for the whole tree.

    With more than one worker the same seed can give different moves, depending on which worker gets somewhere first.
    """
    shared_tree = True

    def tree_count(self):
        return 1


def ask_rust(position):
    global program
    with program_lock:
        if program is None:
            if not PROGRAM.exists():
                raise RuntimeError("Build the Rust agent first: cargo build --release --manifest-path rust/Cargo.toml")
            program = subprocess.Popen([PROGRAM, DATA_FOLDER / "cards.json"], stdin=subprocess.PIPE,
                                       stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        program.stdin.write(json.dumps(position) + "\n")
        program.stdin.flush()
        answer = program.stdout.readline()
        if answer == "":
            problem = program.stderr.read()
            program = None
            raise RuntimeError(f"The Rust agent stopped: {problem}")
    return json.loads(answer)


def visible_position(state, player):
    """The game as this player sees it. The opponent's hand, deck weights and cycled cards are never sent."""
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

    return {
        "current_player": state.current_player,
        "turn": state.turn,
        "next_unit_id": state.next_unit_id,
        "frontline_mark": state.frontline_mark,
        "units": units,
        "players": players,
    }


def rust_can_play(deck_name):
    cards = load_cards(DATA_FOLDER / "cards.json")
    for card_id in load_deck(DATA_FOLDER / "decks" / f"{deck_name}.json", cards):
        if cards[card_id].ability_id in NOT_IN_RUST:
            return False
    return True
