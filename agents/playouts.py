import math

from agents.evaluation import evaluate
from engine.rules import apply_action, legal_actions

PLAYOUT_POLICIES = ["random", "smart", "greedy"]

SCORE_SCALE = 20

# Smart playouts aim spells at enemies
EITHER_SIDE_TARGETS = ["unit", "any"]


def playout_move(state, policy, greedy_chance, rng):
    if policy == "random":
        return rng.choice(legal_actions(state))
    if policy == "smart":
        return smart_move(state, rng)
    if policy == "greedy":
        if rng.random() < greedy_chance:
            return greedy_move(state, rng)
        return rng.choice(legal_actions(state))
    raise ValueError(f"unknown playout policy: {policy}")


def score_for_player_0(state, cut_short):
    """How likely player 0 is to win from here, between 0 and 1"""
    if state.winner == 0:
        return 1
    if state.winner == 1:
        return 0
    if not cut_short:
        return 0.5
    return 1 / (1 + math.exp(-evaluate(state, 0) / SCORE_SCALE))


def smart_move(state, rng):
    actions = legal_actions(state)
    plays = []
    for action in actions:
        if action.kind == "play":
            plays.append(action)
    if len(plays) == 0:
        return rng.choice(actions)
    return rng.choice(sensible_plays(state, plays))


def sensible_plays(state, plays):
    player = state.current_player

    # Play units furthest forward
    front_rows = {}
    for action in plays:
        if state.cards[action.card_id].card_type == "unit":
            row = action.row
            if player == 1:
                row = -row
            if action.card_id not in front_rows or row < front_rows[action.card_id]:
                front_rows[action.card_id] = row

    # Spells that have at least one enemy target
    can_hit_enemy = set()
    for action in plays:
        if hits_enemy(state, action):
            can_hit_enemy.add(action.card_id)

    sensible = []
    for action in plays:
        card = state.cards[action.card_id]
        if card.card_type == "unit":
            row = action.row
            if player == 1:
                row = -row
            if row == front_rows[action.card_id]:
                sensible.append(action)
        elif card.card_type == "spell" and card.target in EITHER_SIDE_TARGETS and card.card_id in can_hit_enemy:
            if hits_enemy(state, action):
                sensible.append(action)
        else:
            sensible.append(action)
    return sensible


def hits_enemy(state, action):
    if action.row is None:
        return False
    unit = state.board.get(action.row, action.col)
    return unit is not None and unit.owner != state.current_player


def greedy_move(state, rng):
    """Try every legal move one step ahead and pick the best via the evaluate function"""
    actions = legal_actions(state)
    if len(actions) == 1:
        return actions[0]
    player = state.current_player
    best_score = None
    best_actions = []
    for action in actions:
        after = state.clone()
        apply_action(after, action)
        score = evaluate(after, player)
        if best_score is None or score > best_score:
            best_score = score
            best_actions = [action]
        elif score == best_score:
            best_actions.append(action)
    return rng.choice(best_actions)
