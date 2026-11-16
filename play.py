import random

from agents.random_agent import RandomAgent
from engine.render import render
from engine.rules import apply_action, legal_actions
from engine.setup import new_game

DECK = "starter"


def main():
    print("1) Play against another person")
    print("2) Play against the random AI")
    choice = input("> ").strip()

    ai_player = None
    agent = None
    if choice == "2":
        ai_player = 1
        agent = RandomAgent()

    seed = random.randrange(1000000)
    print(f"Game seed: {seed}")
    state = new_game(seed, DECK)

    while state.winner is None:
        if state.current_player == ai_player:
            action = agent.choose_action(state)
            print(f"AI {describe(state, action)}")
        else:
            action = ask_for_action(state)
        apply_action(state, action)

    print()
    print(render(state))
    print(f"Player {state.winner + 1} wins!")


def ask_for_action(state):
    player = state.players[state.current_player]
    while True:
        print()
        print(render(state))
        show_hand(state)
        text = input("Card number to play, c <number> to cycle, e to end turn: ")
        parts = text.strip().lower().split()

        action = None
        if parts == ["e"]:
            action = find_action(state, "end_turn")
        elif len(parts) == 2 and parts[0] == "c" and is_card_number(parts[1], player):
            card_id = player.hand[int(parts[1]) - 1]
            action = find_action(state, "cycle", card_id)
        elif len(parts) == 1 and is_card_number(parts[0], player):
            card_id = player.hand[int(parts[0]) - 1]
            tile = input("Tile as row col: ").split()
            if len(tile) == 2 and tile[0].isdigit() and tile[1].isdigit():
                action = find_action(state, "play", card_id, int(tile[0]), int(tile[1]))

        if action is not None:
            return action
        print("That move isn't allowed.")


def show_hand(state):
    player = state.players[state.current_player]
    print(f"Player {state.current_player + 1}, mana {player.mana}")
    for number, card_id in enumerate(player.hand, start=1):
        card = state.cards[card_id]
        print(f"  {number}) {card.name}  cost {card.cost}  strength {card.strength}  move {card.movement}")


def is_card_number(text, player):
    return text.isdigit() and int(text) >= 1 and int(text) <= len(player.hand)


def find_action(state, kind, card_id=None, row=None, col=None):
    for action in legal_actions(state):
        if action.kind == kind and action.card_id == card_id and action.row == row and action.col == col:
            return action
    return None


def describe(state, action):
    if action.kind == "play":
        name = state.cards[action.card_id].name
        return f"plays {name} at ({action.row}, {action.col})"
    if action.kind == "cycle":
        name = state.cards[action.card_id].name
        return f"cycles {name}"
    return "ends turn"


if __name__ == "__main__":
    main()
