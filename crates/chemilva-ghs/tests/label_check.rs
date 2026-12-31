use chemilva_ghs::{
    Label, LabelCheck, LabelRequest, LabelStatus, STATEMENT_LANGUAGES, check_label,
    check_label_json, label, label_elements, label_json,
};
use serde_json::{Value, json};

fn labelled(request: Value) -> Label {
    label(&serde_json::from_value::<LabelRequest>(request).unwrap()).unwrap()
}

fn codes(l: &Label) -> Vec<&str> {
    l.issues.iter().map(|i| i.code).collect()
}

fn flammable(extra: Value) -> Value {
    let mut r = json!({"classifications":[{"endpoint":"flammable_liquid","category":"2"}],
                       "languages":["en"]});
    r.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    r
}

#[test]
fn contradictions_and_gaps_are_errors() {
    for (request, code) in [
        (
            flammable(json!({"hazard_statements":["H226"]})),
            "statement_conflict",
        ),
        (json!({"languages":["ja"]}), "nothing_declared"),
        (
            json!({"hazard_statements":["H225"],"languages":["en"]}),
            "classification_missing",
        ),
        (
            json!({"classifications":[{"endpoint":"flammable_liquid","category":"2"},
                {"endpoint":"flammable_liquid","category":"3"}],"languages":["en"]}),
            "conflicting_categories",
        ),
        (
            flammable(json!({"hazard_statements":["P210"]})),
            "wrong_list",
        ),
        (
            flammable(json!({"precautionary_statements":["H225"]})),
            "wrong_list",
        ),
        (
            flammable(json!({"no_hazards_confirmed":true})),
            "no_hazards_contradicted",
        ),
    ] {
        let l = labelled(request.clone());
        assert!(codes(&l).contains(&code), "{request}: {:?}", codes(&l));
        assert_eq!(l.status, LabelStatus::Incomplete, "{request}");
        assert!(l.requires_review, "{request}");
    }
}

#[test]
fn what_is_compatible_is_not_a_conflict() {
    for categories in [
        [
            ("reproductive_toxicity", "1B"),
            ("reproductive_toxicity", "lactation"),
        ],
        [("stot_single", "1"), ("stot_single", "2")],
        [
            ("skin_corrosion_irritation", "1"),
            ("skin_corrosion_irritation", "1B"),
        ],
    ] {
        let l = labelled(json!({"classifications": categories.map(|(e, c)|
            json!({"endpoint":e,"category":c})), "languages":["en"]}));
        assert!(
            !codes(&l).contains(&"conflicting_categories"),
            "{categories:?}"
        );
    }
}

#[test]
fn empty_labels_need_a_confirmation() {
    let l = labelled(json!({"no_hazards_confirmed":true,"languages":["en"]}));
    assert_eq!(
        (l.status, l.requires_review),
        (LabelStatus::Complete, false)
    );
    let l = labelled(json!({"hazard_statements":["EUH066"],"languages":["en"]}));
    assert_eq!(l.status, LabelStatus::NeedsReview);
}

#[test]
fn codes_and_languages_are_normalised() {
    let l = labelled(flammable(json!({"hazard_statements":["h225"],
        "precautionary_statements":["", "p210"],"languages":["en","EN"]})));
    assert_eq!(l.status, LabelStatus::Complete, "{:?}", l.issues);
    assert_eq!(l.texts.len(), 1);
    assert_eq!(l.texts[0].hazard_statements.len(), 1);
    assert_eq!(l.texts[0].precautionary_statements[0].code, "P210");
}

#[test]
fn categories_outside_clp_warn_and_gas_1a_takes_h230() {
    let request = json!({"classifications":[{"endpoint":"flammable_liquid","category":"4"}],
        "languages":["ja"]});
    assert_eq!(labelled(request.clone()).status, LabelStatus::NeedsReview);
    let mut un = request;
    un["rules"] = "un".into();
    assert_eq!(labelled(un).status, LabelStatus::Complete);
    let l = labelled(
        json!({"classifications":[{"endpoint":"flammable_gas","category":"1A"}],
        "hazard_statements":["H230"],"languages":["en"]}),
    );
    assert!(!codes(&l).contains(&"statement_conflict"), "{:?}", l.issues);
}

/// A printed label that carries exactly what the declarations call for.
fn printed(l: &Label) -> Value {
    let lines = |s: &[chemilva_ghs::LabelStatement]| {
        s.iter()
            .map(|s| json!({"code":s.code,"text":s.text.unwrap()}))
            .collect::<Vec<_>>()
    };
    json!({
        "pictograms": l.pictograms,
        "product_identifier": "Solvent A",
        "supplier": {"name":"Example","address":"1 Street","telephone":"+81-3-0000-0000"},
        "texts": l.texts.iter().map(|t| json!({
            "language": t.language, "signal_word": t.signal_word,
            "hazard_statements": lines(&t.hazard_statements),
            "precautionary_statements": lines(&t.precautionary_statements),
        })).collect::<Vec<_>>(),
    })
}

fn check(elements: &Value, printed: &Value) -> LabelCheck {
    let request = serde_json::from_value(json!({"elements":elements,"printed":printed})).unwrap();
    check_label(&request).unwrap()
}

fn found(c: &LabelCheck) -> Vec<&str> {
    c.issues.iter().map(|i| i.code).collect()
}

#[test]
fn printed_label_is_compared_with_the_declarations() {
    let elements = flammable(json!({"precautionary_statements":["P210"],"languages":["en","de"]}));
    let good = printed(&labelled(elements.clone()));
    let c = check(&elements, &good);
    assert_eq!(c.status, LabelStatus::Complete, "{:?}", c.issues);

    let mut bad = good.clone();
    bad["pictograms"] = json!(["GHS06"]);
    bad["supplier"]["telephone"] = "".into();
    bad["product_identifier"] = " ".into();
    bad["texts"][0]["signal_word"] = "Warning".into();
    bad["texts"][0]["hazard_statements"] = json!([{"code":"H226","text":"x"}]);
    bad["texts"].as_array_mut().unwrap().pop();
    let c = check(&elements, &bad);
    assert_eq!(c.status, LabelStatus::Incomplete);
    for code in [
        "pictogram_missing",
        "pictogram_unexpected",
        "supplier_missing",
        "product_identifier_missing",
        "signal_word_differs",
        "statement_missing",
        "statement_unexpected",
        "language_missing",
    ] {
        assert!(found(&c).contains(&code), "{code}: {:?}", c.issues);
    }

    let mut edited = good;
    edited["texts"][0]["hazard_statements"][0]["text"] = "Quite flammable.".into();
    let c = check(&elements, &edited);
    assert_eq!(c.status, LabelStatus::NeedsReview);
    assert_eq!(found(&c), ["text_differs"]);
}

#[test]
fn blanks_are_judged_on_the_printed_wording() {
    let elements = json!({"classifications":[{"endpoint":"carcinogenicity","category":"1A"}],
        "precautionary_statements":["P201"],"languages":["ja"]});
    let l = labelled(elements.clone());
    let template = l.texts[0].hazard_statements[0].text.unwrap().to_owned();
    let mut p = printed(&l);
    assert!(found(&check(&elements, &p)).contains(&"text_unfilled"));
    let cut = template.split('（').next().unwrap();
    p["texts"][0]["hazard_statements"][0]["text"] = format!("{cut}（吸入）").into();
    let c = check(&elements, &p);
    assert!(
        found(&c).contains(&"filled_by_author"),
        "{template}: {:?}",
        c.issues
    );
    assert!(!found(&c).contains(&"text_unfilled"));
    p["texts"][0]["hazard_statements"][0]["text"] = "別の文（吸入）".into();
    assert!(found(&check(&elements, &p)).contains(&"text_differs"));
}

#[test]
fn check_label_json_rejects_unknown_fields() {
    assert!(check_label_json(r#"{"elements":{"languages":["en"]},"printed":{"logo":1}}"#).is_err());
    assert!(label_json(r#"{"languages":["en"],"extra":1}"#).is_err());
}

/// Every category with label elements, in every language: issues and texts
/// agree one to one.
#[test]
fn every_category_in_every_language() {
    let endpoints = [
        "explosives",
        "desensitized_explosive",
        "flammable_gas",
        "aerosol",
        "oxidizing_gas",
        "flammable_liquid",
        "flammable_solid",
        "self_reactive",
        "organic_peroxide",
        "pyrophoric_liquid",
        "pyrophoric_solid",
        "self_heating",
        "water_reactive",
        "oxidizing_liquid",
        "oxidizing_solid",
        "gas_under_pressure",
        "metal_corrosive",
        "acute_toxicity_oral",
        "acute_toxicity_dermal",
        "acute_toxicity_inhalation_gas",
        "acute_toxicity_inhalation_vapour",
        "acute_toxicity_inhalation_dust_mist",
        "skin_corrosion_irritation",
        "serious_eye_damage_irritation",
        "respiratory_sensitization",
        "skin_sensitization",
        "germ_cell_mutagenicity",
        "carcinogenicity",
        "reproductive_toxicity",
        "stot_single",
        "stot_repeated",
        "aspiration_hazard",
        "aquatic_acute",
        "aquatic_chronic",
        "ozone_layer",
    ];
    let categories = [
        "1",
        "1A",
        "1B",
        "1C",
        "2",
        "2A",
        "2B",
        "3",
        "4",
        "5",
        "unstable",
        "1.1",
        "1.2",
        "1.3",
        "1.4",
        "1.5",
        "type A",
        "type B",
        "type C",
        "type D",
        "type E",
        "type F",
        "lactation",
    ];
    let mut checked = 0;
    let mut no_word = std::collections::BTreeSet::<String>::new();
    for endpoint in endpoints {
        for category in categories {
            let Some(elements) = label_elements(endpoint, category) else {
                continue;
            };
            checked += 1;
            let l = labelled(json!({
                "classifications":[{"endpoint":endpoint,"category":category}],
                "hazard_statements": if elements.choose { &elements.codes[..1] } else { &[] },
                "languages": STATEMENT_LANGUAGES, "rules":"un"}));
            assert_eq!(l.texts.len(), STATEMENT_LANGUAGES.len());
            for t in &l.texts {
                let missing = l.signal.is_some() && t.signal_word.is_none();
                let reported = l.issues.iter().any(|i| {
                    i.subject.as_deref() == Some("signal_word")
                        && i.language.as_deref() == Some(t.language.as_str())
                });
                assert_eq!(reported, missing, "{endpoint} {category} {}", t.language);
                if missing {
                    no_word.insert(t.language.clone());
                }
                for s in &t.hazard_statements {
                    let code = match s.text {
                        None => Some("text_missing"),
                        Some(_) if s.unfilled => Some("text_unfilled"),
                        Some(_) => None,
                    };
                    let reported = l.issues.iter().find(|i| {
                        i.subject.as_deref() == Some(s.code.as_str())
                            && i.language.as_deref() == Some(t.language.as_str())
                    });
                    assert_eq!(
                        reported.map(|i| i.code),
                        code,
                        "{endpoint} {category} {}",
                        s.code
                    );
                }
            }
            assert_eq!(l.requires_review, l.status != LabelStatus::Complete);
        }
    }
    assert!(checked > 80, "{checked}");
    // No bundled source gives Irish signal words; each case is reported above.
    assert_eq!(no_word.iter().collect::<Vec<_>>(), ["ga"]);
}

#[test]
fn published_wording_of_five_languages() {
    let l = labelled(flammable(
        json!({"languages":["ja","de","fr","ko","zh-tw"]}),
    ));
    let got: Vec<_> = l
        .texts
        .iter()
        .map(|t| (t.signal_word.unwrap(), t.hazard_statements[0].text.unwrap()))
        .collect();
    assert_eq!(
        got,
        [
            ("危険", "引火性の高い液体および蒸気"),
            ("Gefahr", "Flüssigkeit und Dampf leicht entzündbar."),
            ("Danger", "Liquide et vapeurs très inflammables."),
            ("위험", "고인화성 액체 및 증기"),
            ("危險", "高度易燃液體和蒸氣"),
        ]
    );
}

#[test]
fn signal_word_and_pictogram_faults() {
    // A statement in a language with no published wording cannot be compared.
    let elements = flammable(json!({"languages":["en"]}));
    let good = printed(&labelled(elements.clone()));
    let mut blank = good.clone();
    blank["texts"][0]["signal_word"] = Value::Null;
    assert!(found(&check(&elements, &blank)).contains(&"signal_word_missing"));

    // Nothing hazardous means no signal word.
    let none = json!({"classifications":[],"hazard_statements":["H303"],"languages":["en"]});
    let l = labelled(none.clone());
    if l.signal.is_none() {
        let p = json!({"texts":[{"language":"en","signal_word":"Danger"}],
            "product_identifier":"x","supplier":{"name":"a","address":"b","telephone":"c"}});
        assert!(found(&check(&none, &p)).contains(&"signal_word_unexpected"));
    }

    assert_eq!(
        "DANGER".parse::<chemilva_ghs::Signal>().unwrap(),
        chemilva_ghs::Signal::Danger
    );
    assert_eq!(
        "warning".parse::<chemilva_ghs::Signal>().unwrap(),
        chemilva_ghs::Signal::Warning
    );
    assert!("caution".parse::<chemilva_ghs::Signal>().is_err());
}
