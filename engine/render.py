from engine.state import COLS, ROWS

CELL_WIDTH = 6


def render(state):
    lines = []
    lines.append(f"Turn {state.turn}, Player {state.current_player + 1} to move")
    lines.append(player_line(2, state.players[1]))

    header = "     "
    for col in range(COLS):
        header += str(col).center(CELL_WIDTH)
    lines.append(header)

    for row in range(ROWS):
        line = str(row).rjust(3) + "  "
        for col in range(COLS):
            unit = state.board.get(row, col)
            line += cell_text(unit).center(CELL_WIDTH)
        lines.append(line)

    lines.append(player_line(1, state.players[0]))
    return "\n".join(lines)


def player_line(number, player):
    return f"P{number}  base {player.base_health}  mana {player.mana}"


def cell_text(unit):
    if unit is None:
        return "."
    return f"P{unit.owner + 1}:{unit.strength}"
