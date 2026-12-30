import pytest

from chemilva import ghs


def test_published_wording():
    assert ghs.statement("H225", "de") == "Flüssigkeit und Dampf leicht entzündbar."
    assert ghs.statement("P305 + P351 + P338") == ghs.statement("P305+P351+P338", "ja")
    assert ghs.statement("H999", "en") is None
    assert ghs.signal_word("danger", "fr") == "Danger"
    assert ghs.sds_heading("2", "en") == "Hazards identification"
    with pytest.raises(ValueError):
        ghs.statement("H225", "zh-cn")


def test_statement_texts_of_mhlw_json():
    from chemilva import sds

    document = {"HazardStatement": [{"HazardStatementCode": "H225", "FullText": "old"}]}
    assert sds.check_statements(document, "en")[0]["status"] == "differs"
    assert "Highly flammable" in sds.with_published_statements(document, "en")
    assert ghs.detect_sds_language("nothing here") is None


def test_label_and_sources():
    label = ghs.label({"classifications": [{"endpoint": "flammable_liquid", "category": "2"}],
                       "languages": ["ja", "de"]})
    assert label["pictograms"] == ["GHS02"]
    assert label["texts"][1]["hazard_statements"][0]["code"] == "H225"
    assert "Rev.7" in ghs.statement_source("ja")["title"]
    assert "de" in ghs.statement_languages("H225")
    assert ghs.check_sds_headings("危険有害性の要約", "ja")["found"] == [2]
    assert ghs.detect_language("Sicherheitsdatenblatt") is None


def test_check_label():
    elements = {"classifications": [{"endpoint": "flammable_liquid", "category": "2"}],
                "languages": ["en"]}
    result = ghs.check_label({"elements": elements, "printed": {}})
    assert result["status"] == "incomplete"
    assert "pictogram_missing" in {i["code"] for i in result["issues"]}
    assert result["label"]["status"] == "complete"
