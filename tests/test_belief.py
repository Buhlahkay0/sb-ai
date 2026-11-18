import random

from agents.random_agent import RandomAgent
from engine.actions import Action
from engine.belief import determinize, guess_weights, observation
from engine.cards import Card
from engine.draw import DeckCard, setup_deck
from engine.rules import apply_action, play_unit
from engine.setup import new_game
from engine.state import GameState


def played_game(seed, moves):
    state = new_game(seed, "test")
    agent = RandomAgent(seed)
    for i in range(moves):
        if state.winner is None:
            apply_action(state, agent.choose_action(state))
    return state


def all_cards(player):
    cards = list(player.hand)
    for entry in player.deck:
        cards.append(entry.card_id)
    return sorted(cards)


def test_setup_records_deck_lists():
    state = new_game(1, "test")
    assert len(state.deck_lists[0]) == 12
    assert state.deck_lists[0] == state.deck_lists[1]


def test_history_records_plays_and_cycles_in_order():
    state = new_game(1, "test")
    player = state.current_player
    first = state.players[player].hand[0]
    apply_action(state, Action("cycle", first))
    assert state.history[player] == [{"kind": "cycle", "card_id": first}]


def test_observation_hides_the_opponent_hand():
    state = played_game(2, 20)
    seen = observation(state, 0)
    assert seen["hand"] == state.players[0].hand
    assert seen["opponent_hand_size"] == len(state.players[1].hand)
    assert "opponent_hand" not in seen
    assert "deck" not in seen


def test_determinize_keeps_public_information():
    state = played_game(3, 25)
    world = determinize(state, 0, random.Random(1))
    assert world.board.snapshot() == state.board.snapshot()
    assert world.current_player == state.current_player
    assert world.turn == state.turn
    for index in range(2):
        assert world.players[index].base_health == state.players[index].base_health
        assert world.players[index].mana == state.players[index].mana
    assert world.players[0].hand == state.players[0].hand


def test_determinize_keeps_hand_sizes_and_card_counts():
    state = played_game(4, 25)
    world = determinize(state, 0, random.Random(1))
    assert len(world.players[1].hand) == len(state.players[1].hand)
    for index in range(2):
        assert all_cards(world.players[index]) == sorted(state.deck_lists[index])


def test_determinize_does_not_change_the_real_game():
    state = played_game(5, 25)
    real_hand = list(state.players[1].hand)
    determinize(state, 0, random.Random(1))
    assert state.players[1].hand == real_hand


def test_different_seeds_give_different_guesses():
    state = played_game(6, 25)
    guesses = []
    for seed in range(20):
        world = determinize(state, 0, random.Random(seed))
        guesses.append(tuple(sorted(world.players[1].hand)))
    assert len(set(guesses)) > 1


def test_real_hidden_cards_never_leak_into_the_guess():
    real = played_game(7, 25)
    swapped = real.clone()

    # Same information for player 0, different hidden information: the opponent's hand, deck and cycled
    # cards, the weights of player 0's never-drawn cards, and the random generator
    shuffler = random.Random(99)
    opponent = swapped.players[1]
    pile = all_cards(opponent)
    shuffler.shuffle(pile)
    hand_size = len(opponent.hand)
    opponent.hand = pile[:hand_size]
    opponent.deck = []
    for card_id in pile[hand_size:]:
        opponent.deck.append(DeckCard(card_id, shuffler.random() * 1000))

    cycles = 0
    for entry in swapped.history[1]:
        if entry["kind"] == "cycle":
            entry["card_id"] = "guards_3"
            cycles += 1
    assert cycles > 0

    returned = []
    for entry in swapped.history[0]:
        returned.append(entry["card_id"])
    for entry in swapped.players[0].deck:
        if entry.card_id not in returned:
            entry.weight = shuffler.random() * 1000
    swapped.rng = random.Random(12345)

    first = determinize(real, 0, random.Random(5))
    second = determinize(swapped, 0, random.Random(5))

    assert first.players[1].hand == second.players[1].hand
    for index in range(2):
        first_deck = [(entry.card_id, entry.weight) for entry in first.players[index].deck]
        second_deck = [(entry.card_id, entry.weight) for entry in second.players[index].deck]
        assert first_deck == second_deck
    assert first.rng.random() == second.rng.random()


def test_a_card_just_played_is_almost_never_guessed_in_hand():
    cards = {}
    card_ids = []
    for i in range(12):
        card_id = f"card{i}"
        cards[card_id] = Card(card_id, card_id, "unit", 1, 1, 0)
        card_ids.append(card_id)
    state = GameState(1, cards)
    setup_deck(state, 0, card_ids)
    setup_deck(state, 1, card_ids)

    state.current_player = 1
    played = state.players[1].hand[0]
    play_unit(state, played, 0, 0)

    times_guessed = 0
    for seed in range(300):
        world = determinize(state, 0, random.Random(seed))
        if played in world.players[1].hand:
            times_guessed += 1
    assert times_guessed < 10


def test_guess_weights_replays_history():
    rng = random.Random(1)
    copies = guess_weights(["a", "b"], [{"kind": "play", "card_id": "a"}], rng)
    weights = {}
    for copy in copies:
        weights[copy.card_id] = copy.weight
    assert weights["a"] == 1
    assert weights["b"] in [1 * 1.6 + 100, 101.6 * 1.6 + 100]


def test_a_guessed_world_can_be_played_to_the_end():
    state = played_game(8, 20)
    world = determinize(state, state.current_player, random.Random(3))
    agent = RandomAgent(3)
    for i in range(5000):
        if world.winner is not None:
            break
        apply_action(world, agent.choose_action(world))
    assert world.winner is not None


def test_observation_hides_which_card_the_opponent_cycled():
    state = played_game(9, 30)
    seen = observation(state, 0)
    for entry in seen["history"][1]:
        if entry["kind"] == "cycle":
            assert entry["card_id"] is None
    for entry in seen["history"][0]:
        assert entry["card_id"] is not None


def test_own_played_cards_keep_their_exact_weight():
    state = played_game(10, 30)
    real_weights = {}
    for entry in state.players[0].deck:
        real_weights[entry.card_id] = entry.weight

    world = determinize(state, 0, random.Random(1))
    played = []
    for entry in state.history[0]:
        played.append(entry["card_id"])
    checked = 0
    for entry in world.players[0].deck:
        if entry.card_id in played:
            assert entry.weight == real_weights[entry.card_id]
            checked += 1
    assert checked > 0


def test_guess_weights_handles_a_hidden_cycle():
    rng = random.Random(1)
    copies = guess_weights(["a", "b", "c"], [{"kind": "cycle", "card_id": None}], rng)
    weights = []
    for copy in copies:
        weights.append(copy.weight)
    assert weights.count(1) == 1
