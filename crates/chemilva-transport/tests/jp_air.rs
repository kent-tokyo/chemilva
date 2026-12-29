use chemilva_transport::jp_air::{air_table, answer_json, lookup, search};

#[test]
fn acetone_limits() {
    let e = lookup("1090")[0];
    assert_eq!((e.name_en.as_str(), e.class.as_str()), ("ACETONE", "3"));
    let o = &e.options[0];
    assert_eq!(o.packing_group, "II");
    let limit =
        |a: &chemilva_transport::jp_air::Allowance| format!("{} {}", a.instruction, a.quantity);
    assert_eq!(limit(&o.limited), "Y341 1ℓ");
    assert_eq!(limit(&o.passenger), "353 5ℓ");
    assert_eq!(limit(&o.cargo), "364 60ℓ");
}

#[test]
fn values_stay_with_their_packing_group() {
    let groups = |n: &str| {
        lookup(n)[0]
            .options
            .iter()
            .map(|o| {
                (
                    o.packing_group.clone(),
                    o.limited.instruction.clone(),
                    o.passenger.instruction.clone(),
                )
            })
            .collect::<Vec<_>>()
    };
    let row = |g: &str, l: &str, p: &str| (g.to_owned(), l.to_owned(), p.to_owned());
    // The PDF leaves the first limited quantity cell out.
    assert_eq!(
        groups("UN1308"),
        [
            row("I", "", "積載禁止"),
            row("II", "Y341", "353"),
            row("III", "Y344", "355")
        ]
    );
    assert_eq!(groups("UN2030")[2], row("III", "Y841", "852"));
    assert_eq!(groups("UN2546").len(), 3);
}

#[test]
fn search_and_forbidden() {
    assert!(search("アセトン").iter().any(|e| e.number == "UN1090"));
    let azide = search("Ammonium azide")[0];
    assert_eq!(azide.number, "");
    assert_eq!(azide.options[0].cargo.instruction, "積載禁止");
    assert!(air_table().entries.len() > 2600);
    assert!(lookup("").is_empty());
}

#[test]
fn json_says_which_version() {
    let out = answer_json(r#"{"op":"lookup","number":"UN1090"}"#).unwrap();
    assert!(out.contains("2027-01-01"));
}

#[test]
fn a_date_outside_the_edition_is_an_error() {
    let ask = |date: &str| {
        answer_json(&format!(
            r#"{{"op":"lookup","number":"1090","as_of":"{date}"}}"#
        ))
    };
    let inside: serde_json::Value = serde_json::from_str(&ask("2027-01-01").unwrap()).unwrap();
    assert_eq!(
        (&inside["as_of"], &inside["total"]),
        (&"2027-01-01".into(), &1.into())
    );
    let outside = ask("2026-12-31").unwrap_err().to_string();
    assert!(outside.contains("no bundled edition applies on 2026-12-31"));
    assert!(ask("2026-13-01").is_err() && ask("tomorrow").is_err());
}

#[test]
fn without_a_date_the_edition_is_stated() {
    let out = answer_json(r#"{"op":"lookup","number":"1090"}"#).unwrap();
    let out: serde_json::Value = serde_json::from_str(&out).unwrap();
    assert!(out["as_of"].is_null() && out["total"] == 1);
    assert_eq!(out["edition"]["effective_from"], "2027-01-01");
}
