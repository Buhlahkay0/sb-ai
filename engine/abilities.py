from engine.effects import (
    bordering_tiles,
    deal_damage,
    find_targets,
    give_strength,
    has_type,
    pick_random,
    spawn_unit,
    surrounding_tiles,
    tiles_in_front,
    vitalize,
)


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


ON_PLAY = {
    "conflicted_drakes": conflicted_drakes,
    "felflares": felflares,
    "personal_servers": personal_servers,
}

ON_DEATH = {
    "green_prototypes": green_prototypes,
}

SPELLS = {
    "execution": execution,
    "bladestorm": bladestorm,
    "call_for_aid": call_for_aid,
}
