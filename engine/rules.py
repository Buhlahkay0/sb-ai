from engine.abilities import ON_DEATH, ON_PLAY, ON_SURVIVE, SPELLS, TURN_START
from engine.actions import Action
from engine.draw import draw_card, fill_hand, return_to_deck
from engine.effects import (
    card_of,
    find_targets,
    find_unit,
    forward,
    give_strength,
    is_structure,
    new_unit,
    opponent,
    record,
)
from engine.frontline import frontline, placement_tiles
from engine.state import COLS, MANA_CAP, ROWS

CARD_TYPES = ["unit", "structure", "spell"]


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
    run_turn_start_abilities(state, state.current_player)
    move_units(state, state.current_player)


def run_turn_start_abilities(state, player):
    """Abilities like Pillars of Doom's happen at the start of their owner's turn, before anything moves."""
    for row, col in movement_order(player):
        if state.winner is not None:
            return
        unit = state.board.get(row, col)
        if unit is not None and unit.owner == player and not unit.disabled:
            run_ability(state, TURN_START, card_of(state, unit), player, row, col)


def move_units(state, player):
    # Only units already on the board when movement starts get to move. Units spawned along the way wait.
    movers = []
    for row, col in movement_order(player):
        unit = state.board.get(row, col)
        if unit is not None and unit.owner == player and not is_structure(state, unit):
            movers.append((row, col, unit))

    for row, col, unit in movers:
        if state.winner is not None:
            return
        # Skip units that died before their turn to move
        if state.board.get(row, col) is not unit:
            continue
        if unit.vitalized:
            give_strength(state, row, col, 1)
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

    # Defenders resolve first. Their on-death ability might already remove the attacker, so check it's still there.
    if defender.strength == 0:
        remove_dead(state, target_row, target_col)
    moved = False
    if state.board.get(row, col) is attacker:
        if attacker.strength == 0:
            remove_dead(state, row, col)
        elif state.board.get(target_row, target_col) is None:
            move_unit(state, row, col, target_row, target_col)
            moved = True

    # Survivors of the fight use their "after surviving damage" abilities once the fight is over
    if damage > 0:
        state.damaged.append((defender, damage))
        state.damaged.append((attacker, damage))
    run_survive_abilities(state)
    return moved and state.board.get(target_row, target_col) is attacker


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

    if enemy.base_health == 0:
        state.winner = unit.owner
    remove_dead(state, row, col)
    if state.winner is not None and state.record_events:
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
    if not unit.disabled:
        run_ability(state, ON_DEATH, card_of(state, unit), unit.owner, row, col)


def resolve_deaths(state):
    """Remove everything an ability brought down to 0 strength."""
    for row, col, unit in state.board.units():
        # An earlier death's ability may have already removed this one
        if unit.strength <= 0 and state.board.get(row, col) is unit:
            remove_dead(state, row, col)


def run_ability(state, abilities, card, player, row, col):
    """Use the card's ability if it has one of this kind, then clear away anything it killed."""
    if state.winner is not None or card.ability_id not in abilities:
        return
    abilities[card.ability_id](state, card, player, row, col)
    resolve_deaths(state)
    run_survive_abilities(state)


def run_survive_abilities(state):
    """Units that took damage and lived use their "after surviving damage" ability, like Bucks of Wasteland.
    These abilities also get the amount of damage taken.
    """
    while len(state.damaged) > 0 and state.winner is None:
        unit, damage = state.damaged.pop(0)
        tile = find_unit(state, unit)
        if tile is None or unit.strength <= 0 or unit.disabled:
            continue
        card = card_of(state, unit)
        if card.ability_id in ON_SURVIVE:
            ON_SURVIVE[card.ability_id](state, card, unit.owner, tile[0], tile[1], damage)
            resolve_deaths(state)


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


def spell_targets(state, card):
    """The tiles a spell can target. A spell without a target gets one entry of (None, None)."""
    if card.target is None:
        return [(None, None)]
    targets = find_targets(state, state.current_player, card.target)
    if card.target_max_strength is None:
        return targets
    small_enough = []
    for row, col in targets:
        if state.board.get(row, col).strength <= card.target_max_strength:
            small_enough.append((row, col))
    return small_enough


def card_tiles(state, card):
    """Where a card can be played: a target for spells, an empty tile behind the front line for everything else."""
    if card.card_type == "spell":
        return spell_targets(state, card)
    return placement_tiles(state, state.current_player)


def play_card(state, card_id, row, col):
    player_index = state.current_player
    player = state.players[player_index]

    if card_id not in player.hand:
        raise ValueError(f"{card_id} is not in hand")
    card = state.cards[card_id]
    if card.card_type not in CARD_TYPES:
        raise ValueError(f"{card_id} has unknown card type {card.card_type}")
    if card.cost > player.mana:
        raise ValueError(f"not enough mana for {card_id}")
    if (row, col) not in card_tiles(state, card):
        raise ValueError(f"cannot play {card_id} on ({row}, {col})")

    player.mana -= card.cost
    player.hand.remove(card_id)
    return_to_deck(state, player_index, card_id)
    state.history[player_index].append({"kind": "play", "card_id": card_id})

    if card.card_type == "spell":
        cast_spell(state, card, row, col)
    else:
        place_card(state, card, row, col)


def cast_spell(state, card, row, col):
    player_index = state.current_player
    if state.record_events:
        target = None
        if row is not None:
            target = [row, col]
        record(state, {"kind": "cast", "player": player_index, "card_id": card.card_id, "at": target})
    run_ability(state, SPELLS, card, player_index, row, col)


def place_card(state, card, row, col):
    """Put a unit or structure on the board, use its on-play ability, then let a unit make its first move."""
    player_index = state.current_player
    unit = new_unit(state, player_index, card.card_id, card.strength)
    state.board.place(row, col, unit)
    if state.record_events:
        record(state, {
            "kind": "place",
            "player": player_index,
            "unit": unit.unit_id,
            "card_id": card.card_id,
            "at": [row, col],
        })

    run_ability(state, ON_PLAY, card, player_index, row, col)
    if card.card_type == "unit" and state.board.get(row, col) is unit and state.winner is None:
        initial_movement(state, row, col, card.movement + unit.extra_movement)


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

    player = state.players[state.current_player]

    # A hand can hold copies of the same card, so only list each card once
    unique_hand = []
    for card_id in player.hand:
        if card_id not in unique_hand:
            unique_hand.append(card_id)

    actions = []
    for card_id in unique_hand:
        card = state.cards[card_id]
        if card.cost <= player.mana:
            for row, col in card_tiles(state, card):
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
        play_card(state, action.card_id, action.row, action.col)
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
