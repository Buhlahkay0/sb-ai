class Action:
    def __init__(self, kind, card_id=None, row=None, col=None):
        self.kind = kind
        self.card_id = card_id
        self.row = row
        self.col = col
