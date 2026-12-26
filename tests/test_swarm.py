import json
from pathlib import Path

import pytest

from agents.random_agent import RandomAgent
from engine.actions import Action
from engine.cards import load_cards
from engine.rules import apply_action, end_turn, legal_actions
from engine.setup import new_game
from engine.state import BASE_HEALTH, GameState, Unit

DATA = Path(__file__).parent.parent / "data"
CARDS = load_cards(DATA / "cards.json")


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


def start_our_turn(state):
    state.current_player = 1
    end_turn(state)


def targets_for(state, card_id):
    targets = []
    for action in legal_actions(state):
        if action.kind == "play" and action.card_id == card_id:
            targets.append((action.row, action.col))
    return targets


def test_doppelbocks_spawn_a_satyr_in_front():
    state = make_state(["doppelbocks"])
    play(state, "doppelbocks", 4, 1)
    satyr = state.board.get(3, 1)
    assert satyr.card_id == "satyr"
    assert satyr.strength == 2
    assert satyr.owner == 0


def test_doppelbocks_spawn_nothing_when_the_tile_in_front_is_taken():
    state = make_state(["doppelbocks"])
    add(state, 3, 1, 0, "gifted_recruits", 5)
    play(state, "doppelbocks", 4, 1)
    assert len(state.board.units()) == 2


def test_wild_saberpaws_alone_gain_2_speed():
    state = make_state(["wild_saberpaws"])
    play(state, "wild_saberpaws", 4, 1)
    assert state.board.get(2, 1).card_id == "wild_saberpaws"


def test_wild_saberpaws_with_only_a_diagonal_unit_gain_1_speed():
    state = make_state(["wild_saberpaws"])
    add(state, 3, 0, 0, "gifted_recruits", 5)
    play(state, "wild_saberpaws", 4, 1)
    assert state.board.get(3, 1).card_id == "wild_saberpaws"


def test_wild_saberpaws_with_a_bordering_unit_stay_put():
    state = make_state(["wild_saberpaws"])
    add(state, 4, 0, 0, "gifted_recruits", 5)
    play(state, "wild_saberpaws", 4, 1)
    assert state.board.get(4, 1).card_id == "wild_saberpaws"


def test_lynxes_bordering_an_enemy_gain_strength():
    state = make_state(["razor_sharp_lynxes"])
    add(state, 2, 0, 0, "gifted_recruits", 5)
    add(state, 4, 1, 1, "gifted_recruits", 5)
    play(state, "razor_sharp_lynxes", 3, 1)
    lynxes = state.board.get(2, 1)
    assert lynxes.card_id == "razor_sharp_lynxes"
    assert lynxes.strength == 9


def test_lynxes_without_a_bordering_enemy_gain_speed():
    state = make_state(["razor_sharp_lynxes"])
    play(state, "razor_sharp_lynxes", 4, 1)
    lynxes = state.board.get(2, 1)
    assert lynxes.card_id == "razor_sharp_lynxes"
    assert lynxes.strength == 6


def test_mischiefs_damage_the_enemy_base():
    state = make_state(["mischiefs"])
    play(state, "mischiefs", 4, 1)
    assert state.players[1].base_health == BASE_HEALTH - 2


def test_shady_ghoul_death_spawns_a_satyr_on_a_bordering_tile():
    state = make_state([])
    add(state, 2, 1, 0, "shady_ghoul", 1)
    add(state, 1, 1, 1, "gifted_recruits", 3)
    start_our_turn(state)
    satyrs = []
    for row, col, unit in state.board.units():
        if unit.card_id == "satyr":
            satyrs.append((row, col, unit))
    assert len(satyrs) == 1
    row, col, satyr = satyrs[0]
    # Spawned during movement, so it stays where it spawned
    assert (row, col) in [(3, 1), (2, 0), (2, 2)]
    assert satyr.strength == 5
    assert satyr.owner == 0


def test_demotivating_strike_stops_the_on_death_ability():
    state = make_state(["demotivating_strike"])
    ours = add(state, 3, 0, 0, "gifted_recruits", 5)
    add(state, 1, 1, 1, "green_prototypes", 5)
    play(state, "demotivating_strike", 1, 1)
    assert state.board.get(1, 1) is None
    assert ours.strength == 5
    assert not ours.vitalized


def test_demotivating_strike_disables_a_survivor():
    state = make_state(["demotivating_strike"])
    add(state, 3, 0, 0, "gifted_recruits", 5)
    bucks = add(state, 1, 1, 1, "bucks_of_wasteland", 14)
    friend = add(state, 0, 3, 1, "gifted_recruits", 5)
    play(state, "demotivating_strike", 1, 1)
    assert bucks.strength == 6
    assert bucks.disabled
    assert friend.strength == 5


def test_broken_truce_can_only_target_18_strength_or_less():
    state = make_state(["broken_truce"])
    add(state, 1, 1, 1, "bucks_of_wasteland", 19)
    add(state, 1, 3, 1, "bucks_of_wasteland", 18)
    assert targets_for(state, "broken_truce") == [(1, 3)]


def test_broken_truce_spreads_spare_damage_and_hurts_your_base():
    state = make_state(["broken_truce"])
    add(state, 1, 1, 1, "heroic_soldiers:1", 7)
    add(state, 0, 1, 1, "gifted_recruits", 3)
    add(state, 2, 1, 0, "gifted_recruits", 5)
    far = add(state, 3, 3, 0, "gifted_recruits", 5)
    play(state, "broken_truce", 1, 1)
    # 11 spare damage is more than the 8 strength around the target, so everything around it dies
    assert state.board.get(1, 1) is None
    assert state.board.get(0, 1) is None
    assert state.board.get(2, 1) is None
    assert far.strength == 5
    assert state.players[0].base_health == BASE_HEALTH - 3


def test_broken_truce_can_lose_you_the_game():
    state = make_state(["broken_truce"])
    add(state, 1, 1, 1, "gifted_recruits", 5)
    state.players[0].base_health = 3
    play(state, "broken_truce", 1, 1)
    assert state.winner == 1


def test_pillars_of_doom_hit_the_base_before_units_move():
    state = make_state([])
    state.record_events = True
    add(state, 1, 0, 1, "pillars_of_doom", 8)
    add(state, 1, 3, 1, "gifted_recruits", 5)
    state.current_player = 0
    end_turn(state)
    assert state.players[0].base_health == BASE_HEALTH - 4

    kinds = []
    for event in state.events:
        kinds.append(event["kind"])
    assert kinds.index("base_damage") < kinds.index("move")


def test_bucks_give_survived_spell_damage_to_two_other_friendly_units():
    state = make_state(["execution:1"])
    add(state, 1, 1, 1, "bucks_of_wasteland", 14)
    friends = [add(state, 0, 0, 1, "gifted_recruits", 1), add(state, 0, 2, 1, "gifted_recruits", 1),
               add(state, 0, 3, 1, "gifted_recruits", 1)]
    play(state, "execution:1", 1, 1)
    strengths = []
    for friend in friends:
        strengths.append(friend.strength)
    assert sorted(strengths) == [1, 6, 6]


def test_bucks_give_survived_combat_damage():
    state = make_state([])
    add(state, 2, 1, 0, "gifted_recruits", 5)
    bucks = add(state, 1, 1, 1, "bucks_of_wasteland", 14)
    friend = add(state, 0, 3, 1, "gifted_recruits", 1)
    start_our_turn(state)
    assert bucks.strength == 9
    assert friend.strength == 6


def test_swarm_games_finish():
    for seed in range(3):
        for decks in [["swarm", "swarm"], ["starter", "swarm"]]:
            state = new_game(seed, decks)
            assert "satyr" in state.cards
            agents = [RandomAgent(seed), RandomAgent(seed + 1)]
            actions = 0
            while state.winner is None and actions < 2000:
                apply_action(state, agents[state.current_player].choose_action(state))
                actions += 1
            assert state.winner is not None


@pytest.mark.parametrize("deck, level", [("starter", 1), ("swarm", 5)])
def test_tournament_cards_match_the_full_card_set(deck, level):
    """The Python engine has its own card file, so make sure it doesn't fall behind when a card gets updated."""
    ours = json.loads((DATA / "cards.json").read_text())
    full_set = json.loads((DATA / "all_cards.json").read_text())
    # Not the ability's text, because the two files name spawned units differently
    numbers = ["type", "cost", "strength", "movement", "ability_id", "amount", "second_amount", "target",
               "target_max_strength"]
    for card_id in json.loads((DATA / "decks" / f"{deck}.json").read_text())["cards"]:
        for field in numbers:
            expected = full_set[card_id.split(":")[0]].get(field)
            if isinstance(expected, list):
                expected = expected[level - 1]
            assert ours[card_id].get(field) == expected, f"{card_id} has the wrong {field}"
