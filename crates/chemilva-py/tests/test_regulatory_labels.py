from chemilva import ghs, regulatory


def test_labels_in_each_language():
    assert regulatory.label("needs_review", "ja") == "要確認"
    assert regulatory.label("jp_ishl_skin", "en").startswith("ISHL skin")
    assert regulatory.label("unknown_code", "en") is None
    assert ghs.endpoint_label("flammable_liquid", "ko") == "인화성 액체"
