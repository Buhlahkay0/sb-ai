import json
import random

from agents.rust_agent import RustAgent
from agents.rust_program import PROGRAMS, RustProgram
from engine.setup import DATA_FOLDER, DECK_SIZE

CARD_FILE = DATA_FOLDER / "all_cards.json"
GUESS_FILE = DATA_FOLDER / "deck_guess.json"
# The AIs that can play in the Rust engine
RUST_AGENTS = ["rust", "random"]
DEFAULT_LEVEL = 5
MAX_LEVEL = 5
DEFAULT_BASE_HEALTH = 20
MAX_BASE_HEALTH = 100


class RustGame:
    """A game played completely by the Rust engine, with every finished card. The web page and tournaments use this.

    agents and decks have one entry per seat. The agents only say which AI plays and its settings, because Rust picks
    the moves. An agent of None means a human. Card level and base health are the same for both players.
    """

    def __init__(self, seed, agents, decks, card_level=DEFAULT_LEVEL, base_health=DEFAULT_BASE_HEALTH,
                 first_player=None):
        if first_player is None:
            first_player = random.Random(seed).randrange(2)
        self.setup = {
            "card_file": str(CARD_FILE),
            "seed": seed,
            "first_player": first_player,
            "decks": [load_deck(deck, card_level) for deck in decks],
            "base_health": base_health,
            "agents": [describe_agent(agent, card_level) for agent in agents],
        }
        self.program = RustProgram(PROGRAMS / "game")

    def start(self):
        return self.program.ask(self.setup)

    def ask(self, request_name, **details):
        return self.program.ask({"request": request_name, **details})

    def stop(self):
        self.program.stop()


def describe_agent(agent, card_level):
    if agent is None:
        return None
    if isinstance(agent, RustAgent):
        settings = {"name": "rust", **agent.settings()}
        if agent.guess_deck:
            settings["deck_guess"] = load_deck_guess(agent.guess_level or card_level)
        return settings
    return {"name": "random"}


def load_deck_guess(level):
    """How to guess the opponent's deck, and the cards that could be in it. Unfinished cards are left out."""
    with open(CARD_FILE) as file:
        cards = json.load(file)
    with open(GUESS_FILE) as file:
        settings = json.load(file)
    settings["cards"] = []
    for name, card in cards.items():
        if not card.get("token") and is_finished(card):
            settings["cards"].append(f"{name}:{level}")
    return settings


def is_finished(card):
    return "ability" not in card or "ability_id" in card


def load_deck(deck, card_level):
    """The deck's cards with their levels, like "doppelbocks:3". Cards that don't say get card_level."""
    with open(CARD_FILE) as file:
        cards = json.load(file)
    with open(DATA_FOLDER / "decks" / f"{deck}.json") as file:
        card_ids = json.load(file)["cards"]
    if len(card_ids) != DECK_SIZE:
        raise ValueError(f"The {deck} deck has {len(card_ids)} cards, but it needs {DECK_SIZE}")

    with_levels = []
    for card_id in card_ids:
        name, colon, level = card_id.partition(":")
        if colon == "":
            level = str(card_level)
        if name not in cards or cards[name].get("token"):
            raise ValueError(f"The {deck} deck has an unknown card: {name}")
        if level not in ["1", "2", "3", "4", "5"]:
            raise ValueError(f"The {deck} deck needs a level from 1 to {MAX_LEVEL} for {name}, not {level}")
        if not is_finished(cards[name]):
            raise ValueError(f"The {deck} deck has {cards[name]['name']}, which isn't in the Rust engine yet")
        with_levels.append(f"{name}:{level}")
    return with_levels
