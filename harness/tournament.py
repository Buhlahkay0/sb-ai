import argparse
import csv
import datetime
import math
import subprocess
import time
from concurrent.futures import ProcessPoolExecutor, ThreadPoolExecutor
from functools import partial
from pathlib import Path

from agents.mcts_agent import EXPLORATION
from agents.playouts import PLAYOUT_POLICIES
from agents.registry import AGENTS, make_agent
from agents.rust_agent import DEFAULT_EXPLORATION, DEFAULT_PLAYOUT, PLAYOUTS_IN_RUST
from agents.rust_game import (
    DEFAULT_BASE_HEALTH,
    DEFAULT_LEVEL,
    MAX_BASE_HEALTH,
    MAX_LEVEL,
    RUST_AGENTS,
    RustGame,
    load_deck,
)
from engine.rules import apply_action
from engine.setup import deck_names, new_game

DECK = "starter"
MAX_TURNS = 50

RESULT_COLUMNS = [
    "date", "commit",
    "agent_a", "iterations_a", "seconds_a", "worlds_a", "deck_a",
    "playout_a", "greedy_chance_a", "cutoff_a", "exploration_a", "trees_a", "guess_deck_a", "guess_level_a",
    "agent_b", "iterations_b", "seconds_b", "worlds_b", "deck_b",
    "playout_b", "greedy_chance_b", "cutoff_b", "exploration_b", "trees_b", "guess_deck_b", "guess_level_b",
    "engine", "card_level", "base_health", "cores", "games", "first_seed",
    "a_wins", "b_wins", "unfinished", "a_win_rate", "margin", "elo_difference",
    "first_player_wins", "average_turns", "seconds_per_game",
]


def play_game(seat_agents, seed, seat_decks=None):
    """seat_agents[0] plays seat 0 and seat_agents[1] plays seat 1. seat_decks works the same way.

    A game that passes MAX_TURNS stops with no winner, so a stuck game can't hang the tournament.
    """
    if seat_decks is None:
        seat_decks = [DECK, DECK]
    state = new_game(seed, seat_decks)
    first_player = state.current_player
    while state.winner is None and state.turn <= MAX_TURNS:
        agent = seat_agents[state.current_player]
        apply_action(state, agent.choose_action(state))
    return {"winner": state.winner, "turns": state.turn, "first_player": first_player}


def by_seat(a, b, a_seat):
    if a_seat == 0:
        return [a, b]
    return [b, a]


def play_match_game(make_a, make_b, seed, a_seat, deck_a, deck_b):
    """Play one game of a match with agent A in seat `a_seat`. Each agent keeps its own deck."""
    seat_agents = by_seat(make_a(seed), make_b(seed + 1), a_seat)
    start = time.perf_counter()
    game = play_game(seat_agents, seed, by_seat(deck_a, deck_b, a_seat))
    game["seconds"] = time.perf_counter() - start
    game["a_seat"] = a_seat
    return game


def play_rust_match_game(agent_a, agent_b, seed, a_seat, deck_a, deck_b, card_level, base_health):
    """The same as play_match_game, but the Rust engine plays the whole game."""
    start = time.perf_counter()
    game = RustGame(seed, by_seat(agent_a, agent_b, a_seat), by_seat(deck_a, deck_b, a_seat), card_level, base_health)
    try:
        game.start()
        result = game.ask("finish", max_turns=MAX_TURNS)
    finally:
        game.stop()
    result["first_player"] = game.setup["first_player"]
    result["seconds"] = time.perf_counter() - start
    result["a_seat"] = a_seat
    return result


def run_match(make_a, make_b, games, first_seed=0, deck_a=DECK, deck_b=DECK, jobs=1):
    """Play agent A against agent B in the Python engine, swapping seats every game. The same seeds always give the
    same results.

    With `jobs` above 1, that many games are played at the same time in separate processes. The results are
    exactly the same as with 1, just sooner. make_a and make_b must then be things another process can receive,
    like an agent class or a functools.partial of make_agent (not a function defined inside another function).
    """
    start = time.perf_counter()
    played = []
    if jobs > 1:
        with ProcessPoolExecutor(max_workers=jobs) as pool:
            waiting = []
            for i in range(games):
                waiting.append(pool.submit(play_match_game, make_a, make_b, first_seed + i, i % 2, deck_a, deck_b))
            for job in waiting:
                played.append(job.result())
    else:
        for i in range(games):
            played.append(play_match_game(make_a, make_b, first_seed + i, i % 2, deck_a, deck_b))
    return add_up(played, time.perf_counter() - start)


def run_rust_match(agent_a, agent_b, games, first_seed=0, deck_a=DECK, deck_b=DECK, jobs=1, card_level=DEFAULT_LEVEL,
                   base_health=DEFAULT_BASE_HEALTH):
    """The same as run_match, but in the Rust engine. Both agents have to be in RUST_AGENTS."""
    start = time.perf_counter()
    # Every game is already its own Rust program, so Python only needs threads to wait for them
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        waiting = []
        for i in range(games):
            waiting.append(pool.submit(play_rust_match_game, agent_a, agent_b, first_seed + i, i % 2, deck_a, deck_b,
                                       card_level, base_health))
        try:
            played = [job.result() for job in waiting]
        finally:
            # After a problem or Ctrl-C, don't start the games that are left
            pool.shutdown(wait=False, cancel_futures=True)
    return add_up(played, time.perf_counter() - start)


def add_up(played, match_seconds):
    results = {
        "games": len(played),
        "a_wins": 0,
        "b_wins": 0,
        "unfinished": 0,
        "first_player_wins": 0,
        "total_turns": 0,
        "total_seconds": 0,
        "match_seconds": match_seconds,
    }
    for game in played:
        results["total_seconds"] += game["seconds"]
        results["total_turns"] += game["turns"]
        if game["winner"] is None:
            results["unfinished"] += 1
        elif game["winner"] == game["a_seat"]:
            results["a_wins"] += 1
        else:
            results["b_wins"] += 1
        if game["winner"] == game["first_player"]:
            results["first_player_wins"] += 1
    return results


def margin_of_error(wins, games):
    """How far the win rate could be off from luck alone (a 95% confidence interval, as a fraction)."""
    rate = wins / games
    return 1.96 * math.sqrt(rate * (1 - rate) / games)


def elo_difference(results):
    """How many Elo rating points stronger A played than B. Unfinished games count as half a win, like a draw in chess.
    Returns None when one side won every game, because the formula has no finite answer then.
    """
    score = (results["a_wins"] + 0.5 * results["unfinished"]) / results["games"]
    if score == 0 or score == 1:
        return None
    return -400 * math.log10(1 / score - 1)


def agent_settings(agent):
    """The search settings an agent actually uses. Settings it doesn't have are None.
    When iterations are set they decide how long it thinks, so seconds no longer matter.
    The greedy chance only matters for greedy playouts.
    """
    settings = {"iterations": None, "seconds": None, "worlds": None, "cutoff": None, "greedy_chance": None,
                "exploration": None}
    for name in settings:
        if hasattr(agent, name):
            settings[name] = getattr(agent, name)
    settings["playout"] = getattr(agent, "playout_policy", None)
    settings["trees"] = None
    if hasattr(agent, "trees"):
        settings["trees"] = agent.tree_count()
    settings["guess_deck"] = getattr(agent, "guess_deck", None)
    settings["guess_level"] = getattr(agent, "guess_level", None)
    if settings["iterations"] is not None:
        settings["seconds"] = None
    if settings["playout"] != "greedy":
        settings["greedy_chance"] = None
    if not settings["guess_deck"]:
        settings["guess_level"] = None
    return settings


def describe(name, agent, deck):
    """A short label like "mcts (2000 it, 12 worlds, swarm deck)".
    Playouts and C only show when they aren't that agent's defaults.
    """
    settings = agent_settings(agent)
    defaults = agent_settings(make_agent(name, 0))
    parts = []
    if settings["iterations"] is not None:
        parts.append(f"{settings['iterations']} it")
    if settings["seconds"] is not None:
        parts.append(f"{settings['seconds']} s")
    if settings["trees"] is not None and settings["trees"] > 1:
        parts.append(f"{settings['trees']} trees")
    if hasattr(agent, "worlds"):
        if settings["worlds"] is None:
            parts.append("auto worlds")
        else:
            parts.append(f"{settings['worlds']} worlds")
    if settings["playout"] == "greedy" and settings["greedy_chance"] != 1:
        parts.append(f"greedy {settings['greedy_chance']}")
    elif settings["playout"] != defaults["playout"]:
        parts.append(settings["playout"])
    if settings["cutoff"] is not None:
        parts.append(f"cutoff {settings['cutoff']}")
    if settings["exploration"] != defaults["exploration"]:
        parts.append(f"exploration {settings['exploration']}")
    if settings["guess_deck"]:
        parts.append("guesses decks")
    if settings["guess_level"] is not None:
        parts.append(f"expects level {settings['guess_level']}")
    parts.append(f"{deck} deck")
    return f"{name} ({', '.join(parts)})"


def print_results(label_a, label_b, results):
    games = results["games"]
    a_rate = results["a_wins"] / games
    margin = margin_of_error(results["a_wins"], games)
    print(f"A: {label_a}")
    print(f"B: {label_b}")
    print(f"{games} games")
    print(f"A won {results['a_wins']} ({100 * a_rate:.1f}% ± {100 * margin:.1f}%)")
    print(f"B won {results['b_wins']}")
    if results["unfinished"] > 0:
        print(f"unfinished (over {MAX_TURNS} turns): {results['unfinished']}")
    elo = elo_difference(results)
    if elo is None:
        print("Elo difference: too lopsided to estimate")
    else:
        print(f"Elo difference: {round(elo):+d} (positive means A is stronger)")
    print(f"first player won {100 * results['first_player_wins'] / games:.0f}% of games")
    print(f"average game: {results['total_turns'] / games:.0f} turns, {results['total_seconds'] / games:.2f} seconds")
    print(f"whole match took {results['match_seconds']:.0f} seconds")


def git_commit():
    """The commit the code is on, marked "+uncommitted" if files have changed since. "unknown" outside git."""
    try:
        commit = subprocess.run(["git", "rev-parse", "--short", "HEAD"], capture_output=True, text=True, check=True)
        status = subprocess.run(["git", "status", "--porcelain"], capture_output=True, text=True, check=True)
    except (OSError, subprocess.CalledProcessError):
        return "unknown"
    label = commit.stdout.strip()
    if status.stdout.strip() != "":
        label += "+uncommitted"
    return label


def save_results(path, names, settings, decks, match_settings, results):
    """Add one row for this match to a CSV file, writing the column names first if the file is new.
    names, settings and decks are pairs: [A's, B's]. match_settings are the ones that are the same for both: the
    engine, card level, base health, cores and first seed.
    A file saved before new columns were added is rewritten with them, leaving the old rows blank there.
    """
    games = results["games"]
    elo = elo_difference(results)
    if elo is not None:
        elo = round(elo)
    row = {
        "date": datetime.datetime.now().isoformat(timespec="seconds"),
        "commit": git_commit(),
        **match_settings,
        "games": games,
        "a_wins": results["a_wins"],
        "b_wins": results["b_wins"],
        "unfinished": results["unfinished"],
        "a_win_rate": round(results["a_wins"] / games, 4),
        "margin": round(margin_of_error(results["a_wins"], games), 4),
        "elo_difference": elo,
        "first_player_wins": results["first_player_wins"],
        "average_turns": round(results["total_turns"] / games, 1),
        "seconds_per_game": round(results["total_seconds"] / games, 2),
    }
    for index, side in [(0, "a"), (1, "b")]:
        row[f"agent_{side}"] = names[index]
        row[f"iterations_{side}"] = settings[index]["iterations"]
        row[f"seconds_{side}"] = settings[index]["seconds"]
        row[f"worlds_{side}"] = settings[index]["worlds"]
        row[f"deck_{side}"] = decks[index]
        for setting in ["playout", "greedy_chance", "cutoff", "exploration", "trees", "guess_deck", "guess_level"]:
            row[f"{setting}_{side}"] = settings[index][setting]

    path = Path(path)
    is_new = not path.exists() or path.stat().st_size == 0
    if not is_new:
        add_missing_columns(path)
    with path.open("a", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=RESULT_COLUMNS)
        if is_new:
            writer.writeheader()
        writer.writerow(row)


def add_missing_columns(path):
    with path.open(newline="") as file:
        reader = csv.DictReader(file)
        old_rows = list(reader)
        old_columns = reader.fieldnames
    if old_columns == RESULT_COLUMNS:
        return
    with path.open("w", newline="") as file:
        writer = csv.DictWriter(file, fieldnames=RESULT_COLUMNS, restval="")
        writer.writeheader()
        for row in old_rows:
            writer.writerow(row)


def add_side_option(parser, name, kind, help_text, default=None, choices=None):
    """Add --NAME (sets both agents) plus --NAME-a and --NAME-b (set just one, and win over --NAME)."""
    parser.add_argument(f"--{name}", type=kind, default=default, choices=choices, help=f"{help_text} for both agents")
    parser.add_argument(f"--{name}-a", type=kind, choices=choices, help=f"{help_text} for agent A only")
    parser.add_argument(f"--{name}-b", type=kind, choices=choices, help=f"{help_text} for agent B only")


def side_value(args, name, side):
    one_side = getattr(args, f"{name}_{side}")
    if one_side is not None:
        return one_side
    return getattr(args, name)


def uses_rust(args):
    return args.agent_a in RUST_AGENTS and args.agent_b in RUST_AGENTS


def check_deck(deck, args):
    """Raises a ValueError if the engine for this match can't play the deck."""
    if uses_rust(args):
        load_deck(deck, args.card_level)
    else:
        new_game(0, deck)


def parse_args(argv=None):
    parser = argparse.ArgumentParser(
        prog="python -m harness.tournament",
        description="Play agent A against agent B, swapping seats every game, and report who is stronger. "
                    "Matches between rust and random use the Rust engine, and the rest use the Python one.",
    )
    parser.add_argument("agent_a", choices=list(AGENTS), help="agent A")
    parser.add_argument("agent_b", choices=list(AGENTS), help="agent B")
    parser.add_argument("--games", type=int, default=100, help="how many games to play (default 100)")
    add_side_option(parser, "iterations", int, "MCTS iterations per move (repeatable, overrides seconds)")
    add_side_option(parser, "seconds", float, "MCTS thinking time per move")
    add_side_option(parser, "worlds", int, "MCTS guessed worlds per move (leave out for auto)")
    add_side_option(parser, "deck", str, "deck", default=DECK, choices=deck_names())
    add_side_option(parser, "playout", str, f"ISMCTS playout policy (default random, or {DEFAULT_PLAYOUT} for rust)",
                    choices=PLAYOUT_POLICIES)
    add_side_option(parser, "greedy-chance", float, "ISMCTS chance each greedy-playout move is greedy (default 1)")
    add_side_option(parser, "cutoff", int, "ISMCTS turns to play out before judging the position (default: to the end)")
    add_side_option(parser, "exploration", float,
                    f"ISMCTS exploration constant (default {EXPLORATION}, or {DEFAULT_EXPLORATION} for rust)")
    add_side_option(parser, "trees", int, "separate trees that vote on each Rust move (default: one shared tree)")
    guess_help = "has to guess the opponent's deck instead of knowing it (rust only)"
    parser.add_argument("--guess-deck", action="store_true", help=f"each agent {guess_help}")
    parser.add_argument("--guess-deck-a", action="store_true", default=None, help=f"agent A {guess_help}")
    parser.add_argument("--guess-deck-b", action="store_true", default=None, help=f"agent B {guess_help}")
    add_side_option(parser, "guess-level", int, "level to expect for guessed cards (default: the card level)",
                    choices=range(1, MAX_LEVEL + 1))
    parser.add_argument("--card-level", type=int, default=DEFAULT_LEVEL, choices=range(1, MAX_LEVEL + 1),
                        help=f"level of cards without one in the deck file (default {DEFAULT_LEVEL}, Rust only)")
    parser.add_argument("--base-health", type=int, default=DEFAULT_BASE_HEALTH,
                        help=f"what both bases start with (default {DEFAULT_BASE_HEALTH}, Rust only)")
    parser.add_argument("--cores", type=int, default=1, help="processes each MCTS move may use (default 1)")
    parser.add_argument("--jobs", type=int, default=1, help="games played at the same time (default 1)")
    parser.add_argument("--first-seed", type=int, default=0, help="seed of the first game (default 0)")
    parser.add_argument("--out", help="CSV file to add this match's results to")

    args = parser.parse_args(argv)
    if args.games < 1:
        parser.error("--games must be at least 1")
    if args.cores < 1 or args.jobs < 1:
        parser.error("--cores and --jobs must be at least 1")
    # Each game in its own process already uses a core, so a move can't start more processes too
    if args.jobs > 1 and args.cores > 1:
        parser.error("use --cores 1 with --jobs above 1")
    if args.base_health < 1 or args.base_health > MAX_BASE_HEALTH:
        parser.error(f"--base-health must be from 1 to {MAX_BASE_HEALTH}")
    changed_rules = args.card_level != DEFAULT_LEVEL or args.base_health != DEFAULT_BASE_HEALTH
    if changed_rules and not uses_rust(args):
        parser.error("--card-level and --base-health only work when both agents are rust or random")
    for side in ["a", "b"]:
        try:
            check_deck(side_value(args, "deck", side), args)
        except ValueError as problem:
            parser.error(str(problem))
        agent = getattr(args, f"agent_{side}")
        chance = side_value(args, "greedy_chance", side)
        if chance is not None and (chance < 0 or chance > 1):
            parser.error("--greedy-chance must be between 0 and 1")
        cutoff = side_value(args, "cutoff", side)
        if cutoff is not None and cutoff < 0:
            parser.error("--cutoff must be 0 or more")
        trees = side_value(args, "trees", side)
        if trees is not None and trees < 1:
            parser.error("--trees must be at least 1")
        playout = side_value(args, "playout", side)
        if agent == "rust" and playout is not None and playout not in PLAYOUTS_IN_RUST:
            parser.error(f"the Rust agent doesn't have {playout} playouts, so use random or smart")
        if side_value(args, "guess_deck", side) and (agent != "rust" or not uses_rust(args)):
            parser.error("--guess-deck is only for rust, against rust or random")
        if getattr(args, f"guess_level_{side}") is not None and not side_value(args, "guess_deck", side):
            parser.error(f"--guess-level-{side} needs --guess-deck-{side} or --guess-deck")
    someone_guesses = side_value(args, "guess_deck", "a") or side_value(args, "guess_deck", "b")
    if args.guess_level is not None and not someone_guesses:
        parser.error("--guess-level needs --guess-deck")
    return args


def main(argv=None):
    args = parse_args(argv)

    names = [args.agent_a, args.agent_b]
    makers = []
    samples = []
    settings = []
    decks = []
    for index, side in [(0, "a"), (1, "b")]:
        maker = partial(
            make_agent,
            names[index],
            seconds=side_value(args, "seconds", side),
            worlds=side_value(args, "worlds", side),
            workers=args.cores,
            iterations=side_value(args, "iterations", side),
            playout=side_value(args, "playout", side),
            cutoff=side_value(args, "cutoff", side),
            greedy_chance=side_value(args, "greedy_chance", side),
            exploration=side_value(args, "exploration", side),
            trees=side_value(args, "trees", side),
            guess_deck=side_value(args, "guess_deck", side),
            guess_level=side_value(args, "guess_level", side),
        )
        makers.append(maker)
        samples.append(maker(0))
        settings.append(agent_settings(samples[index]))
        decks.append(side_value(args, "deck", side))

    if uses_rust(args):
        engine = "rust"
        print(f"Rust engine, card level {args.card_level}, {args.base_health} base health")
        results = run_rust_match(samples[0], samples[1], args.games, args.first_seed, decks[0], decks[1], args.jobs,
                                 args.card_level, args.base_health)
    else:
        engine = "python"
        print("Python engine, because one of these AIs is only in Python")
        results = run_match(makers[0], makers[1], args.games, args.first_seed, decks[0], decks[1], args.jobs)
    print_results(describe(names[0], samples[0], decks[0]), describe(names[1], samples[1], decks[1]), results)
    if args.out is not None:
        match_settings = {
            "engine": engine,
            "card_level": args.card_level,
            "base_health": args.base_health,
            "cores": args.cores,
            "first_seed": args.first_seed,
        }
        save_results(args.out, names, settings, decks, match_settings, results)
        print(f"results added to {args.out}")


if __name__ == "__main__":
    main()
