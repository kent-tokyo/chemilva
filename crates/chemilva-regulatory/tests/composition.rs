use chemilva_regulatory::composition::{Composition, Expansion, expand_json};
use serde_json::{Value, json};

const ALPHA: &str = "71-43-2";
const BETA: &str = "108-88-3";
const GAMMA: &str = "7732-18-5";

fn range(min: &str, max: &str) -> Value {
    json!({"min": min, "max": max})
}
fn cas(n: &str, percent: Value) -> Value {
    json!({"component": {"kind": "cas", "cas": n}, "percent": percent})
}
fn item(id: &str, percent: Value) -> Value {
    json!({"component": {"kind": "item", "id": id}, "percent": percent})
}
fn exact(p: &str) -> Value {
    range(p, p)
}
fn mass(id: &str, lines: Vec<Value>) -> Value {
    json!({"id": id, "basis": "mass_percent", "lines": lines})
}
fn input(items: Vec<Value>) -> Value {
    json!({"product": "P", "items": items})
}
fn expand(v: &Value) -> Expansion {
    Composition::from_json(&v.to_string())
        .unwrap()
        .expand()
        .unwrap()
}
fn output(v: &Value) -> Value {
    serde_json::from_str(&expand_json(&v.to_string()).unwrap()).unwrap()
}
fn error(v: &Value) -> String {
    expand_json(&v.to_string()).unwrap_err().to_string()
}
fn total(out: &Value, n: &str) -> Value {
    out["substances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["cas"] == n)
        .unwrap()["total"]
        .clone()
}
fn issue_example() -> Value {
    input(vec![
        mass("A", vec![cas(ALPHA, exact("70")), cas(BETA, exact("30"))]),
        mass("B", vec![cas(ALPHA, exact("20")), cas(GAMMA, exact("80"))]),
        mass("P", vec![item("A", exact("60")), item("B", exact("40"))]),
    ])
}

#[test]
fn nested_materials_expand_to_substance_totals() {
    let out = output(&issue_example());
    assert_eq!(total(&out, ALPHA), exact("50"));
    assert_eq!(total(&out, BETA), exact("18"));
    assert_eq!(total(&out, GAMMA), exact("32"));
    assert_eq!(out["unknown"], Value::Null);
    let paths = out["substances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["cas"] == ALPHA)
        .unwrap()["paths"]
        .as_array()
        .unwrap();
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[0]["items"], json!(["P", "A"]));
    assert_eq!(paths[0]["interval"], exact("42"));
}

#[test]
fn a_cycle_is_an_error_even_if_the_product_does_not_reach_it() {
    let loop_ = vec![
        mass("A", vec![item("B", exact("100"))]),
        mass("B", vec![item("A", exact("100"))]),
    ];
    let mut reached = loop_.clone();
    reached.push(mass("P", vec![item("A", exact("100"))]));
    assert!(error(&input(reached)).contains("A -> B -> A"));
    let mut apart = loop_;
    apart.push(mass("P", vec![cas(ALPHA, exact("100"))]));
    assert!(error(&input(apart)).contains("cycle"));
    let own = input(vec![mass("P", vec![item("P", exact("1"))])]);
    assert!(error(&own).contains("P -> P"));
}

#[test]
fn a_missing_amount_is_never_zero() {
    let out = output(&input(vec![mass(
        "P",
        vec![cas(ALPHA, exact("40")), cas(BETA, Value::Null)],
    )]));
    assert_eq!(total(&out, BETA), range("0", "100"));
    assert_eq!(out["substances"][0]["uncertain"], true);
    assert_eq!(out["unknown"]["total"], range("0", "60"));
    assert_eq!(
        out["unknown"]["paths"][0]["reasons"],
        json!(["unlisted_remainder"])
    );
}

#[test]
fn undisclosed_parts_and_remainders_stay_unknown() {
    let undisclosed = json!({
        "component": {"kind": "undisclosed", "name": "trade secret"},
        "percent": range("5", "10"),
    });
    let out = output(&input(vec![
        mass("A", vec![]),
        mass(
            "P",
            vec![cas(ALPHA, exact("70")), undisclosed, item("A", exact("10"))],
        ),
    ]));
    // 5 to 10 undisclosed, 10 from the empty material, 10 to 15 unlisted.
    assert_eq!(out["unknown"]["total"], range("25", "35"));
    assert_eq!(out["unknown"]["paths"][0]["name"], "trade secret");
    let mut complete = input(vec![mass("P", vec![cas(ALPHA, range("90", "100"))])]);
    complete["items"][0]["composition_complete"] = json!(true);
    assert!(expand(&complete).unknown.is_none());
}

#[test]
fn bad_amounts_and_references_are_refused() {
    let one = |line| input(vec![mass("P", vec![line])]);
    assert!(error(&one(cas(ALPHA, range("2", "1")))).contains("reversed"));
    assert!(error(&one(cas("71-43-3", exact("1")))).contains("CAS"));
    assert!(error(&one(item("X", exact("1")))).contains("unknown item X"));
    let over = input(vec![mass(
        "P",
        vec![cas(ALPHA, exact("60")), cas(BETA, exact("41"))],
    )]);
    assert!(error(&over).contains("exceed 100"));
    let mut short = one(cas(ALPHA, exact("60")));
    short["items"][0]["composition_complete"] = json!(true);
    assert!(error(&short).contains("below 100"));
    let twice = input(vec![mass("P", vec![]), mass("P", vec![])]);
    assert!(error(&twice).contains("duplicate item"));
    assert!(error(&input(vec![mass("Q", vec![])])).contains("product"));
}

#[test]
fn bases_are_combined_only_through_a_sourced_conversion() {
    let source = json!({"qa": {
        "publisher": "QA", "title": "Synthetic", "url": "https://example.invalid",
        "download_url": "https://example.invalid", "terms_url": "https://example.invalid",
        "retrieved_on": "2026-12-29", "sha256": "0".repeat(64),
        "attribution": "synthetic", "transformation": "none",
    }});
    let mut v = input(vec![
        json!({"id": "A", "basis": "volume_percent", "lines": [cas(ALPHA, exact("50"))]}),
        mass("P", vec![item("A", exact("100"))]),
    ]);
    let out = output(&v);
    assert_eq!(total(&out, ALPHA), range("0", "100"));
    assert_eq!(
        out["substances"][0]["paths"][0]["reasons"],
        json!(["basis_not_converted"])
    );
    assert_eq!(out["unknown"]["total"], range("0", "100"));
    v["items"][0]["lines"][0]["conversions"] = json!([{
        "basis": "mass_percent",
        "percent": exact("40"),
        "references": [{"source_id": "qa", "locator": "row 1"}],
    }]);
    assert!(error(&v).contains("evidence"));
    v["sources"] = source;
    let out = output(&v);
    assert_eq!(total(&out, ALPHA), exact("40"));
    assert_eq!(out["unknown"]["total"], exact("60"));
    assert_eq!(
        out["substances"][0]["paths"][0]["references"][0]["source_id"],
        "qa"
    );
    v["items"][0]["lines"][0]["conversions"][0]["basis"] = json!("volume_percent");
    assert!(error(&v).contains("duplicate conversion basis"));
}

#[test]
fn products_of_ranges_round_outward() {
    let third = range("33.333333333", "33.333333333");
    let out = output(&input(vec![
        mass("B", vec![cas(ALPHA, third.clone())]),
        mass("A", vec![item("B", third.clone())]),
        mass("P", vec![item("A", third)]),
    ]));
    // 33.333333333 percent cubed is 3.70370370359… percent.
    assert_eq!(total(&out, ALPHA), range("3.703703703", "3.703703704"));
}

#[test]
fn shared_materials_are_listed_once_per_path() {
    let out = output(&input(vec![
        mass("C", vec![cas(ALPHA, exact("100"))]),
        mass("A", vec![item("C", exact("100"))]),
        mass("B", vec![item("C", exact("100"))]),
        mass("P", vec![item("A", exact("50")), item("B", exact("50"))]),
    ]));
    assert_eq!(total(&out, ALPHA), exact("100"));
    assert_eq!(out["substances"][0]["paths"].as_array().unwrap().len(), 2);
}

#[test]
fn deep_and_exploding_trees_are_refused_without_being_listed() {
    let chain = |n: usize| {
        let mut items: Vec<_> = (1..n)
            .map(|i| {
                let id = if i == 1 { "P".into() } else { format!("M{i}") };
                mass(&id, vec![item(&format!("M{}", i + 1), exact("100"))])
            })
            .collect();
        items.push(mass(&format!("M{n}"), vec![cas(ALPHA, exact("100"))]));
        input(items)
    };
    assert_eq!(total(&output(&chain(64)), ALPHA), exact("100"));
    assert!(error(&chain(65)).contains("deeply"));
    assert!(error(&chain(100_000)).contains("deeply"));
    let doubling: Vec<_> = (0..40)
        .map(|i| {
            let id = if i == 0 { "P".into() } else { format!("M{i}") };
            let next = format!("M{}", i + 1);
            mass(
                &id,
                vec![item(&next, exact("50")), item(&next, exact("50"))],
            )
        })
        .chain([mass("M40", vec![cas(ALPHA, exact("100"))])])
        .collect();
    assert!(error(&input(doubling)).contains("too many"));
}
