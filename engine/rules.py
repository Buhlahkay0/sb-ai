from engine.actions import Action
from engine.draw import draw_card, fill_hand, return_to_deck
from engine.state import COLS, MANA_CAP, ROWS, Unit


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


def record(state, event):
    event["frontlines"] = [frontline(state, 0), frontline(state, 1)]
    state.record(event)


def end_turn(state):
    if state.record_events:
        record(state, {"kind": "end_turn", "player": state.current_player})
    state.frontline_mark = None
    fill_hand(state, state.current_player)
    player = state.players[state.current_player]
    player.max_mana = min(player.max_mana + 1, MANA_CAP)
    state.current_player = opponent(state.current_player)
    state.turn += 1
    start_turn(state)


def start_turn(state):
    player = state.players[state.current_player]
    player.mana = player.max_mana
    player.cycled_this_turn = False
    if state.record_events:
        record(state, {"kind": "turn_start", "player": state.current_player})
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
        move_unit(state, row, col, next_row, col)
    elif target.owner != unit.owner:
        fight(state, row, col, next_row, col)


def fight(state, row, col, target_row, target_col):
    attacker = state.board.get(row, col)
    defender = state.board.get(target_row, target_col)

    damage = min(attacker.strength, defender.strength)
    attacker.strength -= damage
    defender.strength -= damage
    if state.record_events:
        record(state, {
            "kind": "attack",
            "player": attacker.owner,
            "unit": attacker.unit_id,
            "card_id": attacker.card_id,
            "from": [row, col],
            "target": defender.unit_id,
            "target_card_id": defender.card_id,
            "to": [target_row, target_col],
            "damage": damage,
        })

    # Defenders resolve first
    if defender.strength == 0:
        remove_dead(state, target_row, target_col)
    if attacker.strength == 0:
        remove_dead(state, row, col)
        return False
    if defender.strength == 0:
        move_unit(state, row, col, target_row, target_col)
        return True
    return False


def attack_base(state, row, col):
    unit = state.board.get(row, col)
    enemy_index = opponent(unit.owner)
    enemy = state.players[enemy_index]
    damage = unit.strength
    enemy.base_health = max(enemy.base_health - damage, 0)
    if state.record_events:
        record(state, {
            "kind": "base_hit",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "from": [row, col],
            "target_player": enemy_index,
            "damage": damage,
        })

    remove_dead(state, row, col)
    if enemy.base_health == 0:
        state.winner = unit.owner
        if state.record_events:
            record(state, {"kind": "game_over", "player": unit.owner})


def move_unit(state, row, col, next_row, next_col):
    unit = state.board.remove(row, col)
    state.board.place(next_row, next_col, unit)
    if state.record_events:
        record(state, {
            "kind": "move",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "from": [row, col],
            "to": [next_row, next_col],
        })


def remove_dead(state, row, col):
    unit = state.board.get(row, col)
    if unit.owner == state.current_player:
        state.frontline_mark = frontline(state, unit.owner)
    state.board.remove(row, col)
    if state.record_events:
        record(state, {
            "kind": "die",
            "player": unit.owner,
            "unit": unit.unit_id,
            "card_id": unit.card_id,
            "strength": unit.strength,
            "at": [row, col],
        })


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


def inward(col):
    if col < COLS // 2:
        return col + 1
    return col - 1


def outward(col):
    if col < COLS // 2:
        return col - 1
    return col + 1


def is_enemy(state, row, col, player):
    if not state.board.in_bounds(row, col):
        return False
    unit = state.board.get(row, col)
    return unit is not None and unit.owner != player


def initial_movement(state, row, col, steps):
    player = state.board.get(row, col).owner
    for step in range(steps):
        next_row = row + forward(player)

        if not state.board.in_bounds(next_row, col):
            attack_base(state, row, col)
            return

        if is_enemy(state, next_row, col, player):
            if not fight(state, row, col, next_row, col):
                return
            row = next_row
        elif is_enemy(state, row, inward(col), player):
            if not fight(state, row, col, row, inward(col)):
                return
            col = inward(col)
        elif is_enemy(state, row, outward(col), player):
            if not fight(state, row, col, row, outward(col)):
                return
            col = outward(col)
        elif state.board.get(next_row, col) is None:
            move_unit(state, row, col, next_row, col)
            row = next_row
        else:
            return


def play_unit(state, card_id, row, col):
    player_index = state.current_player
    player = state.players[player_index]

    if card_id not in player.hand:
        raise ValueError(f"{card_id} is not in hand")
    card = state.cards[card_id]
    if card.card_type != "unit":
        raise ValueError(f"{card_id} is not a unit")
    if card.cost > player.mana:
        raise ValueError(f"not enough mana for {card_id}")
    if (row, col) not in placement_tiles(state, player_index):
        raise ValueError(f"cannot place on ({row}, {col})")

    player.mana -= card.cost
    player.hand.remove(card_id)
    return_to_deck(state, player_index, card_id)
    state.history[player_index].append({"kind": "play", "card_id": card_id})

    unit = Unit(player_index, card_id, card.strength, state.next_unit_id)
    state.next_unit_id += 1
    state.board.place(row, col, unit)
    if state.record_events:
        record(state, {
            "kind": "place",
            "player": player_index,
            "unit": unit.unit_id,
            "card_id": card_id,
            "at": [row, col],
        })
    initial_movement(state, row, col, card.movement)


def cycle(state, card_id):
    player_index = state.current_player
    player = state.players[player_index]

    if player.cycled_this_turn:
        raise ValueError("already cycled this turn")
    if card_id not in player.hand:
        raise ValueError(f"{card_id} is not in hand")

    # Draw before returning the card so it can't come straight back (matches Stormbound-Kitty)
    player.hand.remove(card_id)
    draw_card(state, player_index)
    return_to_deck(state, player_index, card_id)
    state.history[player_index].append({"kind": "cycle", "card_id": card_id})
    player.cycled_this_turn = True
    if state.record_events:
        record(state, {"kind": "cycle", "player": player_index, "card_id": card_id})


def legal_actions(state):
    if state.winner is not None:
        return []

    player_index = state.current_player
    player = state.players[player_index]
    tiles = placement_tiles(state, player_index)

    # A hand can hold copies of the same card, so only list each card once
    unique_hand = []
    for card_id in player.hand:
        if card_id not in unique_hand:
            unique_hand.append(card_id)

    actions = []
    for card_id in unique_hand:
        card = state.cards[card_id]
        if card.card_type == "unit" and card.cost <= player.mana:
            for row, col in tiles:
                actions.append(Action("play", card_id, row, col))
    if not player.cycled_this_turn:
        for card_id in unique_hand:
            actions.append(Action("cycle", card_id))
    actions.append(Action("end_turn"))
    return actions


def apply_action(state, action):
    """Returns the events this action caused (empty unless state.record_events is on)."""
    state.events = []
    if action.kind == "play":
        play_unit(state, action.card_id, action.row, action.col)
    elif action.kind == "cycle":
        cycle(state, action.card_id)
    elif action.kind == "end_turn":
        end_turn(state)
    else:
        raise ValueError(f"unknown action: {action.kind}")
    return state.events


def find_action(state, kind, card_id=None, row=None, col=None):
    for action in legal_actions(state):
        if action.kind == kind and action.card_id == card_id and action.row == row and action.col == col:
            return action
    return None
