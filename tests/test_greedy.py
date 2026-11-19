from agents.evaluation import WIN_SCORE, evaluate
from agents.greedy_agent import GreedyAgent
from agents.random_agent import RandomAgent
from engine.cards import Card
from engine.draw import setup_deck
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


def test_evaluate_wins_and_losses():
    state = make_state()
    state.winner = 0
    assert evaluate(state, 0) == WIN_SCORE
    assert evaluate(state, 1) == -WIN_SCORE


def test_evaluate_rewards_base_health_lead():
    state = make_state()
    state.players[1].base_health -= 2
    assert evaluate(state, 0) > 0
    assert evaluate(state, 1) < 0


def test_evaluate_rewards_strength_and_advancing():
    state = make_state()
    state.board.place(4, 0, Unit(0, "finisher", 3))
    back = evaluate(state, 0)
    state.board.remove(4, 0)
    state.board.place(2, 0, Unit(0, "finisher", 3))
    forward = evaluate(state, 0)
    assert back > 0
    assert forward > back


def test_evaluate_is_symmetric():
    state = make_state()
    state.board.place(3, 1, Unit(0, "finisher", 3))
    state.board.place(1, 2, Unit(1, "finisher", 5))
    assert evaluate(state, 0) == -evaluate(state, 1)


def test_greedy_takes_a_winning_move():
    state = make_state()
    state.players[1].base_health = 1
    state.board.place(1, 3, Unit(0, "filler0", 1))
    state.players[0].hand = ["finisher"]

    action = GreedyAgent(seed=1).choose_action(state)
    apply_action(state, action)
    assert state.winner == 0


def test_greedy_only_chooses_legal_moves():
    state = new_game(2, "test")
    agent = GreedyAgent(seed=2)
    for i in range(40):
        if state.winner is not None:
            break
        action = agent.choose_action(state)
        matches = 0
        for legal in legal_actions(state):
            if legal.kind == action.kind and legal.card_id == action.card_id and legal.row == action.row and legal.col == action.col:
                matches += 1
        assert matches == 1
        apply_action(state, action)


def test_greedy_beats_random_most_of_the_time():
    greedy_wins = 0
    for seed in range(20):
        state = new_game(seed, "test")
        agents = [GreedyAgent(seed), RandomAgent(seed)]
        if seed % 2 == 1:
            agents = [RandomAgent(seed), GreedyAgent(seed)]
        while state.winner is None:
            apply_action(state, agents[state.current_player].choose_action(state))
        if isinstance(agents[state.winner], GreedyAgent):
            greedy_wins += 1
    assert greedy_wins >= 15
