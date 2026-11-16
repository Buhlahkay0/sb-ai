def describe(state, action):
    if action.kind == "play":
        name = state.cards[action.card_id].name
        return f"plays {name} at ({action.row}, {action.col})"
    if action.kind == "cycle":
        name = state.cards[action.card_id].name
        return f"cycles {name}"
    return "ends turn"
