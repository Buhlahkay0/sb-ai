import json
from pathlib import Path

import engine

ROOT = Path(__file__).resolve().parent.parent


def test_engine_imports():
    assert engine.__doc__


def test_card_library_is_valid_json():
    library = json.loads((ROOT / "data" / "cards.json").read_text())
    assert isinstance(library, dict)
