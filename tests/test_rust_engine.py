"""Plays random games in Python, replays them in the Rust engine, and checks that every step comes out the same."""
import json
import random
import shutil
import subprocess
from pathlib import Path
from types import SimpleNamespace

import pytest

from agents.ismcts_agent import ISMCTSAgent
from engine.belief import determinize
from engine.cards import load_cards
from engine.draw import setup_deck
from engine.frontline import frontline
from engine.rules import apply_action, legal_actions
from engine.setup import DECK_SIZE, load_deck
from engine.state import GameState

GAMES = 300
# Copying a game is slow in Python, so only guess the hidden cards after every fifth action
GUESS_EVERY = 5
# Every event holds a copy of the board, so only record them in every fifth game
EVENTS_EVERY = 5
MAX_TURNS = 60
SEARCHES = 12
SEARCH_ITERATIONS = 200
REPO = Path(__file__).parent.parent
CARD_FILE = REPO / "data" / "cards.json"


def cargo_path():
    """Rust's installer puts cargo in the home folder, which isn't always on the PATH."""
    found = shutil.which("cargo")
    if found is None and (Path.home() / ".cargo" / "bin" / "cargo").exists():
        found = str(Path.home() / ".cargo" / "bin" / "cargo")
    return found


def pick_deck(seed, cards, rng):
    """Swarm in half the games, and 12 random cards in the other half."""
    if seed % 2 == 0:
        return load_deck(REPO / "data" / "decks" / "swarm.json", cards)
    playable = []
    for card_id in sorted(cards):
        if not cards[card_id].token:
            playable.append(card_id)
    return rng.sample(playable, DECK_SIZE)


class RustRandom(random.Random):
    """A copy of the random number generator in rust/src/rng.rs, so both engines get the same luck from the same seed."""

    def __init__(self, seed=0):
        super().__init__()
        self.counter = seed

    def random(self):
        self.counter = (self.counter + 0x9E3779B97F4A7C15) % 2 ** 64
        bits = self.counter
        bits = (bits ^ (bits >> 30)) * 0xBF58476D1CE4E5B9 % 2 ** 64
        bits = (bits ^ (bits >> 27)) * 0x94D049BB133111EB % 2 ** 64
        bits = bits ^ (bits >> 31)
        return (bits >> 11) / 2 ** 53

    # Python uses these two when it copies a game
    def getstate(self):
        return self.counter

    def setstate(self, counter):
        self.counter = counter

    def randrange(self, count):
        return int(self.random() * count)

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


def describe_deck(deck):
    return [[entry.card_id, entry.weight] for entry in deck]


def describe_guess(state, player, rng):
    world = determinize(state, player, rng)
    players = []
    for guessed in world.players:
        players.append({"hand": list(guessed.hand), "deck": describe_deck(guessed.deck)})
    return players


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
            "deck": describe_deck(player.deck),
            "cycled_this_turn": player.cycled_this_turn,
        })
    actions = []
    for action in legal_actions(state):
        actions.append(describe_action(action))
    return {
        "units": units,
        "players": players,
        "current_player": state.current_player,
        "turn": state.turn,
        "winner": state.winner,
        "frontlines": [frontline(state, 0), frontline(state, 1)],
        "legal_actions": actions,
        "random_counter": state.rng.counter,
    }


def describe_events(events):
    """Python's events, with the two differences Rust's have."""
    if events[0]["kind"] == "cast" and events[0]["card_id"] == "broken_truce":
        # Python counts destroying a unit as damage
        events[1]["kind"] = "destroy"
        del events[1]["amount"]
    for event in events:
        for row in event["board"]:
            for unit in row:
                if unit is not None:
                    # Python doesn't have these statuses
                    unit.update({"poisoned": False, "frozen": False, "confused": False})
    return events


def describe_action(action):
    return [action.kind, action.card_id, action.row, action.col]


def start_game(seed, cards):
    """Returns the starting state, and what Rust needs to set up the same game."""
    rng = random.Random(seed)
    first_player = rng.randrange(2)
    state = GameState(seed, cards, first_player)
    state.rng = RustRandom(seed)
    decks = []
    for player in range(2):
        decks.append(pick_deck(seed, cards, rng))
        setup_deck(state, player, decks[player])
    return state, {"seed": seed, "guess_seed": seed + GAMES, "first_player": first_player, "decks": decks, "steps": []}


def play_random_move(state, game, rng):
    action = rng.choice(legal_actions(state))
    apply_action(state, action)
    game["steps"].append({"kind": action.kind, "card_id": action.card_id, "row": action.row, "col": action.col})


def record_game(seed, cards):
    """Play random moves to the end. Returns the game for Rust to replay, and the state after each move."""
    state, game = start_game(seed, cards)
    rng = random.Random(seed)
    guess_rng = RustRandom(game["guess_seed"])
    state.record_events = seed % EVENTS_EVERY == 0
    game["record_events"] = state.record_events
    states = [describe(state)]
    while state.winner is None and state.turn <= MAX_TURNS:
        play_random_move(state, game, rng)
        description = describe(state)
        if state.record_events:
            description["events"] = describe_events(state.events)
        if len(states) % GUESS_EVERY == 0:
            # Take turns guessing from each player's side
            guess_for = len(states) % 2
            game["steps"][-1]["guess_for"] = guess_for
            description["guess"] = describe_guess(state, guess_for, guess_rng)
        states.append(description)
    return game, states


class RememberingAgent(ISMCTSAgent):
    """Keeps its votes, so they can be compared and not just the move it chose."""
    votes = {}

    def collect_votes(self, state, player, start):
        self.votes = super().collect_votes(state, player, start)
        return self.votes


def search_positions(cards):
    """Where to search, as a game's seed and how many random moves to play first.
    Half are spread through different games. The other half are right before a winning move, which the AI should take.
    """
    spread_out = []
    before_a_win = []
    seed = 0
    while len(spread_out) < SEARCHES or len(before_a_win) < SEARCHES:
        state, game = start_game(seed, cards)
        rng = random.Random(seed)
        while state.winner is None:
            mover = state.current_player
            play_random_move(state, game, rng)
        moves = len(game["steps"])
        if len(spread_out) < SEARCHES:
            spread_out.append((seed, moves * seed // SEARCHES))
        if state.winner == mover and len(before_a_win) < SEARCHES:
            before_a_win.append((seed, moves - 1))
        seed += 1
    return spread_out + before_a_win


def search_in_python(state, seed, iterations, playout="random"):
    agent = RememberingAgent(iterations=iterations, playout_policy=playout)
    agent.rng = RustRandom(seed)
    chosen = agent.choose_action(state)
    votes = []
    for key in agent.votes:
        votes.append([list(key), agent.votes[key]])
    return {"chosen": describe_action(chosen), "votes": votes, "random_counter": agent.rng.counter}


def record_search(seed, cards, moves, iterations):
    """Play some random moves and then search once. Returns the game for Rust to replay, and what Python's search did."""
    state, game = start_game(seed, cards)
    rng = random.Random(seed)
    for i in range(moves):
        play_random_move(state, game, rng)

    game["search_seed"] = seed
    game["search_iterations"] = iterations
    return game, search_in_python(state, seed, iterations)


def replay_in_rust(games, cards):
    recording = {"card_file": str(CARD_FILE), "card_ids": sorted(cards), "games": games}
    command = [cargo_path(), "run", "--release", "--quiet", "--manifest-path", str(REPO / "rust" / "Cargo.toml"),
               "--bin", "replay"]
    result = subprocess.run(command, input=json.dumps(recording), capture_output=True, text=True)
    assert result.returncode == 0, result.stderr
    replayed = json.loads(result.stdout)
    assert len(replayed) == len(games)
    return replayed


@pytest.fixture
def same_luck(monkeypatch):
    """Guessed worlds make their own random numbers, so those need to match Rust's too."""
    monkeypatch.setattr("engine.belief.random", SimpleNamespace(Random=RustRandom))


@pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")
def test_rust_replays_python_games_exactly():
    cards = load_cards(CARD_FILE)
    games = []
    expected = []
    for seed in range(GAMES):
        game, states = record_game(seed, cards)
        games.append(game)
        expected.append(states)

    replayed = replay_in_rust(games, cards)
    for i in range(GAMES):
        assert len(replayed[i]) == len(expected[i])
        for step in range(len(expected[i])):
            assert replayed[i][step] == expected[i][step], f"game {i} differs after step {step}"


@pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")
def test_rust_search_votes_exactly_like_python(same_luck):
    cards = load_cards(CARD_FILE)
    games = []
    expected = []
    for seed, moves in search_positions(cards):
        game, search = record_search(seed, cards, moves, SEARCH_ITERATIONS)
        games.append(game)
        expected.append(search)

    replayed = replay_in_rust(games, cards)
    for i in range(len(games)):
        assert replayed[i][-1] == expected[i], f"search {i} differs"


@pytest.mark.skipif(cargo_path() is None, reason="Rust is not installed")
def test_rust_only_tests_pass():
    command = [cargo_path(), "test", "--release", "--quiet", "--manifest-path", str(REPO / "rust" / "Cargo.toml")]
    result = subprocess.run(command, capture_output=True, text=True)
    assert result.returncode == 0, result.stdout + result.stderr
