use chemilva_regulatory::handled::handled_json;
use serde_json::{Value, json};

const TOLUENE: &str = "108-88-3";
const WATER: &str = "7732-18-5";
const FORMALDEHYDE: &str = "50-00-0";
/// Mercury and boron compound: two designations, both counted as the element.
const TWO: &str = "102-98-7";
const CLASS_II: &str = "class_ii";

fn exact(p: &str) -> Value {
    json!({"min": p, "max": p})
}
fn cas(n: &str, percent: Value) -> Value {
    json!({"component": {"kind": "cas", "cas": n}, "percent": percent})
}
fn mass(id: &str, lines: Vec<Value>) -> Value {
    json!({"id": id, "basis": "mass_percent", "lines": lines})
}
/// A complete formulation: the rest is water, which is on no list.
fn full(id: &str, mut lines: Vec<Value>) -> Value {
    lines.push(cas(WATER, json!({"min": "0", "max": "100"})));
    let mut item = mass(id, lines);
    item["composition_complete"] = json!(true);
    item
}
fn kg(item: &str, value: &str) -> Value {
    json!({"item": item, "quantity": {"value": value, "unit": "kg"}})
}
fn request(issues: Vec<Value>, items: Vec<Value>) -> Value {
    json!({"fiscal_year": 2026, "issues": issues, "items": items})
}
fn run(v: &Value) -> Value {
    serde_json::from_str(&handled_json(&v.to_string()).unwrap()).unwrap()
}
fn one(percent: Value) -> Value {
    run(&request(
        vec![kg("P", "30")],
        vec![full("P", vec![cas(TOLUENE, percent)])],
    ))
}
fn row<'a>(out: &'a Value, n: &str) -> &'a Value {
    out["substances"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["cas"] == n)
        .unwrap()
}
fn source() -> Value {
    json!({"s": {"publisher": "QA", "title": "QA", "url": "https://example.com/a",
        "download_url": "https://example.com/a", "terms_url": "https://example.com/t",
        "retrieved_on": "2026-12-27", "sha256": "0".repeat(64),
        "attribution": "QA", "transformation": "synthetic"}})
}
fn evidence() -> Value {
    json!([{"source_id": "s", "locator": "1"}])
}

#[test]
fn issue_example() {
    let out = one(exact("70"));
    let r = row(&out, TOLUENE);
    assert_eq!(r["handled_kg"], exact("21"));
    assert_eq!(r["threshold_percent"], "1");
    assert_eq!(r["status"], "assessed");
    assert_eq!(out["status"], "assessed");
    assert_eq!(out["reasons"], json!(["outside_snapshot_period"]));
    assert!(out["unknown_items"].as_array().unwrap().is_empty());
}

#[test]
fn an_unlisted_remainder_is_not_read_as_free_of_the_substance() {
    let out = run(&request(
        vec![kg("P", "30")],
        vec![mass("P", vec![cas(TOLUENE, exact("70"))])],
    ));
    assert_eq!(out["unknown_items"], json!(["P"]));
    assert_eq!(
        row(&out, TOLUENE)["handled_kg"],
        json!({"min": "21", "max": null})
    );
}

#[test]
fn class_i_boundary_is_inclusive() {
    let below = one(exact("0.999999999"));
    assert_eq!(row(&below, TOLUENE)["handled_kg"], exact("0"));
    assert_eq!(row(&below, TOLUENE)["below_threshold_items"], json!(["P"]));
    for p in ["1", "1.000000001"] {
        let out = one(exact(p));
        assert!(
            row(&out, TOLUENE)["below_threshold_items"]
                .as_array()
                .unwrap()
                .is_empty()
        );
        assert_ne!(row(&out, TOLUENE)["handled_kg"]["max"], "0");
    }
    let straddle = one(json!({"min": "0.5", "max": "2"}));
    let r = row(&straddle, TOLUENE);
    assert_eq!(r["handled_kg"], json!({"min": "0", "max": "0.6"}));
    assert_eq!(r["undecided_items"], json!(["P"]));
    assert_eq!(r["status"], "needs_information");
    assert_eq!(straddle["status"], "needs_information");
}

#[test]
fn specified_class_i_uses_a_tenth_of_a_percent() {
    for (p, below) in [
        ("0.099999999", true),
        ("0.1", false),
        ("0.100000001", false),
    ] {
        let out = run(&request(
            vec![kg("P", "100")],
            vec![full("P", vec![cas(FORMALDEHYDE, exact(p))])],
        ));
        let r = row(&out, FORMALDEHYDE);
        assert_eq!(r["threshold_percent"], "0.1");
        assert_eq!(
            !r["below_threshold_items"].as_array().unwrap().is_empty(),
            below,
            "{p}"
        );
    }
}

#[test]
fn volume_needs_a_density_and_a_density_range_widens_the_amount() {
    let issue = json!({"item": "P", "quantity": {"value": "10", "unit": "L"}});
    let items = vec![full("P", vec![cas(TOLUENE, exact("50"))])];
    let out = run(&request(vec![issue.clone()], items.clone()));
    let r = row(&out, TOLUENE);
    assert_eq!(r["handled_kg"], Value::Null);
    assert_eq!(r["reasons"], json!(["density_missing"]));
    // A known issue of the same item still gives a lower limit.
    let out = run(&request(vec![issue.clone(), kg("P", "4")], items.clone()));
    assert_eq!(
        row(&out, TOLUENE)["handled_kg"],
        json!({"min": "2", "max": null})
    );
    let mut dense = issue;
    dense["density"] =
        json!({"min": "0.8", "max": "0.9", "unit": "kg/L", "references": evidence()});
    let mut v = request(vec![dense], items);
    v["sources"] = source();
    assert_eq!(
        row(&run(&v), TOLUENE)["handled_kg"],
        json!({"min": "4", "max": "4.5"})
    );
}

#[test]
fn units_and_repeated_issues() {
    let items = vec![full("P", vec![cas(TOLUENE, exact("100"))])];
    let issue = |v: &str, u: &str| json!({"item": "P", "quantity": {"value": v, "unit": u}});
    let out = run(&request(
        vec![issue("500", "g"), issue("1", "t"), kg("P", "0.5")],
        items,
    ));
    assert_eq!(row(&out, TOLUENE)["handled_kg"], exact("1001"));
}

#[test]
fn unknown_parts_leave_no_upper_limit() {
    let out = run(&request(
        vec![kg("P", "100"), kg("Q", "10")],
        vec![
            mass("P", vec![cas(TOLUENE, exact("40"))]),
            full("Q", vec![cas(TOLUENE, exact("100"))]),
        ],
    ));
    assert_eq!(out["unknown_items"], json!(["P"]));
    let r = row(&out, TOLUENE);
    assert_eq!(r["handled_kg"], json!({"min": "50", "max": null}));
    assert_eq!(r["status"], "needs_information");
}

#[test]
fn an_issued_material_of_an_issued_product_is_reported() {
    let item = |id: &str| json!({"component": {"kind": "item", "id": id}, "percent": exact("100")});
    let items = vec![
        mass("A", vec![cas(TOLUENE, exact("100"))]),
        mass("M", vec![item("A")]),
        mass("P", vec![item("M")]),
    ];
    let out = run(&request(vec![kg("P", "1"), kg("A", "1")], items.clone()));
    assert_eq!(
        out["warnings"],
        json!([{"kind": "possible_double_counting", "item": "P", "contains": "A"}])
    );
    let out = run(&request(vec![kg("M", "1"), kg("A", "1")], items));
    assert_eq!(out["warnings"][0]["item"], "M");
}

#[test]
fn threshold_applies_to_the_sum_of_one_ordinance_number() {
    // Two boron compounds at 0.6 % of boron each are 1.2 % of the designation.
    let (a, b) = ("10043-35-3", "1330-43-4");
    let items = vec![full("P", vec![cas(a, exact("0.6")), cas(b, exact("0.6"))])];
    let conversion = |n: &str| json!({"cas": n, "basis": "ほう素", "numerator": 1, "denominator": 1, "references": evidence()});
    let mut v = request(vec![kg("P", "100")], items);
    v["sources"] = source();
    v["conversions"] = json!([conversion(a), conversion(b)]);
    let out = run(&v);
    for n in [a, b] {
        assert_eq!(row(&out, n)["handled_kg"], exact("0.6"));
        assert_eq!(row(&out, n)["status"], "assessed");
    }
}

#[test]
fn element_conversion_is_applied_or_reported_missing() {
    let items = vec![full("P", vec![cas(TWO, exact("50"))])];
    let mut v = request(vec![kg("P", "10")], items);
    let out = run(&v);
    for r in out["substances"].as_array().unwrap() {
        assert_eq!(r["handled_kg"], Value::Null);
        assert_eq!(r["reasons"][0], "conversion_missing");
    }
    v["sources"] = source();
    v["conversions"] = json!([
        {"cas": TWO, "basis": "水銀", "numerator": 1, "denominator": 2, "references": evidence()}
    ]);
    let out = run(&v);
    let rows = out["substances"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0]["designation"]["ordinance_number"], "1-272");
    assert_eq!(rows[0]["handled_kg"], exact("2.5"));
    assert_eq!(rows[1]["handled_kg"], Value::Null);
}

#[test]
fn class_ii_unlisted_and_earlier_years() {
    let out = run(&request(
        vec![kg("P", "10")],
        vec![mass("P", vec![cas(WATER, exact("100"))])],
    ));
    assert_eq!(out["not_in_source_list"], json!([WATER]));
    assert!(out["substances"].as_array().unwrap().is_empty());
    let catalog = chemilva_regulatory::Catalog::japan().unwrap();
    let second = catalog
        .snapshot()
        .substances
        .iter()
        .find(|s| {
            serde_json::to_value(s.designations[0].category).unwrap() == CLASS_II
                && s.designations.len() == 1
                && s.cas.is_some()
        })
        .unwrap()
        .cas
        .clone()
        .unwrap();
    let out = run(&request(
        vec![kg("P", "10")],
        vec![mass("P", vec![cas(&second, exact("100"))])],
    ));
    assert_eq!(row(&out, &second)["status"], "not_reportable");
    assert_eq!(row(&out, &second)["handled_kg"], Value::Null);
    let mut early = request(
        vec![kg("P", "10")],
        vec![mass("P", vec![cas(TOLUENE, exact("100"))])],
    );
    early["fiscal_year"] = json!(2022);
    let out = run(&early);
    assert_eq!(out["status"], "needs_information");
    assert!(out["substances"].as_array().unwrap().is_empty());
}

#[test]
fn invalid_input_is_refused() {
    let items = vec![mass("P", vec![cas(TOLUENE, exact("100"))])];
    for value in ["-1", "1.", "1e3", "1.0000000001", "10000000000000"] {
        let v = request(vec![kg("P", value)], items.clone());
        assert!(handled_json(&v.to_string()).is_err(), "{value}");
    }
    assert!(handled_json(&request(vec![], items.clone()).to_string()).is_err());
    assert!(handled_json(&request(vec![kg("X", "1")], items).to_string()).is_err());
}
