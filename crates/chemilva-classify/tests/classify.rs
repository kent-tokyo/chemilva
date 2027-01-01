use chemilva_classify::{
    Mixture, Outcome, Reason, Report, RuleBook, Verdict, classify, classify_json,
};
use serde_json::{Value, json};

fn comp(id: &str, min: &str, max: &str, classes: Value) -> Value {
    json!({"id": id, "concentration": {"min": min, "max": max}, "basis": "mass_percent",
           "classifications": classes})
}

fn mixture(complete: bool, components: Vec<Value>) -> Mixture {
    serde_json::from_value(json!({"id": "m", "complete": complete, "components": components}))
        .unwrap()
}

fn water(conc: &str) -> Value {
    // Published as not classified for every endpoint used below.
    let clear = "区分に該当しない";
    comp(
        "water",
        conc,
        conc,
        json!({"skin_corrosion_irritation": clear, "serious_eye_damage_irritation": clear,
               "carcinogenicity": clear, "reproductive_toxicity": clear,
               "acute_toxicity_oral": clear, "aquatic_chronic": clear, "aspiration_hazard": clear}),
    )
}

fn run(m: &Mixture, endpoint: &str) -> Outcome {
    let report: Report = classify(m, RuleBook::Clp).unwrap();
    report
        .outcomes
        .into_iter()
        .find(|o| o.endpoint == endpoint)
        .unwrap_or_else(|| panic!("no outcome for {endpoint}"))
}

fn category(o: &Outcome) -> Option<&str> {
    match &o.verdict {
        Verdict::Classified { category } => Some(category),
        _ => None,
    }
}

#[test]
fn skin_corrosive_limits_are_exact() {
    let ep = "skin_corrosion_irritation";
    let corrosive = |c: &str| comp("a", c, c, json!({ ep: "Category 1A" }));
    let o = run(&mixture(true, vec![corrosive("5"), water("95")]), ep);
    assert_eq!(category(&o), Some("1A"));
    // 4.999999999 % is below 5 % but reaches 1 %: category 2.
    let o = run(
        &mixture(true, vec![corrosive("4.999999999"), water("95.000000001")]),
        ep,
    );
    assert_eq!(category(&o), Some("2"));
    let o = run(&mixture(true, vec![corrosive("0.9"), water("99.1")]), ep);
    assert_eq!(o.verdict, Verdict::NotClassified);
}

#[test]
fn irritant_summation_with_weighting_factor_ten() {
    let ep = "skin_corrosion_irritation";
    let a = comp("corrosive", "0.5", "0.5", json!({ ep: "区分1" }));
    let b = comp("irritant", "5", "5", json!({ ep: "区分2" }));
    // 10 × 0.5 + 5 = 10 reaches the limit for category 2.
    let o = run(&mixture(true, vec![a, b, water("94.5")]), ep);
    assert_eq!(category(&o), Some("2"));
    let irritant = |c: &str| comp("i", c, c, json!({ ep: "Category 2" }));
    let o = run(
        &mixture(true, vec![irritant("9.999999999"), water("90.000000001")]),
        ep,
    );
    assert_eq!(o.verdict, Verdict::NotClassified);
    let o = run(&mixture(true, vec![irritant("10"), water("90")]), ep);
    assert_eq!(category(&o), Some("2"));
}

#[test]
fn an_irritant_below_one_percent_is_not_added_to_the_weighted_sum() {
    // Annex I 3.2.3.3.1 and 3.3.3.3.1, JIS Z 7252 tables 9 and 11: only an
    // ingredient of 1 % or more is considered; a corrosive is the exception.
    // 10 x 0.99 + 0.5 = 10.4 would reach the limit if the 0.5 % counted.
    for (ep, corrosive) in [
        ("skin_corrosion_irritation", "Category 1"),
        ("serious_eye_damage_irritation", "Category 1"),
    ] {
        let parts = |irritant: &str| {
            vec![
                comp("c", "0.99", "0.99", json!({ ep: corrosive })),
                comp("i", irritant, irritant, json!({ ep: "Category 2" })),
                water("0.01"),
                comp("filler", "98.5", "98.5", json!({ ep: "not classified" })),
            ]
        };
        let below = run(&mixture(true, parts("0.5")), ep);
        assert_eq!(
            category(&below),
            None,
            "{ep}: 0.5 % irritant must not count"
        );
        // The same arithmetic with 1 % irritant: 9.9 + 1 = 10.9 >= 10.
        let mut at = parts("1");
        at[3] = comp("filler", "98", "98", json!({ ep: "not classified" }));
        assert_eq!(category(&run(&mixture(true, at), ep)), Some("2"), "{ep}");
    }
}

#[test]
fn a_skin_irritant_says_nothing_about_the_eye() {
    // Only a skin corrosive is known to damage the eye. An ingredient that states
    // skin category 2 and no eye class leaves the eye class unknown, so a large
    // share of it must hold the result, not give "not classified".
    let eye = "serious_eye_damage_irritation";
    let skin = "skin_corrosion_irritation";
    let solvent = |skin_class: &str| {
        mixture(
            true,
            vec![
                comp("solvent", "99", "99", json!({ skin: skin_class })),
                comp("water", "1", "1", json!({ eye: "not classified" })),
            ],
        )
    };
    for skin_class in ["Category 2", "not classified"] {
        let o = run(&solvent(skin_class), eye);
        assert!(
            matches!(
                o.verdict,
                Verdict::Undetermined {
                    reason: Reason::UnknownComponents,
                    ..
                }
            ),
            "skin {skin_class}: {:?}",
            o.verdict
        );
    }
    // A skin corrosive at 99 % is eye category 1 whatever the eye class says.
    let o = run(&solvent("Category 1B"), eye);
    assert_eq!(category(&o), Some("1"));
}

#[test]
fn eye_counts_a_skin_corrosive_once() {
    let ep = "serious_eye_damage_irritation";
    let both = comp(
        "a",
        "3",
        "3",
        json!({"skin_corrosion_irritation": "区分1B", ep: "区分1"}),
    );
    let o = run(&mixture(true, vec![both, water("97")]), ep);
    assert_eq!(category(&o), Some("1"));
    assert_eq!(o.contributions.len(), 1);
}

#[test]
fn acute_toxicity_additivity_formula() {
    // 50 % of an oral category 3 ingredient (conversion value 100 mg/kg).
    let k = "acute_toxicity_oral";
    let a = comp("a", "50", "50", json!({ k: "区分3" }));
    let o = run(&mixture(true, vec![a, water("50")]), k);
    assert_eq!(category(&o), Some("3")); // ATEmix = 100 / (50/100) = 200
}

#[test]
fn acute_unknown_above_ten_percent_is_corrected() {
    let k = "acute_toxicity_oral";
    let mut a = comp("a", "10", "10", json!({}));
    a["ate"] = json!({"oral": 5.5});
    let unknown = comp("u", "20", "20", json!({})); // no oral classification
    let o = run(&mixture(true, vec![a, unknown, water("70")]), k);
    // Corrected: (100 - 20) / (10 / 5.5) = 44, category 2. Uncorrected would be 55.
    assert_eq!(category(&o), Some("2"));
    assert!(
        o.limitations
            .iter()
            .any(|l| l.contains("unknown acute toxicity"))
    );
}

#[test]
fn concentration_range_straddling_a_limit_is_undetermined() {
    let ep = "carcinogenicity";
    let c = comp("a", "0.05", "0.2", json!({ ep: "区分1A" }));
    let o = run(&mixture(true, vec![c, water("99.8")]), ep);
    match o.verdict {
        Verdict::Undetermined {
            reason: Reason::Straddles,
            at_lower,
            at_upper,
            ..
        } => {
            assert_eq!(at_lower, None);
            assert_eq!(at_upper.as_deref(), Some("1A"));
        }
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn missing_data_is_never_not_classified() {
    let ep = "carcinogenicity";
    // 5 % ingredient without a carcinogenicity entry.
    let unknown = comp("u", "5", "5", json!({}));
    let o = run(&mixture(true, vec![unknown, water("95")]), ep);
    assert!(matches!(
        o.verdict,
        Verdict::Undetermined {
            reason: Reason::UnknownComponents,
            ..
        }
    ));
    // Below the 0.1 % limit of a carcinogen it cannot change the result.
    let trace = comp("t", "0.05", "0.05", json!({}));
    let o = run(&mixture(true, vec![trace, water("99.95")]), ep);
    assert_eq!(o.verdict, Verdict::NotClassified);
    // Declared incomplete: the unaccounted share counts as unknown.
    let o = run(&mixture(false, vec![water("90")]), ep);
    assert!(matches!(
        o.verdict,
        Verdict::Undetermined {
            reason: Reason::UnknownComponents,
            ..
        }
    ));
    // "Classification not possible" is unknown, not clear.
    let ni = comp("n", "5", "5", json!({ ep: "分類できない" }));
    let o = run(&mixture(true, vec![ni, water("95")]), ep);
    assert!(matches!(o.verdict, Verdict::Undetermined { .. }));
}

#[test]
fn a_classified_result_with_unknown_share_is_flagged() {
    let ep = "carcinogenicity";
    let c = comp("a", "0.1", "0.1", json!({ ep: "Category 1B" }));
    let unknown = comp("u", "5", "5", json!({}));
    let o = run(&mixture(true, vec![c, unknown, water("94.9")]), ep);
    assert_eq!(category(&o), Some("1B"));
    assert!(
        o.limitations
            .iter()
            .any(|l| l.contains("more severe category is possible"))
    );
}

#[test]
fn reproductive_toxicity_limits_are_exact() {
    let ep = "reproductive_toxicity";
    let one = |c: &str| comp("a", c, c, json!({ ep: "区分1B" }));
    let o = run(&mixture(true, vec![one("0.3"), water("99.7")]), ep);
    assert_eq!(category(&o), Some("1B"));
    let o = run(
        &mixture(true, vec![one("0.299999999"), water("99.700000001")]),
        ep,
    );
    assert_eq!(o.verdict, Verdict::NotClassified);
}

#[test]
fn respiratory_sensitiser_needs_the_physical_state() {
    let ep = "respiratory_sensitization";
    let c = comp("a", "0.5", "0.5", json!({ ep: "区分1" }));
    let clear = comp("w", "99.5", "99.5", json!({ ep: "区分に該当しない" }));
    let m = mixture(true, vec![c.clone(), clear.clone()]);
    assert!(matches!(
        run(&m, ep).verdict,
        Verdict::Undetermined {
            reason: Reason::MissingInput,
            ..
        }
    ));
    let mut gas = m.clone();
    gas.state = Some(chemilva_classify::PhysicalState::Gas);
    // Gas limits are v/v.
    for c in &mut gas.components {
        c.basis = chemilva_classify::Basis::VolumePercent;
    }
    assert_eq!(category(&run(&gas, ep)), Some("1")); // 0.5 % >= 0.2 % for gases
    let mut liquid = m;
    liquid.state = Some(chemilva_classify::PhysicalState::SolidOrLiquid);
    assert_eq!(run(&liquid, ep).verdict, Verdict::NotClassified); // 0.5 % < 1.0 %
}

#[test]
fn stot_tiers() {
    let ep = "stot_single";
    let one = |c: &str| comp("a", c, c, json!({ ep: "区分1（中枢神経系）" }));
    let o = run(&mixture(true, vec![one("10"), water("90")]), ep);
    assert_eq!(category(&o), Some("1"));
    let o = run(&mixture(true, vec![one("5"), water("95")]), ep);
    assert_eq!(category(&o), Some("2"));
}

#[test]
fn aspiration_needs_viscosity() {
    let ep = "aspiration_hazard";
    let c = comp("a", "15", "15", json!({ ep: "区分1" }));
    let mut m = mixture(true, vec![c, water("85")]);
    assert!(matches!(
        run(&m, ep).verdict,
        Verdict::Undetermined {
            reason: Reason::MissingInput,
            ..
        }
    ));
    m.kinematic_viscosity_40c = Some(20.5);
    assert_eq!(category(&run(&m, ep)), Some("1"));
    m.kinematic_viscosity_40c = Some(20.6);
    assert_eq!(run(&m, ep).verdict, Verdict::NotClassified);
}

#[test]
fn aquatic_summation_and_m_factor() {
    let ep = "aquatic_chronic";
    let mut c = comp("a", "2.5", "2.5", json!({ ep: "区分1" }));
    let m = mixture(true, vec![c.clone(), water("97.5")]);
    // M not stated: 1 is only a lower bound.
    assert!(matches!(
        run(&m, ep).verdict,
        Verdict::Undetermined {
            reason: Reason::MissingInput,
            ..
        }
    ));
    c["m_chronic"] = json!(10);
    let o = run(&mixture(true, vec![c, water("97.5")]), ep);
    assert_eq!(category(&o), Some("1")); // 2.5 × 10 = 25
    assert_eq!(o.contributions[0].factor, Some(10));
}

#[test]
fn chronic_two_uses_ten_times_the_weighted_category_one() {
    let ep = "aquatic_chronic";
    let mut c1 = comp("a", "1", "1", json!({ ep: "区分1" }));
    c1["m_chronic"] = json!(1);
    let c2 = comp("b", "15", "15", json!({ ep: "区分2" }));
    let o = run(&mixture(true, vec![c1, c2, water("84")]), ep);
    assert_eq!(category(&o), Some("2")); // 10 × 1 + 15 = 25
}

#[test]
fn physical_hazards_are_listed_not_decided() {
    let r = classify(&mixture(true, vec![water("100")]), RuleBook::Clp).unwrap();
    assert!(r.requires_testing.iter().any(|k| k == "flammable_liquid"));
    assert!(!r.outcomes.iter().any(|o| o.endpoint == "flammable_liquid"));
}

#[test]
fn invalid_input_is_rejected() {
    let bad = |v: Value| {
        serde_json::from_value::<Mixture>(v)
            .ok()
            .map(|m| classify(&m, RuleBook::Clp))
    };
    let mut mole = comp("a", "1", "1", json!({}));
    mole["basis"] = json!("mole_percent");
    assert!(
        bad(json!({"id":"m","complete":true,"components":[mole]}))
            .unwrap()
            .is_err()
    );
    let swapped = comp("a", "2", "1", json!({}));
    assert!(
        bad(json!({"id":"m","complete":true,"components":[swapped]}))
            .unwrap()
            .is_err()
    );
    let twice = vec![
        comp("a", "1", "1", json!({})),
        comp("a", "1", "1", json!({})),
    ];
    assert!(
        bad(json!({"id":"m","complete":true,"components":twice}))
            .unwrap()
            .is_err()
    );
    // Excess precision is refused, not rounded.
    assert!(
        bad(
            json!({"id":"m","complete":true,"components":[comp("a","0.0000000001","1",json!({}))]})
        )
        .is_none()
    );
}

#[test]
fn json_interface_round_trips() {
    let m = json!({"id": "m", "complete": true, "components": [
        comp("a", "10", "10", json!({"carcinogenicity": "Category 2"})), water("90")]});
    let out = classify_json(&m.to_string(), RuleBook::Clp).unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["rule_book"], "clp");
    let carc = v["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["endpoint"] == "carcinogenicity")
        .unwrap();
    assert_eq!(
        carc["verdict"],
        json!({"state": "classified", "category": "2"})
    );
    assert!(carc["rule"].as_str().unwrap().contains("Table 3.6.2"));
}

#[test]
fn shared_fixture_matches_the_golden_result() {
    // The CLI, Python and JavaScript tests compare against the same file.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/chemilva");
    let input = std::fs::read_to_string(root.join("inputs/synthetic-classify.json")).unwrap();
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(root.join("classify-expected.json")).unwrap(),
    )
    .unwrap();
    let actual: Value =
        serde_json::from_str(&classify_json(&input, RuleBook::Clp).unwrap()).unwrap();
    assert_eq!(actual, expected);
}

fn run_jis(m: &Mixture, endpoint: &str) -> Outcome {
    let report: Report = classify(m, RuleBook::Jis).unwrap();
    assert_eq!(report.rule_book, RuleBook::Jis);
    report
        .outcomes
        .into_iter()
        .find(|o| o.endpoint == endpoint)
        .unwrap_or_else(|| panic!("no outcome for {endpoint}"))
}

#[test]
fn jis_aquatic_acute_summation_reaches_category_two_and_three() {
    let m = mixture(
        true,
        vec![
            comp("a", "2.5", "2.5", json!({"aquatic_acute": "区分1"})),
            comp("b", "30", "30", json!({"aquatic_acute": "区分2"})),
            comp(
                "w",
                "67.5",
                "67.5",
                json!({"aquatic_acute": "区分に該当しない"}),
            ),
        ],
    );
    // 10 x 2.5 + 30 = 55 >= 25 -> Acute 2 (JIS only; CLP has no Acute 2).
    let mut a = m.clone();
    a.components[0].m_acute = Some(1);
    assert_eq!(category(&run_jis(&a, "aquatic_acute")), Some("2"));
    assert_eq!(category(&run(&a, "aquatic_acute")), None);
    let m3 = mixture(
        true,
        vec![
            comp("b", "2", "2", json!({"aquatic_acute": "区分2"})),
            comp("c", "20", "20", json!({"aquatic_acute": "区分3"})),
            comp(
                "w",
                "78",
                "78",
                json!({"aquatic_acute": "区分に該当しない"}),
            ),
        ],
    );
    // 10 x 2 + 20 = 40 >= 25 -> Acute 3.
    assert_eq!(category(&run_jis(&m3, "aquatic_acute")), Some("3"));
}

#[test]
fn jis_uses_category_five_conversion_value_for_acute_toxicity() {
    // 100 % of a category-5 ingredient: ATE 2500 mg/kg is above the category 4 limit.
    let m = mixture(
        true,
        vec![comp(
            "a",
            "100",
            "100",
            json!({"acute_toxicity_oral": "区分5"}),
        )],
    );
    assert_eq!(
        run_jis(&m, "acute_toxicity_oral").verdict,
        Verdict::NotClassified
    );
}

#[test]
fn a_complete_mixture_must_be_able_to_reach_100_percent() {
    let short = |complete: bool| {
        let m = json!({"id": "m", "complete": complete, "components": [
            comp("a", "10", "20", json!({})), comp("b", "30", "40", json!({}))]});
        classify(&serde_json::from_value(m).unwrap(), RuleBook::Clp)
    };
    assert!(short(true).unwrap_err().0.contains("less than 100 percent"));
    assert!(short(false).is_ok());
}

fn cat_of(m: &Mixture, ep: &str) -> Option<String> {
    category(&run(m, ep)).map(str::to_string)
}

#[test]
fn skin_corrosion_sub_categories_follow_the_cumulative_note() {
    let ep = "skin_corrosion_irritation";
    let c = |id: &str, cat: &str, conc: &str| comp(id, conc, conc, json!({ ep: cat }));
    let sum = |a: &str, b: &str, cat_b: &str| {
        let rest = 100.0 - a.parse::<f64>().unwrap() - b.parse::<f64>().unwrap();
        mixture(
            true,
            vec![
                c("a", "Category 1A", a),
                c("b", cat_b, b),
                water(&rest.to_string()),
            ],
        )
    };
    // 1A alone reaches 5 %.
    assert_eq!(
        cat_of(&sum("5", "5", "Category 1B"), ep).as_deref(),
        Some("1A")
    );
    // 1A below 5 % but 1A + 1B at 5 %: 1B.
    assert_eq!(
        cat_of(&sum("2", "3", "Category 1B"), ep).as_deref(),
        Some("1B")
    );
    // Only the sum of all three reaches 5 %: 1C.
    let m = mixture(
        true,
        vec![
            c("a", "Category 1A", "1"),
            c("b", "Category 1B", "2"),
            c("c", "Category 1C", "2"),
            water("95"),
        ],
    );
    assert_eq!(cat_of(&m, ep).as_deref(), Some("1C"));
    // An ingredient without sub-category makes the mixture plain category 1.
    assert_eq!(
        cat_of(&sum("2", "3", "Category 1"), ep).as_deref(),
        Some("1")
    );
    // Below 5 % the mixture is category 2, as before.
    assert_eq!(
        cat_of(&sum("2", "2", "Category 1B"), ep).as_deref(),
        Some("2")
    );
}

#[test]
fn jis_derives_skin_sub_categories_by_the_same_note() {
    // JIS Z 7252 carries the CLP/GHS note on cumulative sums (quoted in
    // NITE-Gmiccs logic Ver.3.1, Table 3.5.22).
    let ep = "skin_corrosion_irritation";
    let m = mixture(
        true,
        vec![
            comp("a", "3", "3", json!({ ep: "区分1A" })),
            comp("b", "3", "3", json!({ ep: "区分1B" })),
            water("94"),
        ],
    );
    let report = classify(&m, RuleBook::Jis).unwrap();
    let o = report.outcomes.iter().find(|o| o.endpoint == ep).unwrap();
    assert_eq!(category(o), Some("1B"));
}

#[test]
fn single_limit_classes_use_their_clp_limits() {
    let build = |key: &str, val: &str, conc: &str, rest: &str| {
        let mut clear = water(rest);
        clear["classifications"][key] = json!("not classified");
        mixture(
            true,
            vec![comp("a", conc, conc, json!({ key: val })), clear],
        )
    };
    // Lactation: 0.3 %.
    assert_eq!(
        cat_of(
            &build("lactation", "classified", "0.3", "99.7"),
            "lactation"
        )
        .as_deref(),
        Some("classified")
    );
    assert_eq!(
        run(
            &build("lactation", "classified", "0.299999999", "99.700000001"),
            "lactation"
        )
        .verdict,
        Verdict::NotClassified
    );
    // Ozone layer, endocrine disruptors, PBT family: 0.1 %.
    assert_eq!(
        cat_of(
            &build("ozone_layer", "Category 1", "0.1", "99.9"),
            "ozone_layer"
        )
        .as_deref(),
        Some("1")
    );
    assert_eq!(
        run(
            &build("ozone_layer", "Category 1", "0.099999999", "99.900000001"),
            "ozone_layer"
        )
        .verdict,
        Verdict::NotClassified
    );
    for key in ["pbt", "vpvb", "pmt", "vpvm"] {
        assert_eq!(
            cat_of(&build(key, "classified", "0.1", "99.9"), key).as_deref(),
            Some("classified"),
            "{key}"
        );
    }
    // Endocrine disruptors: category 1 at 0.1 %, category 2 at 1 %.
    let ed = "endocrine_disruption_human";
    assert_eq!(
        cat_of(&build(ed, "Category 1", "0.1", "99.9"), ed).as_deref(),
        Some("1")
    );
    assert_eq!(
        run(&build(ed, "Category 2", "0.9", "99.1"), ed).verdict,
        Verdict::NotClassified
    );
    assert_eq!(
        cat_of(&build(ed, "Category 2", "1", "99"), ed).as_deref(),
        Some("2")
    );
    let env = "endocrine_disruption_environment";
    assert_eq!(
        cat_of(&build(env, "Category 1", "0.1", "99.9"), env).as_deref(),
        Some("1")
    );
}

#[test]
fn an_unclassified_small_ingredient_can_hide_a_point_one_percent_class() {
    // 0.5 % of an ingredient with no PBT statement could still reach 0.1 %.
    let m = mixture(
        true,
        vec![
            comp("a", "0.5", "0.5", json!({})),
            comp("b", "99.5", "99.5", json!({ "pbt": "not classified" })),
        ],
    );
    assert!(matches!(
        run(&m, "pbt").verdict,
        Verdict::Undetermined {
            reason: Reason::UnknownComponents,
            ..
        }
    ));
}

#[test]
fn classes_nobody_states_are_listed_not_guessed() {
    let m = mixture(true, vec![water("100")]);
    let report = classify(&m, RuleBook::Clp).unwrap();
    assert!(report.outcomes.iter().all(|o| o.endpoint != "pbt"));
    assert!(report.not_evaluated.iter().any(|s| s.starts_with("pbt:")));
}

#[test]
fn a_small_very_toxic_ingredient_still_counts_in_the_ate_sum() {
    // 0.2 % of an oral category 1 ingredient (converted ATE 0.5 mg/kg) in water:
    // ATEmix = 100 / (0.2 / 0.5) = 250 mg/kg, category 3. CLP 3.1.3.6.1 (a)
    // includes every ingredient of known acute toxicity; the 1 % relevance
    // limit is for ingredients of unknown toxicity.
    let ep = "acute_toxicity_oral";
    let m = mixture(
        true,
        vec![
            comp("a", "0.2", "0.2", json!({ ep: "Category 1" })),
            water("99.8"),
        ],
    );
    assert_eq!(cat_of(&m, ep).as_deref(), Some("3"));
}

#[test]
fn jis_counts_not_classified_ingredients_at_the_category_five_value() {
    // 10 % of an oral category 4 ingredient (converted ATE 500) in a base that
    // is published as "not classified" (JIS: category 5 range, converted 2500):
    // ATEmix = 100 / (10 / 500 + 90 / 2500) = 1786 mg/kg, category 4.
    let ep = "acute_toxicity_oral";
    let build = |base: &str| {
        mixture(
            true,
            vec![
                comp("a", "10", "10", json!({ ep: "Category 4" })),
                comp("base", "90", "90", json!({ ep: base })),
            ],
        )
    };
    let o = run_jis(&build("区分に該当しない"), ep);
    assert_eq!(category(&o), Some("4"));
    // Outside the scope of classification: ignored, ATEmix = 5000, not classified.
    assert_eq!(
        run_jis(&build("分類対象外"), ep).verdict,
        Verdict::NotClassified
    );
    // CLP has no category 5: a not-classified ingredient is ignored.
    let report = classify(&build("not classified"), RuleBook::Clp).unwrap();
    let o = report.outcomes.iter().find(|o| o.endpoint == ep).unwrap();
    assert_eq!(o.verdict, Verdict::NotClassified);
}

#[test]
fn concentrations_of_different_kinds_give_no_category() {
    let ep = "skin_corrosion_irritation";
    let by_volume = |conc: &str| {
        let mut c = comp("a", conc, conc, json!({ ep: "Category 1A" }));
        c["basis"] = "volume_percent".into();
        c
    };
    let held = |m: &Mixture| {
        let report = classify(m, RuleBook::Clp).unwrap();
        report.outcomes.iter().all(|o| {
            o.contributions.is_empty()
                && matches!(
                    o.verdict,
                    Verdict::Undetermined {
                        reason: Reason::UnsupportedInput,
                        ..
                    }
                )
        })
    };
    // Mixed kinds are not added up, so the total above 100 is not an error.
    assert!(held(&mixture(true, vec![by_volume("50"), water("95")])));
    let mut liquid = mixture(true, vec![by_volume("100")]);
    liquid.state = Some(chemilva_classify::PhysicalState::SolidOrLiquid);
    assert!(held(&liquid));
    let mut gas = mixture(true, vec![water("100")]);
    gas.state = Some(chemilva_classify::PhysicalState::Gas);
    assert!(held(&gas));
    // All by volume with no state: taken to be a gas, and said so.
    let m = mixture(true, vec![by_volume("100")]);
    let report = classify(&m, RuleBook::Clp).unwrap();
    assert!(report.limitations.iter().any(|l| l.contains("gas mixture")));
    assert_eq!(category(&run(&m, ep)), Some("1A"));
}

#[test]
fn an_unknown_ingredient_counts_from_the_lowest_limit_of_the_class() {
    // (endpoint, just below the lowest limit, the limit)
    for (ep, below, at) in [
        ("respiratory_sensitization", "0.099999999", "0.1"),
        ("skin_sensitization", "0.099999999", "0.1"),
        ("germ_cell_mutagenicity", "0.099999999", "0.1"),
        ("carcinogenicity", "0.099999999", "0.1"),
        ("reproductive_toxicity", "0.299999999", "0.3"),
        ("stot_single", "0.999999999", "1"),
        ("stot_repeated", "0.999999999", "1"),
    ] {
        let of = |p: &str, book: RuleBook| {
            let p: f64 = p.parse().unwrap();
            let (p, rest) = (format!("{p:.9}"), format!("{:.9}", 100.0 - p));
            let m = mixture(
                true,
                vec![
                    comp("u", &p, &p, json!({})),
                    comp("known", &rest, &rest, json!({ ep: "not classified" })),
                ],
            );
            let report = classify(&m, book).unwrap();
            let o = report.outcomes.into_iter().find(|o| o.endpoint == ep);
            o.unwrap().verdict
        };
        for book in [RuleBook::Clp, RuleBook::Jis] {
            assert_eq!(of(below, book), Verdict::NotClassified, "{ep} {book:?}");
            assert!(
                matches!(
                    of(at, book),
                    Verdict::Undetermined {
                        reason: Reason::UnknownComponents,
                        ..
                    }
                ),
                "{ep} {book:?}"
            );
        }
    }
}

#[test]
fn a_category_stays_but_is_flagged_beside_a_small_unknown_ingredient() {
    let ep = "carcinogenicity";
    let m = mixture(
        true,
        vec![
            comp("a", "2", "2", json!({ ep: "Category 2" })),
            comp("u", "0.5", "0.5", json!({})),
            comp("w", "97.5", "97.5", json!({ ep: "not classified" })),
        ],
    );
    let o = run(&m, ep);
    assert_eq!(category(&o), Some("2"));
    assert!(
        o.limitations
            .iter()
            .any(|l| l.contains("0.5 percent unknown"))
    );
}

fn oral(id: &str, min: &str, max: &str, ate: f64) -> Value {
    let mut c = comp(id, min, max, json!({}));
    c["ate"] = json!({ "oral": ate });
    c
}

fn oral_category(m: &Mixture) -> Option<u32> {
    let o = classify(m, RuleBook::Clp)
        .unwrap()
        .outcomes
        .into_iter()
        .find(|o| o.endpoint == "acute_toxicity_oral")
        .unwrap();
    match o.verdict {
        Verdict::Classified { category } => Some(category.parse().unwrap()),
        Verdict::NotClassified => Some(5),
        _ => None,
    }
}

#[test]
fn acute_range_is_not_decided_by_its_two_ends() {
    // With more than 10 % unknown the numerator is reduced, so the category at
    // the ends of the ranges (4 and 4) differs from a point inside (3).
    let m = mixture(
        false,
        vec![
            oral("a", "10", "20", 140.0),
            oral("b", "20", "40", 100000.0),
        ],
    );
    let o = run(&m, "acute_toxicity_oral");
    match o.verdict {
        Verdict::Undetermined {
            reason: Reason::Straddles,
            at_lower,
            at_upper,
            ..
        } => {
            assert_eq!(at_lower.as_deref(), Some("4"));
            assert_eq!(at_upper.as_deref(), Some("3"));
        }
        other => panic!("unexpected {other:?}"),
    }
    let point = mixture(
        false,
        vec![
            oral("a", "20", "20", 140.0),
            oral("b", "20", "20", 100000.0),
        ],
    );
    assert_eq!(oral_category(&point), Some(3));
}

#[test]
fn a_decided_acute_range_holds_for_every_point_in_it() {
    // Whenever the engine decides a range, every point of the range has that category.
    let step = |lo: u32, hi: u32| (lo..=hi).step_by(5.max(((hi - lo) / 4) as usize));
    let mut decided = 0;
    for (alo, ahi) in [(10, 20), (30, 30), (5, 50)] {
        for (blo, bhi) in [(20, 40), (0, 10), (45, 45)] {
            for complete in [false, true] {
                let range = mixture(
                    complete,
                    vec![
                        oral("a", &alo.to_string(), &ahi.to_string(), 140.0),
                        oral("b", &blo.to_string(), &bhi.to_string(), 100000.0),
                        comp(
                            "w",
                            "0",
                            "100",
                            json!({"acute_toxicity_oral": "区分に該当しない"}),
                        ),
                    ],
                );
                let Some(expected) = oral_category(&range) else {
                    continue;
                };
                decided += 1;
                for a in step(alo, ahi) {
                    for b in step(blo, bhi) {
                        let w = (100 - a - b).to_string();
                        let point = mixture(
                            complete,
                            vec![
                                oral("a", &a.to_string(), &a.to_string(), 140.0),
                                oral("b", &b.to_string(), &b.to_string(), 100000.0),
                                comp(
                                    "w",
                                    &w,
                                    &w,
                                    json!({"acute_toxicity_oral": "区分に該当しない"}),
                                ),
                            ],
                        );
                        assert_eq!(
                            oral_category(&point),
                            Some(expected),
                            "a={a} b={b} complete={complete}"
                        );
                    }
                }
            }
        }
    }
    assert!(decided > 0);
}

/// CLP 3.1.3.6.2.3 and JIS Z 7252: formula 2 applies when the unknown share is
/// *more than* 10 %. A single composition of exactly 10 % uses formula 1.
#[test]
fn unknown_share_of_exactly_ten_percent_uses_formula_1() {
    let ep = "acute_toxicity_oral";
    let case = |known: &str, unknown: &str| {
        mixture(
            true,
            vec![
                json!({"id": "a", "basis": "mass_percent", "concentration": {"min": known, "max": known},
                       "classifications": {}, "ate": {"oral": 280.0}}),
                comp("u", unknown, unknown, json!({})),
            ],
        )
    };
    for book in [RuleBook::Clp, RuleBook::Jis] {
        let at = |m: &Mixture| {
            classify(m, book)
                .unwrap()
                .outcomes
                .into_iter()
                .find(|o| o.endpoint == ep)
                .unwrap()
        };
        // 100 / (90 / 280) = 311.1: category 4, not held.
        assert_eq!(category(&at(&case("90", "10"))), Some("4"));
        // Above 10 %, formula 2: 89.9 / (89.9 / 280) = 280: category 3.
        assert_eq!(category(&at(&case("89.9", "10.1"))), Some("3"));
    }
}

/// A published specific concentration limit replaces the generic one for that
/// ingredient (Annex I 1.1.2.3), in both directions.
#[test]
fn specific_limit_replaces_the_generic_one() {
    let lower = json!({"id": "a", "concentration": {"min": "0.05", "max": "0.05"},
        "basis": "mass_percent", "classifications": {"carcinogenicity": "Category 1B"},
        "specific_limits": {"carcinogenicity": [{"category": "1B", "min": "0.01"}]}});
    let m = mixture(true, vec![lower, water("99.95")]);
    let o = run(&m, "carcinogenicity");
    assert_eq!(
        category(&o),
        Some("1B"),
        "0.05 % is above the published 0.01 %"
    );
    assert!(
        o.limitations
            .iter()
            .any(|l| l.contains("specific concentration limits published")),
        "{:?}",
        o.limitations
    );

    let higher = json!({"id": "a", "concentration": {"min": "5", "max": "5"},
        "basis": "mass_percent", "classifications": {"skin_sensitization": "Category 1"},
        "specific_limits": {"skin_sensitization": [{"category": "1", "min": "10"}]}});
    let m = mixture(true, vec![higher, water("95")]);
    assert_eq!(
        category(&run(&m, "skin_sensitization")),
        None,
        "below the published 10 %"
    );
}

/// Annex VI also states a limit for a category the ingredient itself does not
/// carry (lead compounds: Repr. 1A, with Repr. 2 for mixtures at C ≥ 2.5 %).
#[test]
fn specific_limit_for_another_category_is_its_own_classification() {
    let at = |c: &str| {
        let lead = json!({"id": "lead", "concentration": {"min": c, "max": c},
            "basis": "mass_percent",
            "classifications": {"reproductive_toxicity": "Category 1A", "stot_repeated": "Category 2"},
            "specific_limits": {"reproductive_toxicity": [{"category": "2", "min": "2.5"}],
                                "stot_repeated": [{"category": "2", "min": "0.5"}]}});
        let m = mixture(
            true,
            vec![
                lead,
                water(&format!("{}", 100.0 - c.parse::<f64>().unwrap())),
            ],
        );
        (
            category(&run(&m, "reproductive_toxicity")).map(str::to_string),
            category(&run(&m, "stot_repeated")).map(str::to_string),
        )
    };
    // 1.6 %: Repr. 1A by the generic 0.3 % limit, STOT RE 2 by the published 0.5 %
    // (the generic limit for a category 2 ingredient is 10 %).
    assert_eq!(at("1.6"), (Some("1A".into()), Some("2".into())));
    // 0.2 %: below both.
    assert_eq!(at("0.2"), (None, None));
}

/// An ingredient whose own limits are published leaves the sums and is evaluated
/// against them: 10 % sulphuric acid is skin category 2, not category 1, even
/// though the substance is Skin Corr. 1A and 10 % is above the generic 5 %.
#[test]
fn specific_limit_takes_an_ingredient_out_of_the_sums() {
    let acid = |c: &str| {
        json!({"id": "acid", "concentration": {"min": c, "max": c},
            "basis": "mass_percent", "classifications": {"skin_corrosion_irritation": "Category 1A"},
            "specific_limits": {"skin_corrosion_irritation": [{"category": "1A", "min": "15"},
                                                              {"category": "2", "min": "5"}],
                                "serious_eye_damage_irritation": [{"category": "2", "min": "5"}]}})
    };
    let m = mixture(true, vec![acid("10"), water("90")]);
    let o = run(&m, "skin_corrosion_irritation");
    assert_eq!(category(&o), Some("2"));
    assert!(
        o.limitations
            .iter()
            .any(|l| l.contains("does not enter the sums")),
        "{:?}",
        o.limitations
    );
    assert_eq!(
        category(&run(&m, "serious_eye_damage_irritation")),
        Some("2")
    );

    let m = mixture(true, vec![acid("20"), water("80")]);
    assert_eq!(category(&run(&m, "skin_corrosion_irritation")), Some("1A"));

    let m = mixture(true, vec![acid("4"), water("96")]);
    assert_eq!(category(&run(&m, "skin_corrosion_irritation")), None);
}

/// Aquatic classes have no published concentration limits in Annex VI (they have
/// M-factors, which are a separate input), so one given there is not guessed at.
#[test]
fn specific_limit_on_an_aquatic_class_is_held() {
    let comp = json!({"id": "a", "concentration": {"min": "10", "max": "10"},
        "basis": "mass_percent", "classifications": {"aquatic_chronic": "Category 1"},
        "m_chronic": 1,
        "specific_limits": {"aquatic_chronic": [{"category": "1", "min": "5"}]}});
    let m = mixture(true, vec![comp, water("90")]);
    let o = run(&m, "aquatic_chronic");
    assert!(
        matches!(&o.verdict, Verdict::Undetermined { reason: Reason::UnsupportedInput, detail, .. }
            if detail.contains("summation")),
        "{:?}",
        o.verdict
    );
}
