use chemilva_transport::jp_ship::{answer_json, lookup, search, ship_table};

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
