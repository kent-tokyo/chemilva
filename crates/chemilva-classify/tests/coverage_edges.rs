//! Limits and refusals of the mixture rules not covered by `classify.rs`.
use chemilva_classify::{
    Mixture, Outcome, Reason, Report, RuleBook, Verdict, classify, classify_json,
};
use serde_json::{Value, json};

fn comp(id: &str, conc: &str, classes: Value) -> Value {
    json!({"id": id, "concentration": {"min": conc, "max": conc}, "basis": "mass_percent",
           "classifications": classes})
}

fn mixture(state: Option<&str>, components: Vec<Value>) -> Mixture {
    let mut m = json!({"id": "m", "complete": false, "components": components});
    if let Some(state) = state {
        m["state"] = json!(state);
    }
    serde_json::from_value(m).unwrap()
}

fn outcome(report: &Report, endpoint: &str) -> Outcome {
    report
        .outcomes
        .iter()
        .find(|o| o.endpoint == endpoint)
        .unwrap_or_else(|| panic!("no outcome for {endpoint}"))
        .clone()
}

fn category(book: RuleBook, m: &Mixture, endpoint: &str) -> Option<String> {
    match outcome(&classify(m, book).unwrap(), endpoint).verdict {
        Verdict::Classified { category } => Some(category),
        _ => None,
    }
}

fn one(endpoint: &str, class: &str, conc: &str) -> Mixture {
    mixture(None, vec![comp("a", conc, json!({ endpoint: class }))])
}

#[test]
fn single_ingredient_limits_of_the_health_classes() {
    let clp = RuleBook::Clp;
    let cases = [
        ("germ_cell_mutagenicity", "1A", "0.1", Some("1A")),
        ("germ_cell_mutagenicity", "1B", "0.1", Some("1B")),
        ("germ_cell_mutagenicity", "2", "1", Some("2")),
        ("germ_cell_mutagenicity", "2", "0.9", None),
        ("carcinogenicity", "1A", "0.1", Some("1A")),
        ("carcinogenicity", "2", "1", Some("2")),
        ("reproductive_toxicity", "1B", "0.3", Some("1B")),
        ("reproductive_toxicity", "2", "3", Some("2")),
        ("reproductive_toxicity", "2", "2.9", None),
        ("stot_single", "1", "10", Some("1")),
        ("stot_single", "1", "1", Some("2")),
        ("stot_single", "2", "10", Some("2")),
        ("stot_repeated", "1", "10", Some("1")),
        ("stot_repeated", "2", "9", None),
        ("skin_sensitization", "1A", "0.1", Some("1A")),
        ("skin_sensitization", "1B", "1", Some("1B")),
        ("skin_sensitization", "1", "1", Some("1")),
        ("respiratory_sensitization", "1A", "0.1", Some("1A")),
    ];
    for (endpoint, class, conc, expected) in cases {
        let m = one(endpoint, &format!("Category {class}"), conc);
        assert_eq!(
            category(clp, &m, endpoint).as_deref(),
            expected,
            "{endpoint} {class} {conc}"
        );
    }
}

#[test]
fn respiratory_sensitisers_depend_on_the_physical_state() {
    let ep = "respiratory_sensitization";
    let of = |state, class: &str, conc: &str| {
        mixture(
            state,
            vec![comp("a", conc, json!({ ep: format!("Category {class}") }))],
        )
    };
    for class in ["1", "1B"] {
        let gas = of(Some("gas"), class, "0.2");
        let liquid = of(Some("solid_or_liquid"), class, "0.2");
        assert_eq!(category(RuleBook::Clp, &gas, ep).as_deref(), None);
        // Gas limit is 0.2 %, but mass percent cannot be used for a gas.
        assert_eq!(category(RuleBook::Clp, &liquid, ep), None);
        let unstated = classify(&of(None, class, "0.2"), RuleBook::Clp).unwrap();
        assert!(matches!(
            outcome(&unstated, ep).verdict,
            Verdict::Undetermined {
                reason: Reason::MissingInput,
                ..
            }
        ));
    }
}

#[test]
fn single_limit_classes_of_clp_only() {
    let cases = [
        ("ozone_layer", "Category 1", "0.1", Some("1")),
        ("lactation", "classified", "0.3", Some("classified")),
        ("endocrine_disruption_human", "Category 1", "0.1", Some("1")),
        ("endocrine_disruption_human", "Category 2", "1", Some("2")),
        (
            "endocrine_disruption_environment",
            "Category 2",
            "0.5",
            None,
        ),
        ("pbt", "classified", "0.1", Some("classified")),
        ("vpvm", "classified", "0.1", Some("classified")),
    ];
    for (endpoint, class, conc, expected) in cases {
        let m = one(endpoint, class, conc);
        let found = category(RuleBook::Clp, &m, endpoint);
        if expected.is_some() {
            assert_eq!(found.as_deref(), expected, "{endpoint} {class}");
        } else {
            assert_eq!(found, None, "{endpoint} {class}");
        }
    }
    let jis = classify(&one("ozone_layer", "Category 1", "1"), RuleBook::Jis).unwrap();
    assert!(jis.not_evaluated[0].contains("CLP-only"));
}

#[test]
fn aquatic_chronic_summation_reaches_every_category() {
    let ep = "aquatic_chronic";
    for (class, conc, expected) in [
        ("1", "25", "1"),
        ("2", "25", "2"),
        ("3", "25", "3"),
        ("4", "25", "4"),
    ] {
        let m = one(ep, &format!("Category {class}"), conc);
        assert_eq!(
            category(RuleBook::Clp, &m, ep).as_deref(),
            Some(expected),
            "{class}"
        );
    }
}

#[test]
fn aquatic_acute_summation_in_jis() {
    let ep = "aquatic_acute";
    for (class, conc, expected) in [("2", "25", "2"), ("3", "25", "3"), ("1", "25", "1")] {
        let m = one(ep, &format!("Category {class}"), conc);
        assert_eq!(
            category(RuleBook::Jis, &m, ep).as_deref(),
            Some(expected),
            "{class}"
        );
    }
}

fn ate(route: &str, value: f64) -> Mixture {
    let m = json!({"id": "m", "complete": true, "components": [{
        "id": "a", "concentration": {"min": "100", "max": "100"},
        "basis": "mass_percent", "ate": {route: value}}]});
    serde_json::from_value(m).unwrap()
}

#[test]
fn acute_toxicity_limits_of_every_route() {
    // Table 3.1.1 upper bounds: category 3 at the bound, 4 just above it.
    for (route, key, value) in [
        ("dermal", "acute_toxicity_dermal", 1000.0),
        ("gas", "acute_toxicity_inhalation_gas", 2500.0),
        ("vapour", "acute_toxicity_inhalation_vapour", 10.0),
        ("dust_mist", "acute_toxicity_inhalation_dust_mist", 1.0),
    ] {
        assert_eq!(
            category(RuleBook::Clp, &ate(route, value), key).as_deref(),
            Some("3"),
            "{route}"
        );
        assert_eq!(
            category(RuleBook::Clp, &ate(route, value * 1.01), key).as_deref(),
            Some("4"),
            "{route}"
        );
    }
}

#[test]
fn jis_category_five_is_converted_but_not_adopted() {
    let key = "acute_toxicity_oral";
    for class in ["Category 5", "区分に該当しない"] {
        let m = one(key, class, "100");
        assert_eq!(category(RuleBook::Jis, &m, key), None, "{class}");
    }
    let vapour = "acute_toxicity_inhalation_vapour";
    let gas = "acute_toxicity_inhalation_gas";
    let dust = "acute_toxicity_inhalation_dust_mist";
    let dermal = "acute_toxicity_dermal";
    for k in [vapour, gas, dust, dermal] {
        let m = one(k, "Category 5", "100");
        assert_eq!(category(RuleBook::Jis, &m, k), None, "{k}");
        assert!(
            !outcome(&classify(&m, RuleBook::Jis).unwrap(), k)
                .contributions
                .is_empty()
        );
    }
}

#[test]
fn a_skin_corrosive_without_subcategory_and_eye_damage() {
    let skin = "skin_corrosion_irritation";
    let eye = "serious_eye_damage_irritation";
    for (class, expected) in [
        ("Category 1B", "1B"),
        ("Category 1C", "1C"),
        ("Category 1", "1"),
    ] {
        let m = one(skin, class, "5");
        assert_eq!(category(RuleBook::Clp, &m, skin).as_deref(), Some(expected));
        // A skin corrosive counts for the eyes too.
        assert_eq!(category(RuleBook::Clp, &m, eye).as_deref(), Some("1"));
    }
    let m = one(eye, "Category 2", "10");
    assert_eq!(category(RuleBook::Clp, &m, eye).as_deref(), Some("2"));
}

#[test]
fn invalid_mixtures_are_errors() {
    let bad = |m: Value, text: &str| {
        let err = classify_json(&m.to_string(), RuleBook::Clp).unwrap_err();
        assert!(err.to_string().contains(text), "{err}");
    };
    let base = |components: Vec<Value>, complete: bool| json!({"id": "m", "complete": complete, "components": components});
    let a = comp("a", "60", json!({}));
    bad(base(vec![a.clone(), a.clone()], false), "duplicate");
    bad(
        base(vec![a.clone(), comp("b", "60", json!({}))], false),
        "more than 100",
    );
    bad(base(vec![a.clone()], true), "less than 100");
    let mut reversed = a.clone();
    reversed["concentration"] = json!({"min": "50", "max": "40"});
    bad(base(vec![reversed], false), "min exceeds max");
    let mut mole = a.clone();
    mole["basis"] = json!("mole_percent");
    bad(base(vec![mole], false), "mole percent");
    let mut negative = a.clone();
    negative["ate"] = json!({"oral": -1.0});
    bad(base(vec![negative], false), "ATE must be positive");
    let mut viscosity = base(vec![a], false);
    viscosity["kinematic_viscosity_40c"] = json!(-1.0);
    bad(viscosity, "viscosity");
    assert!(classify_json("{", RuleBook::Clp).is_err());
}

#[test]
fn mixed_bases_and_gas_mass_percent_are_undetermined() {
    let mut volume = comp("b", "10", json!({}));
    volume["basis"] = json!("volume_percent");
    let mixed = mixture(
        None,
        vec![
            comp("a", "10", json!({"carcinogenicity": "Category 1A"})),
            volume.clone(),
        ],
    );
    let report = classify(&mixed, RuleBook::Clp).unwrap();
    let o = outcome(&report, "carcinogenicity");
    assert!(matches!(
        o.verdict,
        Verdict::Undetermined {
            reason: Reason::UnsupportedInput,
            ..
        }
    ));
    assert!(o.contributions.is_empty());
    let no_state = mixture(None, vec![volume]);
    let report = classify(&no_state, RuleBook::Clp).unwrap();
    assert!(report.limitations.iter().any(|l| l.contains("gas mixture")));
}

#[test]
fn ingredients_outside_additivity_are_judged_on_their_own_sum() {
    let with = |endpoint: &str, class: &str, conc: &str| {
        let mut c = comp("a", conc, json!({ endpoint: class }));
        c["additivity_not_applicable"] = json!(true);
        mixture(None, vec![c])
    };
    let clp = RuleBook::Clp;
    let skin = "skin_corrosion_irritation";
    assert_eq!(
        category(clp, &with(skin, "区分1B", "2"), skin).as_deref(),
        Some("1")
    );
    assert_eq!(
        category(clp, &with(skin, "区分2", "5"), skin).as_deref(),
        Some("2")
    );
    let eye = "serious_eye_damage_irritation";
    assert_eq!(
        category(clp, &with(eye, "区分1", "2"), eye).as_deref(),
        Some("1")
    );
    assert_eq!(
        category(clp, &with(eye, "区分2A", "5"), eye).as_deref(),
        Some("2")
    );
}

#[test]
fn a_single_category_sensitiser_uses_the_one_percent_limit() {
    let clp = RuleBook::Clp;
    let key = "skin_sensitization";
    assert_eq!(
        category(clp, &one(key, "区分1", "1"), key).as_deref(),
        Some("1")
    );
    assert_eq!(category(clp, &one(key, "区分1", "0.5"), key), None);
}

#[test]
fn a_category_that_is_not_evaluated_is_not_guessed() {
    let report = classify(&one("carcinogenicity", "区分3", "50"), RuleBook::Clp).unwrap();
    let text = serde_json::to_string(&outcome(&report, "carcinogenicity")).unwrap();
    assert!(text.contains("category 3 is not evaluated"), "{text}");
    assert!(text.contains("undetermined"), "{text}");
}

#[test]
fn a_missing_m_factor_is_reported_where_it_could_change_the_category() {
    let m = mixture(
        None,
        vec![
            comp("a", "5", json!({"aquatic_acute": "区分1"})),
            comp("b", "95", json!({"aquatic_acute": "区分に該当しない"})),
        ],
    );
    let report = classify(&m, RuleBook::Jis).unwrap();
    let o = format!("{:?}", outcome(&report, "aquatic_acute"));
    assert!(
        o.contains("M-factor of an Acute 1 ingredient is not stated"),
        "{o}"
    );
}
