//! Label elements and printed-label findings not covered elsewhere.
use chemilva_ghs::{
    Label, LabelCheck, LabelRequest, LabelStatus, STATEMENT_LANGUAGES, check_label,
    check_label_json, label, statement_languages,
};
use serde_json::{Value, json};

fn labelled(request: Value) -> Label {
    label(&serde_json::from_value::<LabelRequest>(request).unwrap()).unwrap()
}

fn codes(l: &Label) -> Vec<&str> {
    l.issues.iter().map(|i| i.code).collect()
}

fn declared(list: &[(&str, &str)]) -> Value {
    let c: Vec<_> = list
        .iter()
        .map(|(e, c)| json!({"endpoint": e, "category": c}))
        .collect();
    json!({"classifications": c, "languages": ["en"]})
}

fn omitted(l: &Label) -> Vec<&str> {
    l.omitted_pictograms.iter().map(|p| p.pictogram).collect()
}

#[test]
fn the_exclamation_mark_gives_way_to_stronger_pictograms() {
    let skin = ("skin_corrosion_irritation", "2");
    let l = labelled(declared(&[skin, ("acute_toxicity_oral", "2")]));
    assert!(omitted(&l).contains(&"GHS07"));
    let l = labelled(declared(&[skin, ("serious_eye_damage_irritation", "1")]));
    assert!(omitted(&l).contains(&"GHS07"));
    let l = labelled(declared(&[
        ("skin_sensitization", "1"),
        ("respiratory_sensitization", "1"),
    ]));
    assert!(omitted(&l).contains(&"GHS07"));
}

#[test]
fn optional_pictograms_beside_explosives_and_gas() {
    let l = labelled(declared(&[
        ("self_reactive", "type B"),
        ("oxidizing_liquid", "1"),
    ]));
    assert!(l.pictograms.contains(&"GHS02"), "{:?}", l.pictograms);
    let l = labelled(declared(&[
        ("gas_under_pressure", "compressed_gas"),
        ("flammable_gas", "1"),
    ]));
    assert!(
        l.optional_pictograms.iter().any(|p| p.pictogram == "GHS04"),
        "{:?}",
        l.pictograms
    );
}

#[test]
fn many_statements_and_omissible_ones_are_noted() {
    let mut r = declared(&[("flammable_liquid", "2")]);
    r["precautionary_statements"] = json!(["P210", "P233", "P240", "P241", "P242", "P243", "P280"]);
    assert!(codes(&labelled(r)).contains(&"many_precautionary_statements"));
    let r = declared(&[
        ("skin_corrosion_irritation", "1"),
        ("serious_eye_damage_irritation", "1"),
    ]);
    assert!(codes(&labelled(r)).contains(&"may_omit"));
}

#[test]
fn flammable_gas_takes_its_extra_statements() {
    for code in ["H231", "H232"] {
        let mut r = declared(&[("flammable_gas", "1A")]);
        r["hazard_statements"] = json!([code]);
        let l = labelled(r);
        assert!(!codes(&l).contains(&"statement_conflict"), "{:?}", l.issues);
        assert!(l.texts[0].hazard_statements.iter().any(|s| s.code == code));
    }
}

#[test]
fn different_acute_inhalation_categories_only_warn() {
    let l = labelled(declared(&[
        ("acute_toxicity_inhalation", "2"),
        ("acute_toxicity_inhalation", "3"),
    ]));
    assert!(codes(&l).contains(&"conflicting_categories"));
}

fn check(elements: &Value, printed: &Value) -> LabelCheck {
    let request =
        serde_json::from_value(json!({"elements": elements, "printed": printed})).unwrap();
    check_label(&request).unwrap()
}

fn found(c: &LabelCheck) -> Vec<&str> {
    c.issues.iter().map(|i| i.code).collect()
}

fn supplier() -> Value {
    json!({"name": "Example", "address": "1 Street", "telephone": "+81-3-0000-0000"})
}

fn printed(l: &Label, texts: Value) -> Value {
    json!({"pictograms": l.pictograms, "product_identifier": "A", "supplier": supplier(),
           "texts": texts})
}

fn text(language: &str, signal: Option<&str>, hazards: Value) -> Value {
    json!({"language": language, "signal_word": signal, "hazard_statements": hazards,
           "precautionary_statements": []})
}

#[test]
fn printed_findings_for_omitted_and_unwanted_elements() {
    let elements = declared(&[
        ("skin_corrosion_irritation", "1"),
        ("serious_eye_damage_irritation", "1"),
    ]);
    let l = labelled(elements.clone());
    let h314 = l.texts[0]
        .hazard_statements
        .iter()
        .find(|s| s.code == "H314")
        .unwrap();
    let mut p = printed(
        &l,
        json!([
            text(
                "en",
                Some("Danger"),
                json!([{"code": "H314", "text": h314.text.unwrap()},
                       {"code": "H314", "text": " "}])
            ),
            text("de", None, json!([])),
            text("en", Some("Danger"), json!([])),
        ]),
    );
    p["pictograms"] = json!(["GHS05", "GHS07"]);
    let c = check(&elements, &p);
    for code in [
        "omitted",
        "language_unexpected",
        "language_repeated",
        "no_precautionary_statements",
    ] {
        assert!(found(&c).contains(&code), "{code}: {:?}", c.issues);
    }
    assert!(
        found(&c)
            .iter()
            .any(|f| *f == "pictogram_not_allowed" || *f == "pictogram_unexpected")
    );
}

#[test]
fn signal_word_findings() {
    let none = declared(&[("flammable_liquid", "4")]);
    let l = labelled(none.clone());
    let p = printed(&l, json!([text("en", Some("Danger"), json!([]))]));
    if l.signal.is_none() {
        assert!(found(&check(&none, &p)).contains(&"signal_word_unexpected"));
    }
    let some = declared(&[("flammable_liquid", "2")]);
    let l = labelled(some.clone());
    let p = printed(&l, json!([text("en", None, json!([]))]));
    assert!(found(&check(&some, &p)).contains(&"signal_word_missing"));
}

#[test]
fn a_language_without_a_published_text_cannot_be_compared() {
    let missing = STATEMENT_LANGUAGES
        .iter()
        .flat_map(|lang| ["H230", "H231", "H232", "H206", "H207", "H208"].map(|c| (*lang, c)))
        .find(|(lang, code)| !statement_languages(code).contains(lang));
    let Some((lang, code)) = missing else {
        return;
    };
    let mut elements = declared(&[("flammable_gas", "1A")]);
    elements["hazard_statements"] = json!([code]);
    elements["languages"] = json!([lang]);
    let l = labelled(elements.clone());
    let p = printed(
        &l,
        json!([text(
            lang,
            Some("x"),
            json!([{"code": code, "text": "text"}])
        )]),
    );
    let c = check(&elements, &p);
    assert!(
        found(&c).contains(&"text_unverified"),
        "{lang} {code}: {:?}",
        c.issues
    );
}

#[test]
fn json_check_reports_bad_input() {
    assert!(check_label_json("{").is_err());
    let request = json!({"elements": declared(&[("flammable_liquid", "2")]), "printed": {}});
    let out = check_label_json(&request.to_string()).unwrap();
    assert!(out.contains("language_missing"));
    assert_ne!(
        check(&request["elements"], &request["printed"]).status,
        LabelStatus::Complete
    );
}
