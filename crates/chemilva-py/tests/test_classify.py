import json
from pathlib import Path
import pytest
from chemilva import classify

ROOT = Path(__file__).resolve().parents[3] / "tests/chemilva"


def test_matches_the_shared_golden_result():
    mixture = json.loads((ROOT / "inputs/synthetic-classify.json").read_text(encoding="utf-8"))
    expected = json.loads((ROOT / "classify-expected.json").read_text(encoding="utf-8"))
    assert classify.classify(mixture) == expected


def test_missing_data_is_undetermined_and_physical_hazards_are_listed():
    report = classify.classify(json.loads((ROOT / "inputs/synthetic-classify.json").read_text(encoding="utf-8")))
    by_endpoint = {o["endpoint"]: o["verdict"] for o in report["outcomes"]}
    assert by_endpoint["carcinogenicity"] == {"state": "classified", "category": "2"}
    assert by_endpoint["skin_corrosion_irritation"]["reason"] == "straddles"
    assert by_endpoint["stot_single"]["reason"] == "unknown_components"
    assert "flammable_liquid" in report["requires_testing"]


def test_errors_are_value_errors():
    with pytest.raises(ValueError):
        classify.classify({"id": "m", "complete": True, "components": []}, rule_book="nope")
    bad = {"id": "m", "complete": True, "components": [
        {"id": "a", "basis": "mole_percent", "concentration": {"min": "1", "max": "1"}}]}
    with pytest.raises(ValueError, match="mole percent"):
        classify.classify(bad)
