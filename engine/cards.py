import json


class Card:
    def __init__(self, card_id, name, card_type, cost, strength, movement, unit_type=None, ability="", faction="Neutral"):
        self.card_id = card_id
        self.name = name
        self.card_type = card_type
        self.cost = cost
        self.strength = strength
        self.movement = movement
        self.unit_type = unit_type
        self.ability = ability
        self.faction = faction


def load_cards(path):
    with open(path) as file:
        data = json.load(file)

    cards = {}
    for card_id in data:
        info = data[card_id]
        cards[card_id] = Card(
            card_id,
            info["name"],
            info["type"],
            info["cost"],
            info.get("strength", 0),
            info.get("movement", 0),
            info.get("unit_type"),
            info.get("ability", ""),
            info.get("faction", "Neutral"),
        )
    return cards
