from engine.state import COLS, MANA_CAP, ROWS


def opponent(player):
    if player == 0:
        return 1
    return 0


def forward(player):
    if player == 0:
        return -1
    return 1


def movement_order(player):
    # Front row first, then left to right
    order = []
    for row in range(ROWS):
        for col in range(COLS):
            order.append((row, col))
    if player == 1:
        order.reverse()
    return order


def end_turn(state):
    player = state.players[state.current_player]
    player.max_mana = min(player.max_mana + 1, MANA_CAP)
    state.current_player = opponent(state.current_player)
    state.turn += 1
    start_turn(state)


def start_turn(state):
    player = state.players[state.current_player]
    player.mana = player.max_mana
    player.cycled_this_turn = False
    move_units(state, state.current_player)


def move_units(state, player):
    for row, col in movement_order(player):
        if state.winner is not None:
            return
        unit = state.board.get(row, col)
        if unit is not None and unit.owner == player:
            move_forward(state, row, col)


def move_forward(state, row, col):
    unit = state.board.get(row, col)
    next_row = row + forward(unit.owner)

    if not state.board.in_bounds(next_row, col):
        attack_base(state, row, col)
        return

    target = state.board.get(next_row, col)
    if target is None:
        state.board.remove(row, col)
        state.board.place(next_row, col, unit)
    elif target.owner != unit.owner:
        fight(state, row, col, next_row, col)


def fight(state, row, col, target_row, target_col):
    attacker = state.board.get(row, col)
    defender = state.board.get(target_row, target_col)

    damage = min(attacker.strength, defender.strength)
    attacker.strength -= damage
    defender.strength -= damage

    if defender.strength == 0:
        state.board.remove(target_row, target_col)
    if attacker.strength == 0:
        state.board.remove(row, col)
    elif defender.strength == 0:
        state.board.remove(row, col)
        state.board.place(target_row, target_col, attacker)


def attack_base(state, row, col):
    unit = state.board.get(row, col)
    enemy = state.players[opponent(unit.owner)]
    enemy.base_health = max(enemy.base_health - unit.strength, 0)
    state.board.remove(row, col)
    if enemy.base_health == 0:
        state.winner = unit.owner
