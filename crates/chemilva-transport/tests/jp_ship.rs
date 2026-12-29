use chemilva_transport::jp_ship::{answer_json, lookup, search, ship_table, ship_table_on};

#[test]
fn acetone_as_listed() {
    let rows = lookup("1090");
    assert_eq!(rows.len(), 1);
    let e = rows[0];
    assert_eq!(e.name_en, "ACETONE");
    assert_eq!((e.class.as_str(), e.packing_group.as_str()), ("3", "II"));
    assert_eq!(
        (e.limited_quantity.as_str(), e.excepted_quantity.as_str()),
        ("1L", "E2")
    );
    assert_eq!(e.packaging, ["P001"]);
    assert_eq!(e.stowage, ["E"]);
}

#[test]
fn names_search_in_both_languages() {
    assert!(search("アセトン").iter().any(|e| e.number == "UN1090"));
    assert!(search("acetone").iter().any(|e| e.number == "UN1090"));
    assert!(search("  ").is_empty());
    assert!(lookup("UN9999").is_empty());
}

#[test]
fn markers_are_taken_off_the_name() {
    let acrolein = lookup("UN1092")[0];
    assert_eq!(acrolein.markers, ["P"]);
    assert!(acrolein.name_ja.starts_with("アクロレイン（"));
    assert_eq!(acrolein.subsidiary, ["3"]);
}

#[test]
fn every_row_has_a_number_and_names() {
    let rows = &ship_table().entries;
    assert!(rows.len() > 2800);
    assert!(rows.iter().all(|e| e.number.len() == 6
        && e.number.starts_with("UN")
        && !e.name_ja.is_empty()
        && !e.name_en.is_empty()
        && !e.class.is_empty()));
}

#[test]
fn json_names_its_source_and_limits() {
    let out = answer_json(r#"{"op":"lookup","number":"UN1090"}"#).unwrap();
    assert!(out.contains("2027-01-01") && out.contains("別表第一"));
    assert!(answer_json(r#"{"op":"segregation"}"#).is_err());
}

fn rows(number: &str, as_of: &str) -> serde_json::Value {
    let out = answer_json(&format!(
        r#"{{"op":"lookup","number":"{number}","as_of":"{as_of}"}}"#
    ))
    .unwrap();
    serde_json::from_str(&out).unwrap()
}

#[test]
fn the_date_selects_the_edition() {
    // 2941 is deleted and 3561 added by the amendment of 2026-11-30.
    for (date, gone, new) in [("2026-12-31", 1, 0), ("2027-01-01", 0, 1)] {
        assert_eq!(rows("2941", date)["total"], gone, "{date}");
        assert_eq!(rows("3561", date)["total"], new, "{date}");
    }
    let before = rows("1727", "2026-12-31");
    let after = rows("1727", "2027-01-01");
    assert_eq!(before["entries"][0]["subsidiary"], serde_json::json!([]));
    assert_eq!(
        after["entries"][0]["subsidiary"],
        serde_json::json!(["6.1"])
    );
    assert_eq!(before["edition"]["effective_until"], "2026-12-31");
    assert_eq!(after["sources"][0]["amended_as_of"], "2027-01-01");
    let early = answer_json(r#"{"op":"lookup","number":"1090","as_of":"2024-12-31"}"#);
    assert!(early.unwrap_err().to_string().contains("2025-01-01"));
}

#[test]
fn amended_and_added_rows() {
    let acrylate = lookup("2348");
    assert_eq!(acrylate.len(), 2);
    assert_eq!(acrylate[0].packing_group, "II");
    assert_eq!(acrylate[0].stowage, ["C", "SW1", "SW2"]);
    assert_eq!(
        lookup("2029")[0].stowage,
        ["D", "SW1", "SW2", "SW11", "H2", "H3"]
    );
    assert_eq!(lookup("2862").len(), 2);
    assert_eq!(
        lookup("3536")[0].name_ja,
        "貨物輸送ユニットに設置されたリチウムイオン電池"
    );
    // 2348 II, 2862 II and 3561 to 3564 are added, 2941 is deleted.
    assert_eq!(
        ship_table().entries.len(),
        ship_table_on(Some(&"2026-12-31".parse().unwrap()))
            .unwrap()
            .0
            .entries
            .len()
            + 5
    );
}
