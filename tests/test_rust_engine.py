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
from engine.setup import DECK_SIZE
from engine.state import GameState

GAMES = 300
MAX_TURNS = 60
REPO = Path(__file__).parent.parent
CARD_FILE = REPO / "data" / "cards.json"


def cargo_path():
    """Rust's installer puts cargo in the home folder, which isn't always on the PATH."""
    found = shutil.which("cargo")
    if found is None and (Path.home() / ".cargo" / "bin" / "cargo").exists():
        found = str(Path.home() / ".cargo" / "bin" / "cargo")
    return found


def simple_cards():
    """The cards the Rust engine can play so far: units and structures without an ability."""
    cards = load_cards(CARD_FILE)
    simple = {}
    for card_id in cards:
        card = cards[card_id]
        if card.card_type != "spell" and card.ability_id is None and not card.token:
            simple[card_id] = card
    return simple


def possible_actions(state):
    # The Rust engine can't cycle yet
    actions = []
    for action in legal_actions(state):
        if action.kind != "cycle":
            actions.append(action)
    return actions


def describe(state):
    units = []
    for row, col, unit in state.board.units():
        units.append([row, col, unit.owner, unit.card_id, unit.strength, unit.unit_id])
    players = []
    for player in state.players:
        players.append({
            "base_health": player.base_health,
            "mana": player.mana,
            "max_mana": player.max_mana,
            "hand": list(player.hand),
        })
    actions = []
    for action in possible_actions(state):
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
    """Play random moves with random decks. Returns the moves, and the state after each one."""
    rng = random.Random(seed)
    first_player = rng.randrange(2)
    state = GameState(seed, cards, first_player)
    for player in range(2):
        setup_deck(state, player, rng.sample(sorted(cards), DECK_SIZE))

    game = {"first_player": first_player, "hands": [list(state.players[0].hand), list(state.players[1].hand)], "steps": []}
    states = [describe(state)]
    while state.winner is None and state.turn <= MAX_TURNS:
        action = rng.choice(possible_actions(state))
        player = state.players[state.current_player]
        held = len(player.hand)
        apply_action(state, action)
        step = {"kind": action.kind, "card_id": action.card_id, "row": action.row, "col": action.col}
        if action.kind == "end_turn":
            step["drawn"] = player.hand[held:]
        game["steps"].append(step)
        states.append(describe(state))
    return game, states


@pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")
def test_rust_replays_python_games_exactly():
    cards = simple_cards()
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
