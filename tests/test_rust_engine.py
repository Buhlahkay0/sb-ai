"""Plays random games in Python, replays them in the Rust engine, and checks that every step comes out the same."""
import json
import random
import shutil
import subprocess
from pathlib import Path

import pytest

from engine.cards import load_cards
from engine.draw import setup_deck
from engine.frontline import frontline
from engine.rules import apply_action, legal_actions
from engine.setup import DECK_SIZE, load_deck
from engine.state import GameState

GAMES = 300
MAX_TURNS = 60
REPO = Path(__file__).parent.parent
CARD_FILE = REPO / "data" / "cards.json"

# Starter deck abilities that are only in the Python engine
NOT_PORTED = ["conflicted_drakes", "felflares", "personal_servers", "execution", "call_for_aid"]


def cargo_path():
    """Rust's installer puts cargo in the home folder, which isn't always on the PATH."""
    found = shutil.which("cargo")
    if found is None and (Path.home() / ".cargo" / "bin" / "cargo").exists():
        found = str(Path.home() / ".cargo" / "bin" / "cargo")
    return found


def rust_cards():
    """The cards the Rust engine can play so far."""
    cards = load_cards(CARD_FILE)
    ported = {}
    for card_id in cards:
        if cards[card_id].ability_id not in NOT_PORTED:
            ported[card_id] = cards[card_id]
    return ported


def pick_deck(seed, cards, rng):
    """Swarm in half the games, and 12 random cards in the other half."""
    if seed % 2 == 0:
        return load_deck(REPO / "data" / "decks" / "swarm.json", cards)
    playable = []
    for card_id in sorted(cards):
        if not cards[card_id].token:
            playable.append(card_id)
    return rng.sample(playable, DECK_SIZE)


class RecordingRandom(random.Random):
    """Remembers every random number it gives out, so the Rust engine can be given the same ones.
    Shuffling and picking work the same way as in rust/src/rng.rs.
    """

    def __init__(self, seed):
        super().__init__(seed)
        self.numbers = []

    def random(self):
        number = super().random()
        self.numbers.append(number)
        return number

    def shuffle(self, items):
        for i in range(len(items) - 1, 0, -1):
            j = int(self.random() * (i + 1))
            items[i], items[j] = items[j], items[i]

    def choice(self, items):
        return items[int(self.random() * len(items))]

    def sample(self, items, count):
        left = list(items)
        picked = []
        for i in range(count):
            picked.append(left.pop(int(self.random() * len(left))))
        return picked


def describe(state):
    units = []
    for row, col, unit in state.board.units():
        units.append({
            "tile": [row, col],
            "id": unit.unit_id,
            "owner": unit.owner,
            "card_id": unit.card_id,
            "strength": unit.strength,
            "vitalized": unit.vitalized,
            "disabled": unit.disabled,
        })
    players = []
    for player in state.players:
        players.append({
            "base_health": player.base_health,
            "mana": player.mana,
            "max_mana": player.max_mana,
            "hand": list(player.hand),
            "deck": [[entry.card_id, entry.weight] for entry in player.deck],
            "cycled_this_turn": player.cycled_this_turn,
        })
    actions = []
    for action in legal_actions(state):
        actions.append([action.kind, action.card_id, action.row, action.col])
    return {
        "units": units,
        "players": players,
        "current_player": state.current_player,
        "turn": state.turn,
        "winner": state.winner,
        "frontlines": [frontline(state, 0), frontline(state, 1)],
        "legal_actions": actions,
    }


def record_game(seed, cards):
    """Play random moves. Returns the moves, and the state after each one."""
    rng = random.Random(seed)
    first_player = rng.randrange(2)
    state = GameState(seed, cards, first_player)
    state.rng = RecordingRandom(seed)
    decks = []
    for player in range(2):
        decks.append(pick_deck(seed, cards, rng))
        setup_deck(state, player, decks[player])

    steps = []
    states = [describe(state)]
    while state.winner is None and state.turn <= MAX_TURNS:
        action = rng.choice(legal_actions(state))
        apply_action(state, action)
        steps.append({"kind": action.kind, "card_id": action.card_id, "row": action.row, "col": action.col})
        states.append(describe(state))
    game = {"first_player": first_player, "decks": decks, "random_numbers": state.rng.numbers, "steps": steps}
    return game, states


@pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")
def test_rust_replays_python_games_exactly():
    cards = rust_cards()
    games = []
    expected = []
    for seed in range(GAMES):
        game, states = record_game(seed, cards)
        games.append(game)
        expected.append(states)

    recording = {"card_file": str(CARD_FILE), "card_ids": sorted(cards), "games": games}
    command = [cargo_path(), "run", "--release", "--quiet", "--manifest-path", str(REPO / "rust" / "Cargo.toml"),
               "--bin", "replay"]
    result = subprocess.run(command, input=json.dumps(recording), capture_output=True, text=True)
    assert result.returncode == 0, result.stderr
    replayed = json.loads(result.stdout)

    assert len(replayed) == GAMES
    for i in range(GAMES):
        assert len(replayed[i]) == len(expected[i])
        for step in range(len(expected[i])):
            assert replayed[i][step] == expected[i][step], f"game {i} differs after step {step}"
