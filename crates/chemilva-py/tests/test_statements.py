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
