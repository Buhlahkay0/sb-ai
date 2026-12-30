from real_game.name_reader import NAMES, closest_card, simplify


def test_only_letters_and_digits_count():
    assert simplify("Project PH03-NIX") == "PROJECTPH03NIX"
    assert simplify("Hunter's Vengeance") == "HUNTERSVENGEANCE"


def test_every_name_is_different():
    assert len(set(NAMES.values())) == len(NAMES)
    for card, name in NAMES.items():
        assert closest_card(name) == (card, 1)


def test_a_few_wrong_letters_are_fine():
    assert closest_card("DOPPELROCKS")[0] == "doppelbocks"
    assert closest_card("TOKENSA?RS")[0] == "token_satyrs"


def test_something_that_is_not_a_name_is_none():
    assert closest_card("I?I??Q") == (None, 0)
    assert closest_card("") == (None, 0)
