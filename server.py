import itertools
import random

from flask import Flask, jsonify, request

from agents.registry import make_agent
from agents.rust_game import (
    DEFAULT_BASE_HEALTH,
    DEFAULT_LEVEL,
    MAX_BASE_HEALTH,
    MAX_LEVEL,
    RUST_AGENTS,
    RustGame,
)
from engine.setup import deck_names

DEFAULT_DECK = "starter"
DEFAULT_THINK_TIME = 1.0
MAX_THINK_TIME = 120
DEFAULT_WORKERS = 6
MAX_WORKERS = 16
# Every game is its own Rust program, so the oldest one closes when there are more than this
MAX_GAMES = 10
PORT = 5050

app = Flask(__name__)
games = {}
game_numbers = itertools.count(1)


class WebGame:
    """What the page needs to know about a game. The Rust program holds the game itself and picks the AI's moves."""

    def __init__(self, mode, seed, agent_names, decks, game):
        self.mode = mode
        self.seed = seed
        self.agent_names = agent_names
        self.decks = decks
        self.game = game


def web_deck_names():
    # The test deck's cards are made up, so only the Python engine has them
    return [name for name in deck_names() if name != "test"]


def new_agent(name, think_time, workers):
    """A name of None means the human."""
    if name is None:
        return None
    return make_agent(name, 0, seconds=think_time, workers=workers)


def reply(game_id, web_game, answer):
    if "error" in answer:
        return error(answer["error"], 400)
    return jsonify({
        "game_id": game_id,
        "mode": web_game.mode,
        "seed": web_game.seed,
        "agents": web_game.agent_names,
        "decks": web_game.decks,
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
    return jsonify({"agents": RUST_AGENTS})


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
        if name is not None and name not in RUST_AGENTS:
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

    seed = random.randrange(1000000)
    agents = [new_agent(name, think_time, workers) for name in agent_names]
    try:
        rust_game = RustGame(seed, agents, decks, card_level, base_health, first_player)
    except ValueError as problem:
        return error(str(problem), 400)
    game_id = str(next(game_numbers))
    web_game = WebGame(mode, seed, agent_names, decks, rust_game)
    games[game_id] = web_game
    if len(games) > MAX_GAMES:
        oldest = next(iter(games))
        games.pop(oldest).game.stop()
    return reply(game_id, web_game, web_game.game.start())


@app.get("/api/games/<game_id>")
def get_game(game_id):
    web_game = games.get(game_id)
    if web_game is None:
        return error("No such game", 404)
    return reply(game_id, web_game, web_game.game.ask("look"))


@app.post("/api/games/<game_id>/action")
def take_action(game_id):
    web_game = games.get(game_id)
    if web_game is None:
        return error("No such game", 404)

    body = request.json
    answer = web_game.game.ask("act", kind=body.get("kind"), card_id=body.get("card_id"), row=body.get("row"),
                               col=body.get("col"))
    return reply(game_id, web_game, answer)


@app.post("/api/games/<game_id>/step")
def step_game(game_id):
    web_game = games.get(game_id)
    if web_game is None:
        return error("No such game", 404)
    return reply(game_id, web_game, web_game.game.ask("step"))


if __name__ == "__main__":
    app.run(port=PORT, debug=True)
