from engine.effects import (
    bordering_tiles,
    damage_base,
    deal_damage,
    disable,
    find_targets,
    forward,
    give_speed,
    give_strength,
    has_type,
    on_board,
    opponent,
    pick_random,
    spawn_unit,
    surrounding_tiles,
    tiles_in_front,
    vitalize,
)

BROKEN_TRUCE_SELF_DAMAGE = 3


def conflicted_drakes(state, card, player, row, col):
    for target_row, target_col in find_targets(state, player, "unit", tiles_in_front(player, row, col)):
        if not has_type(state, state.board.get(target_row, target_col), "Dragon"):
            deal_damage(state, target_row, target_col, card.amount)


def felflares(state, card, player, row, col):
    tile = pick_random(state, find_targets(state, player, "enemy", surrounding_tiles(row, col)))
    if tile is not None:
        deal_damage(state, tile[0], tile[1], card.amount)


def personal_servers(state, card, player, row, col):
    others = []
    for tile in find_targets(state, player, "friendly_unit"):
        if tile != (row, col):
            others.append(tile)
    tile = pick_random(state, others)
    if tile is not None:
        give_strength(state, tile[0], tile[1], card.amount)


def green_prototypes(state, card, player, row, col):
    tile = pick_random(state, find_targets(state, player, "enemy_unit"))
    if tile is not None:
        give_strength(state, tile[0], tile[1], card.amount)
        vitalize(state, tile[0], tile[1])


def execution(state, card, player, row, col):
    deal_damage(state, row, col, card.amount)


def bladestorm(state, card, player, row, col):
    for target_row, target_col in find_targets(state, player, "enemy"):
        deal_damage(state, target_row, target_col, card.amount)


def call_for_aid(state, card, player, row, col):
    for spawn_row, spawn_col in bordering_tiles(row, col):
        if state.board.get(spawn_row, spawn_col) is None:
            spawn_unit(state, player, card.spawn, spawn_row, spawn_col, card.amount)


def empty_tiles(state, tiles):
    empty = []
    for row, col in tiles:
        if state.board.get(row, col) is None:
            empty.append((row, col))
    return empty


def doppelbocks(state, card, player, row, col):
    front_row = row + forward(player)
    if on_board(front_row, col) and state.board.get(front_row, col) is None:
        spawn_unit(state, player, card.spawn, front_row, col, card.amount)


def wild_saberpaws(state, card, player, row, col):
    if len(find_targets(state, player, "unit", surrounding_tiles(row, col))) == 0:
        give_speed(state, row, col, 2)
    elif len(find_targets(state, player, "unit", bordering_tiles(row, col))) == 0:
        give_speed(state, row, col, 1)


def razor_sharp_lynxes(state, card, player, row, col):
    if len(find_targets(state, player, "enemy", bordering_tiles(row, col))) > 0:
        give_strength(state, row, col, card.amount)
    else:
        give_speed(state, row, col, 1)


def mischiefs(state, card, player, row, col):
    damage_base(state, opponent(player), card.amount, player)


def shady_ghoul(state, card, player, row, col):
    tile = pick_random(state, empty_tiles(state, bordering_tiles(row, col)))
    if tile is not None:
        spawn_unit(state, player, card.spawn, tile[0], tile[1], card.amount)


def demotivating_strike(state, card, player, row, col):
    disable(state, row, col)
    deal_damage(state, row, col, card.amount)


def broken_truce(state, card, player, row, col):
    target = state.board.get(row, col)
    spare = card.amount - target.strength
    deal_damage(state, row, col, target.strength)

    # Hand out the spare damage one point at a time, never more than a unit has left
    hits = {}
    for tile in find_targets(state, player, "any", surrounding_tiles(row, col)):
        hits[tile] = 0
    for point in range(spare):
        open_tiles = []
        for tile in hits:
            if hits[tile] < state.board.get(tile[0], tile[1]).strength:
                open_tiles.append(tile)
        tile = pick_random(state, open_tiles)
        if tile is None:
            break
        hits[tile] += 1
    for tile in hits:
        if hits[tile] > 0:
            deal_damage(state, tile[0], tile[1], hits[tile])

    damage_base(state, player, BROKEN_TRUCE_SELF_DAMAGE, player)


def pillars_of_doom(state, card, player, row, col):
    damage_base(state, opponent(player), card.amount, player)


def bucks_of_wasteland(state, card, player, row, col, damage):
    others = []
    for tile in find_targets(state, player, "friendly_unit"):
        if tile != (row, col):
            others.append(tile)
    if len(others) > 2:
        others = state.rng.sample(others, 2)
    for other_row, other_col in others:
        give_strength(state, other_row, other_col, damage)


ON_PLAY = {
    "conflicted_drakes": conflicted_drakes,
    "felflares": felflares,
    "personal_servers": personal_servers,
    "doppelbocks": doppelbocks,
    "wild_saberpaws": wild_saberpaws,
    "razor_sharp_lynxes": razor_sharp_lynxes,
    "mischiefs": mischiefs,
}

ON_DEATH = {
    "green_prototypes": green_prototypes,
    "shady_ghoul": shady_ghoul,
}

SPELLS = {
    "execution": execution,
    "bladestorm": bladestorm,
    "call_for_aid": call_for_aid,
    "demotivating_strike": demotivating_strike,
    "broken_truce": broken_truce,
}

TURN_START = {
    "pillars_of_doom": pillars_of_doom,
}

# These also get the damage the unit survived
ON_SURVIVE = {
    "bucks_of_wasteland": bucks_of_wasteland,
}
