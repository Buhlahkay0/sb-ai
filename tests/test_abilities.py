import random
from pathlib import Path

from agents.random_agent import RandomAgent
from engine.actions import Action
from engine.cards import load_cards
from engine.frontline import frontline
from engine.rules import apply_action, end_turn, fight, legal_actions
from engine.setup import new_game
from engine.state import BASE_HEALTH, GameState, Unit

CARDS = load_cards(Path(__file__).parent.parent / "data" / "cards.json")


def make_state(hand):
    state = GameState(seed=1, cards=CARDS)
    state.players[0].hand = hand
    state.players[0].mana = 20
    return state


def add(state, row, col, owner, card_id, strength):
    unit = Unit(owner, card_id, strength, 100 + row * 10 + col)
    state.board.place(row, col, unit)
    return unit


def play(state, card_id, row=None, col=None):
    apply_action(state, Action("play", card_id, row, col))


def test_drakes_hit_every_non_dragon_unit_in_front():
    state = make_state(["conflicted_drakes_lvl1"])
    ours = add(state, 3, 1, 0, "heroic_soldiers_lvl1", 7)
    theirs = add(state, 1, 1, 1, "heroic_soldiers_lvl1", 7)
    dragon = add(state, 0, 1, 1, "conflicted_drakes_lvl1", 3)
    side = add(state, 1, 2, 1, "heroic_soldiers_lvl1", 7)
    play(state, "conflicted_drakes_lvl1", 4, 1)
    assert ours.strength == 5
    assert theirs.strength == 5
    assert dragon.strength == 3
    assert side.strength == 7


def test_felflares_hit_one_surrounding_enemy_and_can_kill_it():
    state = make_state(["felflares_lvl1"])
    add(state, 3, 0, 1, "gifted_recruits_lvl1", 1)
    far = add(state, 1, 0, 1, "gifted_recruits_lvl1", 1)
    play(state, "felflares_lvl1", 4, 1)
    assert state.board.get(3, 0) is None
    assert far.strength == 1


def test_felflares_can_hit_a_structure():
    state = make_state(["felflares_lvl1"])
    fort = add(state, 3, 2, 1, "fort_of_ebonrock_lvl1", 5)
    play(state, "felflares_lvl1", 4, 1)
    assert fort.strength == 1


def test_personal_servers_buff_another_friendly_unit():
    state = make_state(["personal_servers_lvl1"])
    friend = add(state, 3, 3, 0, "gifted_recruits_lvl1", 1)
    play(state, "personal_servers_lvl1", 4, 0)
    assert friend.strength == 4
    assert state.board.get(3, 0).strength == 1


def test_green_prototypes_death_buffs_and_vitalizes_an_enemy_unit():
    state = make_state([])
    add(state, 2, 0, 0, "green_prototypes_lvl1", 1)
    add(state, 1, 0, 1, "gifted_recruits_lvl1", 1)
    enemy = add(state, 0, 3, 1, "gifted_recruits_lvl1", 1)
    add(state, 0, 2, 1, "fort_of_ebonrock_lvl1", 5)

    # Prototypes and the Recruits trade, and the only enemy unit left gets the gift
    state.current_player = 1
    end_turn(state)
    assert state.board.get(2, 0) is None
    assert state.board.get(1, 0) is None
    assert enemy.strength == 2
    assert enemy.vitalized


def test_units_that_kill_each_other_both_die_and_the_defender_resolves_first():
    state = make_state([])
    state.record_events = True
    attacker = add(state, 3, 0, 0, "green_prototypes_lvl1", 1)
    defender = add(state, 2, 0, 1, "green_prototypes_lvl1", 1)
    our_other = add(state, 4, 3, 0, "gifted_recruits_lvl1", 1)
    their_other = add(state, 0, 3, 1, "gifted_recruits_lvl1", 1)

    # The dying attacker can't receive the defender's gift, so it goes to our other unit
    fight(state, 3, 0, 2, 0)
    assert state.board.get(3, 0) is None
    assert state.board.get(2, 0) is None
    assert our_other.strength == 2
    assert our_other.vitalized
    assert their_other.strength == 2
    assert their_other.vitalized

    deaths = []
    for event in state.events:
        if event["kind"] == "die":
            deaths.append(event["unit"])
    assert deaths == [defender.unit_id, attacker.unit_id]


def test_vitalized_unit_gains_strength_before_moving():
    state = make_state([])
    unit = add(state, 3, 0, 0, "gifted_recruits_lvl1", 1)
    unit.vitalized = True
    state.current_player = 1
    end_turn(state)
    assert state.board.get(2, 0) is unit
    assert unit.strength == 2


def test_on_death_fires_when_hitting_the_base():
    state = make_state([])
    add(state, 0, 0, 0, "green_prototypes_lvl1", 1)
    enemy = add(state, 2, 3, 1, "gifted_recruits_lvl1", 1)
    state.current_player = 1
    end_turn(state)
    assert state.players[1].base_health == BASE_HEALTH - 1
    assert enemy.strength == 2


def test_execution_targets_only_enemies():
    state = make_state(["execution_lvl1"])
    add(state, 3, 0, 0, "gifted_recruits_lvl1", 1)
    add(state, 1, 2, 1, "heroic_soldiers_lvl1", 7)
    add(state, 0, 0, 1, "fort_of_ebonrock_lvl1", 5)
    targets = []
    for action in legal_actions(state):
        if action.card_id == "execution_lvl1" and action.kind == "play":
            targets.append((action.row, action.col))
    assert sorted(targets) == [(0, 0), (1, 2)]

    play(state, "execution_lvl1", 0, 0)
    assert state.board.get(0, 0) is None


def test_execution_cannot_be_cast_without_a_target():
    state = make_state(["execution_lvl1"])
    for action in legal_actions(state):
        assert not (action.kind == "play" and action.card_id == "execution_lvl1")


def test_bladestorm_hits_every_enemy():
    state = make_state(["bladestorm_lvl1"])
    ours = add(state, 3, 0, 0, "gifted_recruits_lvl1", 1)
    add(state, 1, 0, 1, "gifted_recruits_lvl1", 1)
    big = add(state, 1, 1, 1, "heroic_soldiers_lvl1", 7)
    fort = add(state, 0, 3, 1, "fort_of_ebonrock_lvl1", 5)
    play(state, "bladestorm_lvl1")
    assert ours.strength == 1
    assert state.board.get(1, 0) is None
    assert big.strength == 6
    assert fort.strength == 4


def test_call_for_aid_spawns_knights_on_empty_bordering_tiles():
    state = make_state(["call_for_aid_lvl1"])
    add(state, 3, 1, 0, "gifted_recruits_lvl1", 1)
    add(state, 2, 1, 1, "gifted_recruits_lvl1", 1)
    play(state, "call_for_aid_lvl1", 3, 1)
    spawned = [state.board.get(4, 1), state.board.get(3, 0), state.board.get(3, 2)]
    for unit in spawned:
        assert unit.card_id == "knight"
        assert unit.strength == 4
        assert unit.owner == 0
    assert state.board.get(2, 1).owner == 1


def test_structure_stays_put_and_pushes_the_front_line():
    state = make_state(["fort_of_ebonrock_lvl1"])
    add(state, 3, 0, 0, "gifted_recruits_lvl1", 1)
    play(state, "fort_of_ebonrock_lvl1", 3, 2)
    state.board.remove(3, 0)
    assert frontline(state, 0) == 3
    end_turn(state)
    end_turn(state)
    assert state.board.get(3, 2).card_id == "fort_of_ebonrock_lvl1"


def test_units_attack_structures():
    state = make_state([])
    add(state, 2, 0, 1, "heroic_soldiers_lvl1", 7)
    fort = add(state, 3, 0, 0, "fort_of_ebonrock_lvl1", 5)
    end_turn(state)
    assert state.board.get(3, 0).owner == 1
    assert state.board.get(3, 0).strength == 2
    assert fort.strength == 0


def test_starter_deck_games_finish():
    for seed in range(3):
        state = new_game(seed, "starter")
        assert "knight" in state.cards
        agents = [RandomAgent(seed), RandomAgent(seed + 1)]
        turns = 0
        while state.winner is None and turns < 500:
            apply_action(state, agents[state.current_player].choose_action(state))
            turns += 1
        assert state.winner is not None
