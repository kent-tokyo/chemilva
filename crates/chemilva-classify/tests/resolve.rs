use chemilva_classify::{
    Mixture, Reason, Report, ResolutionStatus, RuleBook, Verdict, classify, classify_explained,
};
use serde_json::{Value, json};

const EP: &str = "skin_corrosion_irritation";

fn comp(id: &str, min: &str, max: &str, class: &str) -> Value {
    json!({"id": id, "concentration": {"min": min, "max": max}, "basis": "mass_percent",
           "classifications": {EP: class}})
}

fn mixture(complete: bool, components: Vec<Value>) -> Mixture {
    serde_json::from_value(json!({"id": "m", "complete": complete, "components": components}))
        .unwrap()
}

fn outcome(r: &Report) -> &chemilva_classify::Outcome {
    r.outcomes.iter().find(|o| o.endpoint == EP).unwrap()
}

#[test]
fn a_single_range_is_cut_at_the_limit() {
    // Corrosive 3 to 8 %: category 2 below 5 %, 1A from 5 %.
    let m = mixture(
        true,
        vec![
            comp("acid", "3", "8", "Category 1A"),
            comp("water", "92", "97", "Not classified"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    let o = outcome(&report);
    assert!(matches!(
        o.verdict,
        Verdict::Undetermined {
            reason: Reason::Straddles,
            ..
        }
    ));
    let r = o.resolution.as_ref().unwrap();
    let acid = r.pivotal.iter().find(|p| p.component_id == "acid").unwrap();
    let parts: Vec<_> = acid
        .parts
        .iter()
        .map(|p| (p.min.to_string(), p.max.to_string(), p.category.clone()))
        .collect();
    assert_eq!(parts.len(), 2, "{parts:?}");
    assert_eq!(parts[0].0, "3");
    assert_eq!(parts[0].1, "4.999999999");
    assert_eq!(parts[0].2.as_deref(), Some("2"));
    assert_eq!(parts[1].0, "5");
    assert_eq!(parts[1].1, "8");
    assert_eq!(parts[1].2.as_deref(), Some("1A"));
    assert!(r.advice.contains("acid"));
}

#[test]
fn the_plain_report_has_no_resolution() {
    let m = mixture(
        true,
        vec![
            comp("acid", "3", "8", "Category 1A"),
            comp("water", "92", "97", "Not classified"),
        ],
    );
    let report = classify(&m, RuleBook::Clp).unwrap();
    assert!(report.outcomes.iter().all(|o| o.resolution.is_none()));
}

#[test]
fn a_decided_result_is_left_alone() {
    let m = mixture(
        true,
        vec![
            comp("acid", "6", "8", "Category 1A"),
            comp("water", "92", "94", "Not classified"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    assert!(outcome(&report).resolution.is_none());
}

#[test]
fn two_ranges_that_both_matter_have_no_single_pivot() {
    // Two corrosives that each stay below 5 % alone but together pass it.
    let m = mixture(
        false,
        vec![
            comp("a", "0", "4", "Category 1A"),
            comp("b", "0", "4", "Category 1A"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    let o = outcome(&report);
    let r = o.resolution.as_ref().unwrap();
    assert_eq!(r.ranged_components, 2);
    assert!(r.pivotal.is_empty(), "{r:?}");
    // The rest of the composition is unknown, so no narrowing can decide it.
    assert_eq!(r.status, ResolutionStatus::MissingData);
}

#[test]
fn two_ranges_that_add_up_are_reported_together() {
    let m = mixture(
        true,
        vec![
            comp("a", "0", "4", "Category 1A"),
            comp("b", "0", "4", "Category 1A"),
            comp("water", "90", "100", "Not classified"),
        ],
    );
    let r = outcome(&classify_explained(&m, RuleBook::Clp).unwrap())
        .resolution
        .clone()
        .unwrap();
    assert!(r.pivotal.is_empty(), "{r:?}");
    assert_eq!(r.status, ResolutionStatus::SeveralIngredients);
    assert!(
        r.sets
            .iter()
            .any(|g| g.component_ids == ["a", "b"] && !g.proven),
        "{r:?}"
    );
    assert!(r.advice.contains("not proven"), "{}", r.advice);
}

#[test]
fn a_range_that_decides_only_above_a_limit_says_so() {
    // From 1 % the acid alone classifies the mixture; below it another
    // ingredient without a classification keeps the result open.
    let m = mixture(
        true,
        vec![
            comp("acid", "0", "20", "Category 1A"),
            json!({"id": "salt", "concentration": {"min": "2", "max": "2"},
                   "basis": "mass_percent", "classifications": {}}),
            comp("water", "78", "98", "Not classified"),
        ],
    );
    let r = outcome(&classify_explained(&m, RuleBook::Clp).unwrap())
        .resolution
        .clone()
        .unwrap();
    let acid = r.partial.iter().find(|p| p.component_id == "acid").unwrap();
    assert_eq!(acid.parts.first().unwrap().min.to_string(), "1");
    assert_eq!(acid.parts.last().unwrap().max.to_string(), "20");
    assert!(acid.open[0].needs.contains(&"salt".to_string()), "{r:?}");
}

#[test]
fn values_that_cannot_add_up_to_the_mixture_are_left_out() {
    // A complete mixture: above 40 % "a" the sum would pass 100 %.
    let m = mixture(
        true,
        vec![
            comp("a", "0", "60", "Category 1A"),
            comp("water", "60", "100", "Not classified"),
        ],
    );
    let r = outcome(&classify_explained(&m, RuleBook::Clp).unwrap())
        .resolution
        .clone()
        .unwrap();
    let a = r.pivotal.iter().find(|p| p.component_id == "a").unwrap();
    assert_eq!(a.parts.last().unwrap().max.to_string(), "40", "{r:?}");
}

#[test]
fn an_ingredient_that_cannot_settle_it_is_not_reported() {
    // The unrelated ingredient has a range too but never changes the result.
    let m = mixture(
        false,
        vec![
            comp("acid", "3", "8", "Category 1A"),
            comp("other", "0", "10", "Not classified"),
        ],
    );
    let report = classify_explained(&m, RuleBook::Clp).unwrap();
    let r = outcome(&report).resolution.clone().unwrap();
    assert!(r.pivotal.iter().all(|p| p.component_id == "acid"));
}

#[test]
fn json_carries_the_resolution() {
    let input = json!({"id": "m", "complete": true, "components": [
        comp("acid", "3", "8", "Category 1A"),
        comp("water", "92", "97", "Not classified")]});
    let out =
        chemilva_classify::classify_explained_json(&input.to_string(), RuleBook::Clp).unwrap();
    let v: Value = serde_json::from_str(&out).unwrap();
    let o = v["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["endpoint"] == EP)
        .unwrap();
    assert_eq!(o["resolution"]["pivotal"][0]["component_id"], "acid");
    assert_eq!(o["resolution"]["pivotal"][0]["parts"][1]["min"], "5");
}

#[test]
fn every_piece_agrees_with_classifying_a_value_inside_it() {
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = |n: u64| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state % n
    };
    let classes = ["Category 1A", "Category 2", "Not classified"];
    let mut pieces = 0;
    for _ in 0..200 {
        let components: Vec<Value> = (0..2 + next(3))
            .map(|i| {
                let lo = next(12);
                let hi = lo + next(30);
                let mut c = comp(&format!("c{i}"), &lo.to_string(), &hi.to_string(), "x");
                c["classifications"] = match next(4) {
                    3 => json!({}),
                    k => json!({EP: classes[k as usize]}),
                };
                c
            })
            .collect();
        let m = mixture(false, components);
        let Ok(report) = classify_explained(&m, RuleBook::Clp) else {
            continue;
        };
        let Some(r) = report.outcomes.iter().find(|o| o.endpoint == EP) else {
            continue;
        };
        let Some(r) = &r.resolution else { continue };
        let found = r
            .pivotal
            .iter()
            .map(|p| (&p.component_id, &p.parts))
            .chain(r.partial.iter().map(|p| (&p.component_id, &p.parts)));
        for (id, parts) in found {
            for part in parts {
                for value in [part.min, part.max] {
                    let mut pinned = m.clone();
                    let c = pinned.components.iter_mut().find(|c| &c.id == id).unwrap();
                    c.concentration.min = value;
                    c.concentration.max = value;
                    let Ok(direct) = classify(&pinned, RuleBook::Clp) else {
                        continue;
                    };
                    let got = match &outcome(&direct).verdict {
                        Verdict::Classified { category } => Some(category.clone()),
                        Verdict::NotClassified => None,
                        v => panic!("{id} at {value}: {v:?} for {m:?}"),
                    };
                    assert_eq!(got, part.category, "{id} at {value} in {m:?}");
                    pieces += 1;
                }
            }
        }
    }
    assert!(pieces > 100, "{pieces}");
}
