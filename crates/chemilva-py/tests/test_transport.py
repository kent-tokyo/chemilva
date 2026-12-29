import json
from pathlib import Path
import pytest
from chemilva import transport

ROOT = Path(__file__).resolve().parents[3] / "tests/chemilva"


def test_matches_the_shared_golden_result():
    load = json.loads((ROOT / "inputs/synthetic-transport.json").read_text(encoding="utf-8"))
    expected = json.loads((ROOT / "transport-expected.json").read_text(encoding="utf-8"))
    assert transport.check_jp_road(load) == expected


def test_errors_are_value_errors():
    with pytest.raises(ValueError):
        transport.check_jp_road({"id": "x", "items": []})


def test_us49_matches_the_shared_golden_result():
    request = json.loads((ROOT / "inputs/synthetic-us49.json").read_text(encoding="utf-8"))
    expected = json.loads((ROOT / "us49-expected.json").read_text(encoding="utf-8"))
    assert transport.us49(request) == expected
