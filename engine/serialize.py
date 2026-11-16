from engine.rules import legal_actions
from engine.state import BASE_HEALTH, COLS, ROWS


def state_to_dict(state, viewer):
    """Viewer is the player index whose hand may be shown, or None for a spectator who sees both."""
    board = []
    for row in range(ROWS):
        line = []
        for col in range(COLS):
            unit = state.board.get(row, col)
            if unit is None:
                line.append(None)
            else:
                line.append({"owner": unit.owner, "card_id": unit.card_id, "strength": unit.strength})
        board.append(line)

    players = []
    for index in range(len(state.players)):
        player = state.players[index]
        info = {
            "base_health": player.base_health,
            "mana": player.mana,
            "max_mana": player.max_mana,
            "hand_size": len(player.hand),
        }
        if viewer is None or viewer == index:
            info["hand"] = list(player.hand)
        players.append(info)

    actions = []
    if viewer is not None and viewer == state.current_player:
        for action in legal_actions(state):
            actions.append(action_to_dict(action))

    cards = {}
    for card_id in state.cards:
        cards[card_id] = card_to_dict(state.cards[card_id])

    return {
        "board": board,
        "players": players,
        "cards": cards,
        "current_player": state.current_player,
        "turn": state.turn,
        "winner": state.winner,
        "max_base_health": BASE_HEALTH,
        "legal_actions": actions,
    }


def action_to_dict(action):
    return {"kind": action.kind, "card_id": action.card_id, "row": action.row, "col": action.col}


def card_to_dict(card):
    return {
        "card_id": card.card_id,
        "name": card.name,
        "card_type": card.card_type,
        "cost": card.cost,
        "strength": card.strength,
        "movement": card.movement,
        "unit_type": card.unit_type,
        "ability": card.ability,
    }
