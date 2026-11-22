from engine.cards import Card
from engine.rules import end_turn, move_forward, move_units, movement_order
from engine.state import BASE_HEALTH, MANA_CAP, GameState, Unit


def add_unit(state, row, col, owner, strength):
    state.cards["test"] = Card("test", "Test", "unit", 1, 1, 1)
    unit = Unit(owner=owner, card_id="test", strength=strength)
    state.board.place(row, col, unit)
    return unit


def test_mana_grows_each_turn():
    state = GameState(seed=1)
    seen = []
    for i in range(6):
        player = state.current_player
        seen.append((player, state.players[player].mana))
        end_turn(state)
    assert seen == [(0, 3), (1, 4), (0, 4), (1, 5), (0, 5), (1, 6)]


def test_mana_stops_at_cap():
    state = GameState(seed=1)
    state.players[0].max_mana = MANA_CAP
    end_turn(state)
    end_turn(state)
    assert state.players[0].mana == MANA_CAP


def test_end_turn_switches_player_and_resets_cycle():
    state = GameState(seed=1)
    state.players[1].cycled_this_turn = True
    end_turn(state)
    assert state.current_player == 1
    assert state.turn == 2
    assert state.players[1].cycled_this_turn is False


def test_movement_order_is_relative_to_each_player():
    assert movement_order(0)[0] == (0, 0)
    assert movement_order(0)[-1] == (4, 3)
    assert movement_order(1)[0] == (4, 3)
    assert movement_order(1)[-1] == (0, 0)


def test_player_1_moves_up():
    state = GameState(seed=1)
    unit = add_unit(state, 3, 1, owner=0, strength=2)
    move_units(state, 0)
    assert state.board.get(3, 1) is None
    assert state.board.get(2, 1) is unit


def test_player_2_moves_down():
    state = GameState(seed=1)
    unit = add_unit(state, 1, 1, owner=1, strength=2)
    move_units(state, 1)
    assert state.board.get(1, 1) is None
    assert state.board.get(2, 1) is unit


def test_only_the_moving_players_units_move():
    state = GameState(seed=1)
    enemy = add_unit(state, 1, 1, owner=1, strength=2)
    move_units(state, 0)
    assert state.board.get(1, 1) is enemy


def test_blocked_by_friendly_unit():
    state = GameState(seed=1)
    front = add_unit(state, 2, 1, owner=0, strength=2)
    back = add_unit(state, 3, 1, owner=0, strength=2)
    move_forward(state, 3, 1)
    assert state.board.get(2, 1) is front
    assert state.board.get(3, 1) is back


def test_column_of_units_advances_together():
    state = GameState(seed=1)
    front = add_unit(state, 2, 1, owner=0, strength=2)
    back = add_unit(state, 3, 1, owner=0, strength=2)
    move_units(state, 0)
    assert state.board.get(1, 1) is front
    assert state.board.get(2, 1) is back


def test_attacker_wins_and_takes_the_tile():
    state = GameState(seed=1)
    attacker = add_unit(state, 3, 0, owner=0, strength=5)
    add_unit(state, 2, 0, owner=1, strength=3)
    move_forward(state, 3, 0)
    assert state.board.get(3, 0) is None
    assert state.board.get(2, 0) is attacker
    assert attacker.strength == 2


def test_equal_strength_units_both_die():
    state = GameState(seed=1)
    add_unit(state, 3, 0, owner=0, strength=3)
    add_unit(state, 2, 0, owner=1, strength=3)
    move_forward(state, 3, 0)
    assert state.board.get(3, 0) is None
    assert state.board.get(2, 0) is None


def test_attacker_loses_and_defender_is_weakened():
    state = GameState(seed=1)
    add_unit(state, 3, 0, owner=0, strength=3)
    defender = add_unit(state, 2, 0, owner=1, strength=5)
    move_forward(state, 3, 0)
    assert state.board.get(3, 0) is None
    assert state.board.get(2, 0) is defender
    assert defender.strength == 2


def test_unit_hits_enemy_base_and_dies():
    state = GameState(seed=1)
    add_unit(state, 0, 2, owner=0, strength=3)
    move_forward(state, 0, 2)
    assert state.board.get(0, 2) is None
    assert state.players[1].base_health == BASE_HEALTH - 3


def test_player_2_unit_hits_player_1_base():
    state = GameState(seed=1)
    add_unit(state, 4, 2, owner=1, strength=4)
    move_forward(state, 4, 2)
    assert state.board.get(4, 2) is None
    assert state.players[0].base_health == BASE_HEALTH - 4


def test_destroying_base_sets_winner():
    state = GameState(seed=1)
    state.players[1].base_health = 3
    add_unit(state, 0, 2, owner=0, strength=5)
    move_forward(state, 0, 2)
    assert state.players[1].base_health == 0
    assert state.winner == 0


def test_movement_stops_once_game_is_won():
    state = GameState(seed=1)
    state.players[0].base_health = 1
    left = add_unit(state, 4, 3, owner=1, strength=2)
    right = add_unit(state, 4, 0, owner=1, strength=2)
    move_units(state, 1)
    assert state.winner == 1
    assert state.board.get(4, 3) is None
    assert state.board.get(4, 0) is right
