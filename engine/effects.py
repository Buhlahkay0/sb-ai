"""The toolbox that card abilities are built from: finding tiles and targets, and changing units."""
from engine.frontline import frontline
from engine.state import COLS, ROWS, Unit


def opponent(player):
    if player == 0:
        return 1
    return 0


def forward(player):
    if player == 0:
        return -1
    return 1


def record(state, event):
    event["frontlines"] = [frontline(state, 0), frontline(state, 1)]
    state.record(event)


def card_of(state, unit):
    return state.cards[unit.card_id]


def is_structure(state, unit):
    return card_of(state, unit).card_type == "structure"


def has_type(state, unit, unit_type):
    # A card's unit_type is one name, or a list of names for units with more than one type
    types = card_of(state, unit).unit_type
    if isinstance(types, list):
        return unit_type in types
    return types == unit_type


def on_board(row, col):
    return row >= 0 and row < ROWS and col >= 0 and col < COLS


def all_tiles():
    tiles = []
    for row in range(ROWS):
        for col in range(COLS):
            tiles.append((row, col))
    return tiles


def surrounding_tiles(row, col):
    """The 8 tiles around a tile, diagonals included."""
    tiles = []
    for row_step in [-1, 0, 1]:
        for col_step in [-1, 0, 1]:
            if row_step == 0 and col_step == 0:
                continue
            if on_board(row + row_step, col + col_step):
                tiles.append((row + row_step, col + col_step))
    return tiles


def bordering_tiles(row, col):
    """The 4 tiles above, below, left and right of a tile."""
    tiles = []
    for next_row, next_col in [(row - 1, col), (row + 1, col), (row, col - 1), (row, col + 1)]:
        if on_board(next_row, next_col):
            tiles.append((next_row, next_col))
    return tiles


def tiles_in_front(player, row, col):
    """Every tile in the column ahead of a tile, from this player's point of view."""
    tiles = []
    next_row = row + forward(player)
    while on_board(next_row, col):
        tiles.append((next_row, col))
        next_row += forward(player)
    return tiles


def matches(state, unit, player, kind):
    """Whether a unit or structure counts as kind for this player.
    kind is "enemy", "enemy_unit", "friendly", "friendly_unit", "unit" or "any". Enemy, friendly and any include structures.
    """
    friendly = unit.owner == player
    structure = is_structure(state, unit)
    if kind == "any":
        return True
    if kind == "enemy":
        return not friendly
    if kind == "enemy_unit":
        return not friendly and not structure
    if kind == "friendly":
        return friendly
    if kind == "friendly_unit":
        return friendly and not structure
    if kind == "unit":
        return not structure
    raise ValueError(f"unknown target kind: {kind}")


def find_targets(state, player, kind, tiles=None):
    """The tiles holding something that matches kind. Searches the whole board unless tiles is given.
    Units at 0 strength are already dying, so they can't be targeted (or saved).
    """
    if tiles is None:
        tiles = all_tiles()
    found = []
    for row, col in tiles:
        unit = state.board.get(row, col)
        if unit is not None and unit.strength > 0 and matches(state, unit, player, kind):
            found.append((row, col))
    return found


def pick_random(state, tiles):
    """One random tile from the list, or None if the list is empty."""
    if len(tiles) == 0:
        return None
    return state.rng.choice(tiles)


def find_unit(state, unit):
    """The tile a unit is on, or None if it has left the board."""
    for row, col, other in state.board.units():
        if other is unit:
            return (row, col)
    return None


def new_unit(state, player, card_id, strength):
    unit = Unit(player, card_id, strength, state.next_unit_id)
    state.next_unit_id += 1
    return unit


def deal_damage(state, row, col, amount):
    """Lower a unit's strength. The rules remove anything left at 0 once the ability finishes."""
    unit = state.board.get(row, col)
    damage = min(amount, unit.strength)
    unit.strength -= damage
    if damage > 0:
        state.damaged.append((unit, damage))
    if state.record_events:
        record(state, {
            "kind": "damage",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "at": [row, col],
            "amount": damage,
        })


def damage_base(state, player, amount, cause):
    """Damage a player's base. cause is the player whose card did it. A base at 0 loses the game."""
    base = state.players[player]
    base.base_health = max(base.base_health - amount, 0)
    if state.record_events:
        record(state, {"kind": "base_damage", "player": cause, "target_player": player, "amount": amount})
    if base.base_health == 0 and state.winner is None:
        state.winner = opponent(player)
        if state.record_events:
            record(state, {"kind": "game_over", "player": state.winner})


def give_strength(state, row, col, amount):
    unit = state.board.get(row, col)
    unit.strength += amount
    if state.record_events:
        record(state, {
            "kind": "strengthen",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "at": [row, col],
            "amount": amount,
        })


def vitalize(state, row, col):
    unit = state.board.get(row, col)
    unit.vitalized = True
    if state.record_events:
        record(state, {
            "kind": "vitalize",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "at": [row, col],
        })


def give_speed(state, row, col, amount):
    """Extra steps for the move a unit makes right after it's played."""
    unit = state.board.get(row, col)
    unit.extra_movement += amount
    if state.record_events:
        record(state, {
            "kind": "speed",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "at": [row, col],
            "amount": amount,
        })


def disable(state, row, col):
    unit = state.board.get(row, col)
    unit.disabled = True
    if state.record_events:
        record(state, {
            "kind": "disable",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "at": [row, col],
        })


def spawn_unit(state, player, card_id, row, col, strength):
    """Put a new unit on the board without playing a card. Spawned units don't move or use on-play abilities."""
    unit = new_unit(state, player, card_id, strength)
    state.board.place(row, col, unit)
    if state.record_events:
        record(state, {
            "kind": "spawn",
            "player": player,
            "unit": unit.unit_id,
            "card_id": card_id,
            "at": [row, col],
        })
    return unit
