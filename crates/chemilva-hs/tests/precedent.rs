//! Published rulings and the chapter 38 functions.
use chemilva_hs::{Direction, Estimator, Product, Status, Suggestion, Table};

fn suggest(mut value: serde_json::Value) -> Suggestion {
    value["direction"] = "import".into();
    value["as_of"] = "2026-12-28".into();
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let product: Product = serde_json::from_value(value).unwrap();
    estimator.suggest(&product).unwrap()
}

#[test]
fn rulings_are_shown_and_do_not_decide() {
    let found = suggest(serde_json::json!({"name": "ソルビトール"}));
    assert_eq!(found.status, Status::NeedsInformation);
    assert!(found.candidates.is_empty());
    assert!(!found.precedents.is_empty() && found.precedents.len() <= 5);
    let first = &found.precedents[0];
    assert!(first.url.starts_with("https://www.customs.go.jp/"));
    assert_eq!(first.subheading().unwrap().as_str(), "290544");
    // Too short a name matches nothing.
    assert!(
        suggest(serde_json::json!({"name": "水"}))
            .precedents
            .is_empty()
    );
}

#[test]
fn kana_spellings_are_one_name() {
    for name in ["ヨウ素", "よう素", "化学的に単一のよう素"] {
        let found = suggest(serde_json::json!({
            "name": name, "composition": {"kind": "substance"}
        }));
        assert_eq!(found.candidates[0].code.as_str(), "280120", "{name}");
    }
}

#[test]
fn a_function_settles_its_line() {
    for (function, code) in [
        ("herbicide", "380893"),
        ("precious_metal_catalyst", "381512"),
        ("biodiesel", "3826"),
        ("residual", "3824"),
    ] {
        let found = suggest(serde_json::json!({
            "name": "product x", "composition": {"kind": "preparation"},
            "preparation_function": function
        }));
        assert!(
            found
                .candidates
                .first()
                .is_some_and(|c| c.code.as_str().starts_with(code)),
            "{function}: {:?}",
            found.status
        );
    }
}
