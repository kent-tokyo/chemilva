use chemilva_ghs::{LabelRequest, label, label_json};

fn request(json: &str) -> LabelRequest {
    serde_json::from_str(json).unwrap()
}

#[test]
fn flammable_and_irritating_in_three_languages() {
    let l = label(&request(
        r#"{"classifications":[
            {"endpoint":"引火性液体","category":"区分2"},
            {"endpoint":"serious_eye_damage_irritation","category":"2A"}],
          "precautionary_statements":["P210","P305 + P351 + P338"],
          "languages":["ja","de","ko"]}"#,
    ))
    .unwrap();
    assert_eq!(l.signal, Some("danger"));
    assert_eq!(l.pictograms, ["GHS02", "GHS07"]);
    assert_eq!(l.texts.len(), 3);
    assert_eq!(l.texts[0].signal_word, Some("危険"));
    let codes: Vec<_> = l.texts[1]
        .hazard_statements
        .iter()
        .map(|s| s.code.as_str())
        .collect();
    assert_eq!(codes, ["H225", "H319"]);
    assert!(l.unresolved.is_empty(), "{:?}", l.unresolved);
}

#[test]
fn precedence_of_pictograms() {
    let l = label(&request(
        r#"{"classifications":[
            {"endpoint":"acute_toxicity_oral","category":"3"},
            {"endpoint":"skin_sensitization","category":"1"},
            {"endpoint":"flammable_liquid","category":"1"},
            {"endpoint":"gas_under_pressure","category":"1"}],
          "hazard_statements":["H280"],"languages":["en"]}"#,
    ))
    .unwrap();
    assert_eq!(l.pictograms, ["GHS02", "GHS06"]);
    assert_eq!(l.omitted_pictograms[0].pictogram, "GHS07");
    assert_eq!(l.optional_pictograms[0].pictogram, "GHS04");
    // Irritation that is not covered keeps the exclamation mark.
    let l = label(&request(
        r#"{"classifications":[
            {"endpoint":"serious_eye_damage_irritation","category":"1"},
            {"endpoint":"skin_sensitization","category":"1"}],"languages":["en"]}"#,
    ))
    .unwrap();
    assert_eq!(l.pictograms, ["GHS05", "GHS07"]);
}

#[test]
fn what_cannot_be_decided_is_not_guessed() {
    let l = label(&request(
        r#"{"classifications":[
            {"endpoint":"stot_single","category":"3"},
            {"endpoint":"carcinogenicity","category":"9"}],"languages":["en"]}"#,
    ))
    .unwrap();
    assert_eq!(l.unresolved.len(), 2);
    assert!(l.requires_review);
    assert!(l.texts[0].hazard_statements.is_empty());
    // A stated refinement replaces the general code.
    let l = label(&request(
        r#"{"classifications":[{"endpoint":"reproductive_toxicity","category":"1B"}],
            "hazard_statements":["H360FD"],"languages":["en"]}"#,
    ))
    .unwrap();
    assert_eq!(l.texts[0].hazard_statements.len(), 1);
    assert_eq!(l.texts[0].hazard_statements[0].code, "H360FD");
}

#[test]
fn blanks_and_missing_languages_require_review() {
    let l = label(&request(
        r#"{"classifications":[{"endpoint":"carcinogenicity","category":"1A"}],
            "languages":["ja"]}"#,
    ))
    .unwrap();
    assert!(l.texts[0].hazard_statements[0].unfilled && l.requires_review);
    // Taiwan's annex has no P501 text.
    let l = label(&request(
        r#"{"precautionary_statements":["P501"],"languages":["zh-tw"]}"#,
    ))
    .unwrap();
    assert!(l.texts[0].precautionary_statements[0].text.is_none() && l.requires_review);
    assert!(label_json(r#"{"languages":["zh-cn"]}"#).is_err());
    assert!(label_json(r#"{"languages":[]}"#).is_err());
}

#[test]
fn every_language_names_its_source() {
    use chemilva_ghs::{
        STATEMENT_LANGUAGES, heading_source, statement_languages, statement_source,
    };
    for lang in STATEMENT_LANGUAGES {
        assert!(statement_source(lang).unwrap().url.starts_with("https://"));
        assert_eq!(heading_source(lang).unwrap().is_some(), lang != "ga");
    }
    assert!(statement_source("ja").unwrap().title.contains("Rev.7"));
    assert_eq!(statement_languages("H225").len(), 27);
    assert!(statement_languages("H999").is_empty());
}
