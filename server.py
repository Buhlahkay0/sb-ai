import itertools
import json
import random

from flask import Flask, jsonify, request

from agents.rust_agent import DEFAULT_EXPLORATION, DEFAULT_PLAYOUT
from agents.rust_program import PROGRAMS, RustProgram
from engine.setup import DATA_FOLDER, DECK_SIZE, deck_names

AGENTS = ["rust", "random"]
DEFAULT_DECK = "starter"
DEFAULT_THINK_TIME = 1.0
MAX_THINK_TIME = 120
DEFAULT_WORKERS = 6
MAX_WORKERS = 16
DEFAULT_BASE_HEALTH = 20
MAX_BASE_HEALTH = 100
DEFAULT_LEVEL = 5
MAX_LEVEL = 5
CARD_FILE = DATA_FOLDER / "all_cards.json"
# Every game is its own Rust program, so the oldest one closes when there are more than this
MAX_GAMES = 10
PORT = 5050

app = Flask(__name__)
games = {}
game_numbers = itertools.count(1)


class Game:
    """The Rust program holds the game and picks the AI's moves. This starts it and passes messages along."""

    def __init__(self, mode, seed, agent_names, think_time, first_player, decks, card_level, base_health, workers):
        """agent_names and decks have one entry per seat. An agent name of None means the human."""
        deck_lists = [load_deck(deck, card_level) for deck in decks]
        self.mode = mode
        self.seed = seed
        self.agent_names = agent_names
        self.decks = decks
        self.program = RustProgram(PROGRAMS / "game")

        if first_player is None:
            first_player = random.Random(seed).randrange(2)
        self.setup = {
            "card_file": str(CARD_FILE),
            "seed": seed,
            "first_player": first_player,
            "decks": deck_lists,
            "base_health": base_health,
            "agents": agent_names,
            "think_time": think_time,
            "cores": workers,
            "playout": DEFAULT_PLAYOUT,
            "exploration": DEFAULT_EXPLORATION,
        }

    def start(self):
        return self.program.ask(self.setup)

    def ask(self, request_name, **details):
        return self.program.ask({"request": request_name, **details})


def web_deck_names():
    # The test deck's cards are made up, so only the Python engine has them
    return [name for name in deck_names() if name != "test"]


def load_deck(deck, card_level):
    """The deck's cards with their levels, like "doppelbocks:3". Cards that don't say get the level from the page."""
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
        if "ability" in cards[name] and "ability_id" not in cards[name]:
            raise ValueError(f"The {deck} deck has {cards[name]['name']}, which isn't in the Rust engine yet")
        with_levels.append(f"{name}:{level}")
    return with_levels


def reply(game_id, game, answer):
    if "error" in answer:
        return error(answer["error"], 400)
    return jsonify({
        "game_id": game_id,
        "mode": game.mode,
        "seed": game.seed,
        "agents": game.agent_names,
        "decks": game.decks,
        "state": answer["state"],
        "events": answer["events"],
    })


def error(message, status):
    return jsonify({"error": message}), status


@app.errorhandler(RuntimeError)
def rust_problem(problem):
    return error(str(problem), 500)


@app.get("/api/agents")
def list_agents():
    return jsonify({"agents": AGENTS})


@app.get("/api/decks")
def list_decks():
    return jsonify({"decks": web_deck_names(), "default": DEFAULT_DECK})


@app.post("/api/games")
def create_game():
    body = request.json
    mode = body.get("mode")
    if mode == "human_vs_ai":
        agent_names = [None, body.get("opponent", "random")]
    elif mode == "ai_vs_ai":
        agent_names = body.get("players", ["random", "random"])
    else:
        return error("Unknown game mode", 400)

    for name in agent_names:
        if name is not None and name not in AGENTS:
            return error(f"Unknown AI: {name}", 400)

    think_time = body.get("think_time", DEFAULT_THINK_TIME)
    if not isinstance(think_time, (int, float)) or think_time <= 0 or think_time > MAX_THINK_TIME:
        return error(f"Thinking time must be between 0 and {MAX_THINK_TIME} seconds", 400)

    workers = body.get("workers", DEFAULT_WORKERS)
    if not isinstance(workers, int) or workers < 1 or workers > MAX_WORKERS:
        return error(f"Cores must be a whole number from 1 to {MAX_WORKERS}", 400)

    # These two are the same for both players
    card_level = body.get("card_level", DEFAULT_LEVEL)
    if not isinstance(card_level, int) or card_level < 1 or card_level > MAX_LEVEL:
        return error(f"Card level must be a whole number from 1 to {MAX_LEVEL}", 400)
    base_health = body.get("base_health", DEFAULT_BASE_HEALTH)
    if not isinstance(base_health, int) or base_health < 1 or base_health > MAX_BASE_HEALTH:
        return error(f"Base health must be a whole number from 1 to {MAX_BASE_HEALTH}", 400)

    # No first_player value means random
    first_player = body.get("first_player")
    if first_player is not None and first_player not in [0, 1]:
        return error("First player must be 0 or 1", 400)

    # One deck per seat. Seat 0 is the human in human vs AI games.
    decks = body.get("decks", [DEFAULT_DECK, DEFAULT_DECK])
    if not isinstance(decks, list) or len(decks) != 2:
        return error("Choose a deck for each side", 400)
    for deck in decks:
        if deck not in web_deck_names():
            return error(f"Unknown deck: {deck}", 400)

    game_id = str(next(game_numbers))
    try:
        game = Game(mode, random.randrange(1000000), agent_names, think_time, first_player, decks, card_level,
                    base_health, workers)
    except ValueError as problem:
        return error(str(problem), 400)
    games[game_id] = game
    if len(games) > MAX_GAMES:
        oldest = next(iter(games))
        games.pop(oldest).program.stop()
    return reply(game_id, game, game.start())


@app.get("/api/games/<game_id>")
def get_game(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)
    return reply(game_id, game, game.ask("look"))


@app.post("/api/games/<game_id>/action")
def take_action(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)

    body = request.json
    answer = game.ask("act", kind=body.get("kind"), card_id=body.get("card_id"), row=body.get("row"),
                      col=body.get("col"))
    return reply(game_id, game, answer)


@app.post("/api/games/<game_id>/step")
def step_game(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)
    return reply(game_id, game, game.ask("step"))


if __name__ == "__main__":
    app.run(port=PORT, debug=True)
