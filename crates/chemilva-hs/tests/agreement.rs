#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, EvidenceSource, Level, Product, Table, Verdict};

fn suggest(input: serde_json::Value) -> chemilva_hs::Suggestion {
    let mut input = input;
    input["direction"] = "import".into();
    input["as_of"] = "2026-12-28".into();
    let product: Product = serde_json::from_value(input).unwrap();
    Estimator::new(Table::japan(Direction::Import).unwrap())
        .unwrap()
        .suggest(&product)
        .unwrap()
}

#[test]
fn cas_and_name_count_once() {
    let r = suggest(
        serde_json::json!({"cas": "67-64-1", "name": "acetone", "composition": {"kind": "substance"}}),
    );
    let heading = &r.agreement[1];
    assert!(heading.supporting.contains(&EvidenceSource::SubstanceList));
    assert_eq!(
        heading
            .supporting
            .iter()
            .filter(|s| **s == EvidenceSource::SubstanceList)
            .count(),
        1
    );
}

#[test]
fn structure_that_contradicts_the_name_opposes() {
    let r = suggest(serde_json::json!({
        "cas": "67-64-1", "smiles": "CCO", "composition": {"kind": "substance"}}));
    let heading = &r.agreement[1];
    assert_eq!(heading.verdict, Verdict::Review, "{r:?}");
    assert!(
        heading.opposing.contains(&EvidenceSource::Structure),
        "{r:?}"
    );
}

#[test]
fn missing_fields_become_questions() {
    let r = suggest(serde_json::json!({"cas": "67-64-1"}));
    assert_eq!(r.questions[0].field, "composition");
    assert!(r.questions[0].options.contains(&"preparation".to_string()));
    assert!(r.agreement.is_empty());
}

#[test]
fn levels_run_from_chapter_to_national() {
    let r = suggest(serde_json::json!({
        "cas": "67-64-1", "smiles": "CC(=O)C", "composition": {"kind": "substance"}}));
    let levels: Vec<Level> = r.agreement.iter().map(|l| l.level).collect();
    assert_eq!(
        levels,
        [
            Level::Chapter,
            Level::Heading,
            Level::Subheading,
            Level::Statistical
        ]
    );
    assert_eq!(r.agreement[1].verdict, Verdict::Agreed, "{r:?}");
}
