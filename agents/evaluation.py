from engine.effects import opponent
from engine.frontline import baseline

WIN_SCORE = 1000
BASE_WEIGHT = 3
STRENGTH_WEIGHT = 1
ADVANCE_WEIGHT = 0.5


def evaluate(state, player):
    """Score a position from one player's point of view. Higher is better for that player."""
    if state.winner == player:
        return WIN_SCORE
    if state.winner is not None:
        return -WIN_SCORE

    other = opponent(player)
    score = BASE_WEIGHT * (state.players[player].base_health - state.players[other].base_health)

    for row, col, unit in state.board.units():
        rows_advanced = abs(row - baseline(unit.owner))
        value = STRENGTH_WEIGHT * unit.strength + ADVANCE_WEIGHT * rows_advanced
        if unit.owner == player:
            score += value
        else:
            score -= value
    return score
