import json

import pytest

from agents.random_agent import RandomAgent
from engine.cards import Card
from engine.draw import DeckCard, draw_card, next_weight, return_to_deck, setup_deck
from engine.rules import apply_action, cycle, end_turn, legal_actions, play_card
from engine.setup import deck_names, load_deck, new_game
from engine.state import GameState

CARD_IDS = ["a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l"]


def make_state(seed=1):
    cards = {}
    for card_id in CARD_IDS:
        cards[card_id] = Card(card_id, card_id.upper(), "unit", 1, 1, 0)
    return GameState(seed, cards)


def test_next_weight():
    assert next_weight(1) == pytest.approx(101.6)
    assert next_weight(101.6) == pytest.approx(262.56)


def test_setup_deck_deals_four_and_keeps_eight():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)
    player = state.players[0]
    assert len(player.hand) == 4
    assert len(player.deck) == 8


def test_setup_deck_uses_opening_weights():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)

    expected = []
    weight = 1
    for i in range(12):
        expected.append(weight)
        weight = next_weight(weight)

    for entry in state.players[0].deck:
        assert entry.weight in expected


def test_same_seed_gives_same_hand():
    first = make_state(seed=7)
    second = make_state(seed=7)
    setup_deck(first, 0, CARD_IDS)
    setup_deck(second, 0, CARD_IDS)
    assert first.players[0].hand == second.players[0].hand


def test_draw_never_picks_zero_weight_card():
    state = make_state()
    state.players[0].deck = [DeckCard("a", 0), DeckCard("b", 5)]
    assert draw_card(state, 0) == "b"
    assert state.players[0].hand == ["b"]
    assert len(state.players[0].deck) == 1


def test_return_to_deck_reweighs_and_adds_at_one():
    state = make_state()
    state.players[0].deck = [DeckCard("a", 1), DeckCard("b", 0)]
    return_to_deck(state, 0, "c")
    weights = []
    for entry in state.players[0].deck:
        weights.append(entry.weight)
    assert weights == [pytest.approx(101.6), 100, 1]
    assert state.players[0].deck[-1].card_id == "c"


def test_played_card_goes_back_into_deck():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)
    card_id = state.players[0].hand[0]
    play_card(state, card_id, 4, 0)
    deck = state.players[0].deck
    assert len(deck) == 9
    assert deck[-1].card_id == card_id
    assert deck[-1].weight == 1


def test_end_turn_refills_hand():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)
    play_card(state, state.players[0].hand[0], 4, 0)
    assert len(state.players[0].hand) == 3
    end_turn(state)
    assert len(state.players[0].hand) == 4


def test_cycle_swaps_a_card():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)
    player = state.players[0]
    card_id = player.hand[0]
    cycle(state, card_id)
    assert len(player.hand) == 4
    assert len(player.deck) == 8
    assert player.cycled_this_turn is True
    assert player.mana == 3


class AlwaysPicksLast:
    def random(self):
        return 0.9999


def test_cycled_card_cannot_be_drawn_back():
    state = make_state()
    state.rng = AlwaysPicksLast()
    player = state.players[0]
    player.hand = ["a"]
    player.deck = [DeckCard("b", 1)]
    cycle(state, "a")
    assert player.hand == ["b"]
    assert player.deck[0].card_id == "a"
    assert player.deck[0].weight == 1


def test_can_only_cycle_once_per_turn():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)
    cycle(state, state.players[0].hand[0])
    with pytest.raises(ValueError):
        cycle(state, state.players[0].hand[0])


def test_cycle_actions_disappear_after_cycling():
    state = make_state()
    setup_deck(state, 0, CARD_IDS)
    cycles = [action for action in legal_actions(state) if action.kind == "cycle"]
    assert len(cycles) == 4

    cycle(state, state.players[0].hand[0])
    cycles = [action for action in legal_actions(state) if action.kind == "cycle"]
    assert cycles == []


def test_duplicate_cards_are_listed_once():
    state = make_state()
    state.players[0].hand = ["a", "a"]
    plays = [action for action in legal_actions(state) if action.kind == "play"]
    cycles = [action for action in legal_actions(state) if action.kind == "cycle"]
    assert len(plays) == 4
    assert len(cycles) == 1


def test_new_game_with_test_deck():
    state = new_game(1, "test")
    for player in state.players:
        assert len(player.hand) == 4
        assert len(player.deck) == 8
    assert len(state.cards) == 12
    assert sorted(state.deck_lists[0]) == sorted(state.cards)


def test_each_player_can_have_a_different_deck():
    state = new_game(1, ["starter", "test"])
    hand_and_deck = []
    for player in state.players:
        cards = list(player.hand)
        for entry in player.deck:
            cards.append(entry.card_id)
        hand_and_deck.append(cards)

    assert "felflares_lvl1" in state.deck_lists[0]
    assert "recruits_1" in state.deck_lists[1]
    for card_id in hand_and_deck[0]:
        assert card_id in state.deck_lists[0]
    for card_id in hand_and_deck[1]:
        assert card_id in state.deck_lists[1]
    # Both decks' cards are known to the game, plus the Knight that Call for Aid spawns
    assert "felflares_lvl1" in state.cards
    assert "recruits_1" in state.cards
    assert "knight" in state.cards


def test_deck_names_lists_the_deck_files():
    names = deck_names()
    assert "starter" in names
    assert "test" in names


def test_load_deck_rejects_wrong_size(tmp_path):
    path = tmp_path / "deck.json"
    path.write_text(json.dumps({"name": "Small", "cards": ["a", "b"]}))
    with pytest.raises(ValueError):
        load_deck(path, {"a": None, "b": None})


def test_load_deck_rejects_unknown_card(tmp_path):
    path = tmp_path / "deck.json"
    path.write_text(json.dumps({"name": "Bad", "cards": ["a"] * 11 + ["missing"]}))
    with pytest.raises(ValueError):
        load_deck(path, {"a": None})


def test_random_agents_finish_a_game():
    state = new_game(3, "test")
    agent = RandomAgent(seed=3)
    for i in range(5000):
        if state.winner is not None:
            break
        apply_action(state, agent.choose_action(state))
    assert state.winner is not None
