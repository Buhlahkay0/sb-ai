import random

from flask import Flask, jsonify, request

from agents.random_agent import RandomAgent
from engine.describe import describe
from engine.rules import apply_action, find_action
from engine.serialize import state_to_dict
from engine.setup import new_game

DECK = "starter"
HUMAN = 0
PORT = 5050

app = Flask(__name__)
games = {}


class Game:
    def __init__(self, mode, seed):
        self.mode = mode
        self.seed = seed
        self.state = new_game(seed, DECK)
        self.agents = {}
        if mode == "human_vs_ai":
            self.viewer = HUMAN
            self.agents[1] = RandomAgent(seed)
        else:
            self.viewer = None
            self.agents[0] = RandomAgent(seed)
            self.agents[1] = RandomAgent(seed + 1)


def play_move(game, action):
    player = game.state.current_player
    text = describe(game.state, action)
    apply_action(game.state, action)
    return {"player": player, "text": text}


def play_ai_moves(game):
    log = []
    while game.state.winner is None and game.state.current_player in game.agents:
        agent = game.agents[game.state.current_player]
        log.append(play_move(game, agent.choose_action(game.state)))
    return log


def game_data(game_id, game, log):
    return {
        "game_id": game_id,
        "mode": game.mode,
        "seed": game.seed,
        "state": state_to_dict(game.state, game.viewer),
        "log": log,
    }


def error(message, status):
    return jsonify({"error": message}), status


@app.post("/api/games")
def create_game():
    mode = request.json.get("mode")
    if mode not in ["human_vs_ai", "ai_vs_ai"]:
        return error("Unknown game mode", 400)

    game_id = str(len(games) + 1)
    game = Game(mode, random.randrange(1000000))
    games[game_id] = game

    log = []
    if mode == "human_vs_ai":
        log = play_ai_moves(game)
    return jsonify(game_data(game_id, game, log))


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

    log = [play_move(game, action)]
    log.extend(play_ai_moves(game))
    return jsonify(game_data(game_id, game, log))


@app.post("/api/games/<game_id>/step")
def step_game(game_id):
    game = games.get(game_id)
    if game is None:
        return error("No such game", 404)
    if game.mode != "ai_vs_ai":
        return error("Only AI vs AI games can be stepped", 400)

    log = []
    if game.state.winner is None:
        agent = game.agents[game.state.current_player]
        log.append(play_move(game, agent.choose_action(game.state)))
    return jsonify(game_data(game_id, game, log))


if __name__ == "__main__":
    app.run(port=PORT, debug=True)
