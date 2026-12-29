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


def test_jp_ship_matches_the_shared_golden_result():
    request = json.loads((ROOT / "inputs/synthetic-jp-ship.json").read_text(encoding="utf-8"))
    expected = json.loads((ROOT / "jp-ship-expected.json").read_text(encoding="utf-8"))
    assert transport.jp_ship(request) == expected


def test_jp_air_matches_the_shared_golden_result():
    request = json.loads((ROOT / "inputs/synthetic-jp-air.json").read_text(encoding="utf-8"))
    expected = json.loads((ROOT / "jp-air-expected.json").read_text(encoding="utf-8"))
    assert transport.jp_air(request) == expected


def test_sds_section_14_is_compared_with_the_us_table():
    from chemilva import sds

    document = json.loads((ROOT / "inputs/synthetic-sds.json").read_text(encoding="utf-8"))
    document["schema_version"] = 2
    document["details"] = {"transport": {"un_number": "1090", "hazard_class": "8", "packing_group": "II"}}
    check = sds.check_us49(json.dumps(document))
    assert check["status"] == "needs_review"
    assert "hazard_class_differs" in [f["code"] for f in check["findings"]]
