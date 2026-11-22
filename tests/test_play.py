import json

import pytest

from engine.actions import Action
from engine.cards import Card, load_cards
from engine.rules import (
    apply_action,
    frontline,
    legal_actions,
    placement_tiles,
    play_card,
)
from engine.state import BASE_HEALTH, GameState, Unit


def make_state(hand):
    cards = {
        "small": Card("small", "Small", "unit", 1, 1, 0),
        "big": Card("big", "Big", "unit", 2, 5, 0),
        "runner": Card("runner", "Runner", "unit", 2, 5, 1),
        "sprinter": Card("sprinter", "Sprinter", "unit", 3, 5, 2),
        "costly": Card("costly", "Costly", "unit", 9, 9, 0),
    }
    state = GameState(seed=1, cards=cards)
    state.players[0].hand = hand
    return state


def add_unit(state, row, col, owner, strength):
    state.cards["test"] = Card("test", "Test", "unit", 1, 1, 1)
    unit = Unit(owner=owner, card_id="test", strength=strength)
    state.board.place(row, col, unit)
    return unit


def test_load_cards(tmp_path):
    path = tmp_path / "cards.json"
    path.write_text(json.dumps({
        "scout": {"name": "Scout", "type": "unit", "cost": 1, "strength": 2, "movement": 1}
    }))
    cards = load_cards(path)
    assert cards["scout"].name == "Scout"
    assert cards["scout"].cost == 1
    assert cards["scout"].strength == 2
    assert cards["scout"].movement == 1
    assert not cards["scout"].token


def test_load_token_without_cost_or_strength(tmp_path):
    path = tmp_path / "cards.json"
    path.write_text(json.dumps({
        "knight": {"name": "Knight", "type": "unit", "unit_type": "Knight", "token": True}
    }))
    cards = load_cards(path)
    assert cards["knight"].token
    assert cards["knight"].cost is None
    assert cards["knight"].strength is None


def test_frontline_with_no_units_is_baseline():
    state = make_state([])
    assert frontline(state, 0) == 4
    assert frontline(state, 1) == 0


def test_frontline_follows_furthest_unit():
    state = make_state([])
    add_unit(state, 3, 0, owner=0, strength=1)
    add_unit(state, 2, 3, owner=0, strength=1)
    assert frontline(state, 0) == 2


def test_frontline_stops_one_row_before_enemy_base():
    state = make_state([])
    add_unit(state, 0, 0, owner=0, strength=1)
    add_unit(state, 4, 0, owner=1, strength=1)
    assert frontline(state, 0) == 1
    assert frontline(state, 1) == 3


def test_placement_tiles_cover_baseline_to_frontline():
    state = make_state([])
    assert placement_tiles(state, 0) == [(4, 0), (4, 1), (4, 2), (4, 3)]

    add_unit(state, 3, 2, owner=0, strength=1)
    tiles = placement_tiles(state, 0)
    assert len(tiles) == 7
    assert (3, 2) not in tiles


def test_play_card_spends_mana_and_places_unit():
    state = make_state(["big", "small"])
    play_card(state, "big", 4, 1)
    unit = state.board.get(4, 1)
    assert unit.card_id == "big"
    assert unit.owner == 0
    assert unit.strength == 5
    assert state.players[0].mana == 1
    assert state.players[0].hand == ["small"]


def test_cannot_play_card_not_in_hand():
    state = make_state(["small"])
    with pytest.raises(ValueError):
        play_card(state, "big", 4, 1)


def test_cannot_play_card_without_enough_mana():
    state = make_state(["costly"])
    with pytest.raises(ValueError):
        play_card(state, "costly", 4, 1)


def test_cannot_play_past_frontline():
    state = make_state(["small"])
    with pytest.raises(ValueError):
        play_card(state, "small", 2, 1)


def test_initial_movement_moves_forward():
    state = make_state(["sprinter"])
    play_card(state, "sprinter", 4, 0)
    assert state.board.get(4, 0) is None
    assert state.board.get(2, 0).card_id == "sprinter"


def test_initial_movement_attacks_enemy_in_front():
    state = make_state(["runner"])
    add_unit(state, 3, 0, owner=1, strength=2)
    play_card(state, "runner", 4, 0)
    unit = state.board.get(3, 0)
    assert unit.card_id == "runner"
    assert unit.strength == 3


def test_attack_in_front_comes_before_side():
    state = make_state(["runner"])
    add_unit(state, 3, 0, owner=1, strength=1)
    side = add_unit(state, 4, 1, owner=1, strength=1)
    play_card(state, "runner", 4, 0)
    assert state.board.get(3, 0).card_id == "runner"
    assert state.board.get(4, 1) is side


def test_side_attack_prefers_inward():
    state = make_state(["runner"])
    add_unit(state, 3, 3, owner=0, strength=1)
    add_unit(state, 3, 0, owner=1, strength=1)
    add_unit(state, 3, 2, owner=1, strength=1)
    play_card(state, "runner", 3, 1)
    assert state.board.get(3, 2).card_id == "runner"
    assert state.board.get(3, 0).owner == 1


def test_side_attack_goes_outward_when_inward_is_empty():
    state = make_state(["runner"])
    add_unit(state, 3, 3, owner=0, strength=1)
    add_unit(state, 3, 0, owner=1, strength=1)
    play_card(state, "runner", 3, 1)
    assert state.board.get(3, 0).card_id == "runner"
    assert state.board.get(3, 1) is None


def test_side_attack_comes_before_moving_forward():
    state = make_state(["runner"])
    add_unit(state, 4, 1, owner=1, strength=1)
    play_card(state, "runner", 4, 0)
    assert state.board.get(4, 1).card_id == "runner"
    assert state.board.get(3, 0) is None


def test_initial_movement_blocked_by_friendly_unit():
    state = make_state(["runner"])
    add_unit(state, 3, 0, owner=0, strength=1)
    play_card(state, "runner", 4, 0)
    assert state.board.get(4, 0).card_id == "runner"


def test_movement_stops_when_attacker_dies():
    state = make_state(["sprinter"])
    add_unit(state, 3, 0, owner=1, strength=9)
    play_card(state, "sprinter", 4, 0)
    assert state.board.get(4, 0) is None
    assert state.board.get(3, 0).strength == 4


def test_base_comes_before_side_enemy():
    state = make_state(["sprinter"])
    add_unit(state, 1, 3, owner=0, strength=1)
    add_unit(state, 0, 1, owner=1, strength=1)
    play_card(state, "sprinter", 1, 0)
    assert state.board.get(0, 0) is None
    assert state.board.get(0, 1).owner == 1
    assert state.players[1].base_health == BASE_HEALTH - 5


def test_legal_actions_lists_affordable_cards_on_each_tile():
    state = make_state(["small", "costly"])
    actions = legal_actions(state)
    plays = [action for action in actions if action.kind == "play"]
    assert len(plays) == 4
    assert actions[-1].kind == "end_turn"


def test_no_legal_actions_after_game_ends():
    state = make_state(["small"])
    state.winner = 1
    assert legal_actions(state) == []


def test_apply_action_plays_and_ends_turn():
    state = make_state(["small"])
    apply_action(state, Action("play", "small", 4, 2))
    assert state.board.get(4, 2).card_id == "small"
    apply_action(state, Action("end_turn"))
    assert state.current_player == 1


def test_load_cards_reads_faction_and_defaults_to_neutral(tmp_path):
    path = tmp_path / "cards.json"
    path.write_text(json.dumps({
        "scout": {"name": "Scout", "type": "unit", "cost": 1, "strength": 2, "movement": 1, "faction": "Winter"},
        "guard": {"name": "Guard", "type": "unit", "cost": 2, "strength": 4, "movement": 0},
    }))
    cards = load_cards(path)
    assert cards["scout"].faction == "Winter"
    assert cards["guard"].faction == "Neutral"
