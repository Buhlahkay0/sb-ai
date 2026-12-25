import random

from flask import Flask, jsonify, request

from agents.registry import AGENTS, make_agent
from agents.rust_agent import RUST_AGENTS, rust_can_play
from engine.rules import apply_action, find_action
from engine.serialize import events_for_viewer, state_to_dict
from engine.setup import deck_names, new_game

DEFAULT_DECK = "starter"
DEFAULT_THINK_TIME = 1.0
MAX_THINK_TIME = 120
# Processes an AI may search with at once. 1 turns multiprocessing off.
DEFAULT_WORKERS = 6
MAX_WORKERS = 16
HUMAN = 0
PORT = 5050

app = Flask(__name__)
games = {}


class Game:
    def __init__(self, mode, seed, agent_names, think_time, worlds, first_player, decks, workers):
        """agent_names and decks have one entry per seat. An agent name of None means the human."""
        self.mode = mode
        self.seed = seed
        self.agent_names = agent_names
        self.decks = decks
        self.state = new_game(seed, decks, first_player)
        self.state.record_events = True
        self.viewer = None
        if mode == "human_vs_ai":
            self.viewer = HUMAN

        self.agents = {}
        for seat in range(2):
            name = agent_names[seat]
            if name is not None:
                self.agents[seat] = make_agent(name, seed + seat, think_time, worlds, workers)


def play_ai_moves(game):
    events = []
    while game.state.winner is None and game.state.current_player in game.agents:
        agent = game.agents[game.state.current_player]
        events.extend(apply_action(game.state, agent.choose_action(game.state)))
    return events


def game_data(game_id, game, events):
    return {
        "game_id": game_id,
        "mode": game.mode,
        "seed": game.seed,
        "agents": game.agent_names,
        "decks": game.decks,
        "state": state_to_dict(game.state, game.viewer),
        "events": events_for_viewer(events, game.viewer),
    }


def error(message, status):
    return jsonify({"error": message}), status


@app.get("/api/agents")
def list_agents():
    return jsonify({"agents": list(AGENTS)})


@app.get("/api/decks")
def list_decks():
    return jsonify({"decks": deck_names(), "default": DEFAULT_DECK})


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

    # No worlds value means "automatic": MCTS picks how many worlds fit in its thinking time
    worlds = body.get("worlds")
    if worlds is not None and (not isinstance(worlds, int) or worlds < 1 or worlds > 1000):
        return error("Worlds must be a whole number from 1 to 1000", 400)

    workers = body.get("workers", DEFAULT_WORKERS)
    if not isinstance(workers, int) or workers < 1 or workers > MAX_WORKERS:
        return error(f"Cores must be a whole number from 1 to {MAX_WORKERS}", 400)

    # No first_player value means random
    first_player = body.get("first_player")
    if first_player is not None and first_player not in [0, 1]:
        return error("First player must be 0 or 1", 400)

    # One deck per seat. Seat 0 is the human in human vs AI games.
    decks = body.get("decks", [DEFAULT_DECK, DEFAULT_DECK])
    if not isinstance(decks, list) or len(decks) != 2:
        return error("Choose a deck for each side", 400)
    uses_rust = any(name in RUST_AGENTS for name in agent_names)
    for deck in decks:
        if deck not in deck_names():
            return error(f"Unknown deck: {deck}", 400)
        if uses_rust and not rust_can_play(deck):
            return error(f"The Rust AI can't play the {deck} deck yet. Choose swarm for both sides.", 400)

    game_id = str(len(games) + 1)
    game = Game(mode, random.randrange(1000000), agent_names, think_time, worlds, first_player, decks, workers)
    games[game_id] = game

    events = []
    if mode == "human_vs_ai":
        events = play_ai_moves(game)
    return jsonify(game_data(game_id, game, events))


@app.get("/api/games/<game_id>")
def get_game(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)
    return jsonify(game_data(game_id, game, []))


@app.post("/api/games/<game_id>/action")
def take_action(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)
    if game.mode != "human_vs_ai" or game.state.current_player != HUMAN:
        return error("It's not your turn", 400)

    body = request.json
    action = find_action(game.state, body.get("kind"), body.get("card_id"), body.get("row"), body.get("col"))
    if action is None:
        return error("That move isn't allowed", 400)

    events = apply_action(game.state, action)
    events.extend(play_ai_moves(game))
    return jsonify(game_data(game_id, game, events))


@app.post("/api/games/<game_id>/step")
def step_game(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)
    if game.mode != "ai_vs_ai":
        return error("Only AI vs AI games can be stepped", 400)

    events = []
    if game.state.winner is None:
        agent = game.agents[game.state.current_player]
        events = apply_action(game.state, agent.choose_action(game.state))
    return jsonify(game_data(game_id, game, events))


if __name__ == "__main__":
    app.run(port=PORT, debug=True)
