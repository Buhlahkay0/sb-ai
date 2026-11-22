import json


class Card:
    def __init__(self, card_id, name, card_type, cost, strength, movement, unit_type=None, ability="", faction="Neutral",
                 ability_id=None, amount=None, target=None, spawn=None, token=False, target_max_strength=None):
        self.card_id = card_id
        self.name = name
        self.card_type = card_type
        self.cost = cost
        self.strength = strength
        self.movement = movement
        self.unit_type = unit_type
        self.ability = ability
        self.faction = faction

        # How the ability works (see engine/abilities.py)
        self.ability_id = ability_id
        self.amount = amount
        # What a spell can target, like "enemy" or "friendly_unit". None means no target.
        self.target = target
        # The strongest thing a spell can target, like 18 for Broken Truce. None means no limit.
        self.target_max_strength = target_max_strength
        # The card ID of the unit this card spawns, if any
        self.spawn = spawn
        # Tokens are only ever spawned, never played. The card that spawns one decides its strength.
        self.token = token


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
            info.get("cost"),
            info.get("strength"),
            info.get("movement"),
            info.get("unit_type"),
            info.get("ability", ""),
            info.get("faction", "Neutral"),
            info.get("ability_id"),
            info.get("amount"),
            info.get("target"),
            info.get("spawn"),
            info.get("token", False),
            info.get("target_max_strength"),
        )
    return cards
