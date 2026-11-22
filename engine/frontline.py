from engine.state import COLS, ROWS


def baseline(player):
    if player == 0:
        return ROWS - 1
    return 0


def frontline(state, player):
    front = frontline_from_board(state, player)
    # On your own turn, the front line doesn't fall back when your units die until the turn ends
    if player == state.current_player and state.frontline_mark is not None:
        front = further_row(player, front, state.frontline_mark)
    return front


def frontline_from_board(state, player):
    front = baseline(player)
    for row, col, unit in state.board.units():
        if unit.owner == player:
            front = further_row(player, front, row)

    # Prevent placement at baseline
    if player == 0:
        return max(front, 1)
    return min(front, ROWS - 2)


def further_row(player, first, second):
    """Of two rows, the one further toward the enemy base."""
    if player == 0:
        return min(first, second)
    return max(first, second)


def placement_tiles(state, player):
    front = frontline(state, player)
    back = baseline(player)
    tiles = []
    for row in range(min(front, back), max(front, back) + 1):
        for col in range(COLS):
            if state.board.get(row, col) is None:
                tiles.append((row, col))
    return tiles
