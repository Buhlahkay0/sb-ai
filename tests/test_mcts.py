import time

from agents.mcts_agent import MCTSAgent, action_key, split
from agents.random_agent import RandomAgent
from engine.cards import Card
from engine.draw import DeckCard, setup_deck
from engine.rules import apply_action, legal_actions
from engine.setup import new_game
from engine.state import GameState, Unit


def make_state():
    cards = {"finisher": Card("finisher", "Finisher", "unit", 1, 3, 2)}
    card_ids = ["finisher"]
    for i in range(11):
        card_id = f"filler{i}"
        cards[card_id] = Card(card_id, card_id, "unit", 9, 1, 0)
        card_ids.append(card_id)
    state = GameState(1, cards)
    setup_deck(state, 0, card_ids)
    setup_deck(state, 1, card_ids)
    return state


def played_game(seed, moves):
    state = new_game(seed, "test")
    agent = RandomAgent(seed)
    for i in range(moves):
        if state.winner is None:
            apply_action(state, agent.choose_action(state))
    return state


def test_mcts_takes_a_winning_move():
    state = make_state()
    state.players[1].base_health = 1
    state.board.place(1, 3, Unit(0, "filler0", 1))
    state.players[0].hand = ["finisher"]

    action = MCTSAgent(seed=1, iterations=200).choose_action(state)
    apply_action(state, action)
    assert state.winner == 0


def test_mcts_only_chooses_legal_moves():
    state = new_game(2, "test")
    agent = MCTSAgent(seed=2, iterations=50)
    for i in range(15):
        if state.winner is not None:
            break
        action = agent.choose_action(state)
        legal_keys = []
        for legal in legal_actions(state):
            legal_keys.append(action_key(legal))
        assert action_key(action) in legal_keys
        apply_action(state, action)


def test_mcts_ends_turn_right_away_when_that_is_the_only_move():
    state = make_state()
    state.players[0].hand = []
    action = MCTSAgent(seed=1, seconds=10).choose_action(state)
    assert action.kind == "end_turn"


def test_mcts_stays_within_its_thinking_time():
    state = played_game(3, 4)
    start = time.perf_counter()
    MCTSAgent(seed=3, seconds=0.2).choose_action(state)
    assert time.perf_counter() - start < 0.6


def test_mcts_never_peeks_at_hidden_cards():
    real = played_game(4, 10)
    swapped = real.clone()

    # Give the opponent a different hand, and give the game a different random generator
    other = 1 - real.current_player
    opponent = swapped.players[other]
    pile = list(opponent.hand)
    for entry in opponent.deck:
        pile.append(entry.card_id)
    pile.reverse()
    hand_size = len(opponent.hand)
    opponent.hand = pile[:hand_size]
    opponent.deck = []
    for card_id in pile[hand_size:]:
        opponent.deck.append(DeckCard(card_id, 500))
    swapped.rng.seed(777)

    first = MCTSAgent(seed=5, iterations=100).choose_action(real)
    second = MCTSAgent(seed=5, iterations=100).choose_action(swapped)
    assert action_key(first) == action_key(second)



def test_mcts_with_a_fixed_number_of_worlds():
    state = played_game(6, 4)
    agent = MCTSAgent(seed=6, iterations=60, worlds=3)
    action = agent.choose_action(state)
    legal_keys = []
    for legal in legal_actions(state):
        legal_keys.append(action_key(legal))
    assert action_key(action) in legal_keys


def test_fixed_worlds_still_stays_within_its_thinking_time():
    state = played_game(7, 4)
    start = time.perf_counter()
    MCTSAgent(seed=7, seconds=0.2, worlds=4).choose_action(state)
    assert time.perf_counter() - start < 0.6


def test_split_shares_work_evenly():
    shares = []
    for index in range(4):
        shares.append(split(10, 4, index))
    assert shares == [3, 3, 2, 2]


def test_parallel_search_uses_every_iteration_and_is_repeatable():
    state = played_game(8, 4)
    first = MCTSAgent(seed=8, iterations=120, worlds=4, workers=2)
    second = MCTSAgent(seed=8, iterations=120, worlds=4, workers=2)
    player = state.current_player
    votes = first.collect_votes_in_parallel(state, player, time.perf_counter())
    total = 0
    for key in votes:
        total += votes[key]
    assert total == 120
    assert votes == second.collect_votes_in_parallel(state, player, time.perf_counter())


def test_parallel_search_stays_within_its_thinking_time():
    state = played_game(9, 4)
    agent = MCTSAgent(seed=9, seconds=0.3, worlds=4, workers=2)
    # The first move also starts the helper processes, so time the second one
    agent.choose_action(state)
    start = time.perf_counter()
    agent.choose_action(state)
    assert time.perf_counter() - start < 0.8
