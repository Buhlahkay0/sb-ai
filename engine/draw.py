HAND_SIZE = 4


class DeckCard:
    def __init__(self, card_id, weight):
        self.card_id = card_id
        self.weight = weight


def next_weight(weight):
    return weight * 1.6 + 100


def setup_deck(state, player_index, card_ids):
    order = list(card_ids)
    state.rng.shuffle(order)

    player = state.players[player_index]
    player.deck = []
    player.hand = []
    weight = 1
    for card_id in order:
        player.deck.append(DeckCard(card_id, weight))
        weight = next_weight(weight)

    fill_hand(state, player_index)


def fill_hand(state, player_index):
    player = state.players[player_index]
    while len(player.hand) < HAND_SIZE and len(player.deck) > 0:
        draw_card(state, player_index)


def draw_card(state, player_index):
    player = state.players[player_index]
    entry = pick_weighted(state.rng, player.deck)
    player.deck.remove(entry)
    player.hand.append(entry.card_id)
    return entry.card_id


def pick_weighted(rng, deck):
    total = 0
    for entry in deck:
        total += entry.weight

    pick = rng.random() * total
    running = 0
    for entry in deck:
        running += entry.weight
        if pick < running:
            return entry
    return deck[-1]


def return_to_deck(state, player_index, card_id):
    player = state.players[player_index]
    for entry in player.deck:
        entry.weight = next_weight(entry.weight)
    player.deck.append(DeckCard(card_id, 1))
