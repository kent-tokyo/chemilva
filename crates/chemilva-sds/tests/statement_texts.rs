use chemilva_sds::{TextStatus, check_statement_texts, with_published_statements};
use serde_json::{Value, json};

fn document() -> String {
    json!({"HazardIdentification": {"HazardLabelling": {
        "HazardStatement": [
            {"HazardStatementCode": "H225", "FullText": "引火性の高い液体及び蒸気。"},
            {"HazardStatementCode": "H319", "FullText": ["Causes serious", "eye irritation"]},
            {"HazardStatementCode": "H999", "FullText": "supplier wording"},
            {"HazardStatementCode": "H315"}
        ],
        "PrecautionaryStatements": {"Response": [
            {"PrecautionaryStatementCode": "P370+P378", "FullText": "Use dry powder to extinguish."}
        ]}
    }}})
    .to_string()
}

fn statuses(lang: &str) -> Vec<TextStatus> {
    let checks = check_statement_texts(&document(), lang).unwrap();
    checks.iter().map(|c| c.status).collect()
}

#[test]
fn stated_texts_are_compared_and_never_judged_wrong() {
    use TextStatus::*;
    // 及び and および are different wording, so the first one is for review.
    assert_eq!(
        statuses("ja"),
        [Differs, Differs, NoPublishedText, NoStatedText, HasBlank]
    );
    assert_eq!(statuses("en")[1], Same);
    assert!(check_statement_texts(&document(), "zh-cn").is_err());
    assert!(check_statement_texts("not json", "en").is_err());
}

#[test]
fn filling_keeps_what_the_sources_cannot_replace() {
    let filled: Value =
        serde_json::from_str(&with_published_statements(&document(), "en").unwrap()).unwrap();
    let labelling = &filled["HazardIdentification"]["HazardLabelling"];
    let hazard = &labelling["HazardStatement"];
    assert_eq!(hazard[0]["FullText"], "Highly flammable liquid and vapour.");
    assert_eq!(hazard[2]["FullText"], "supplier wording");
    assert_eq!(hazard[3]["FullText"], "Causes skin irritation.");
    // The published text has a blank, so the supplier's agent is kept.
    let response = &labelling["PrecautionaryStatements"]["Response"][0];
    assert_eq!(response["FullText"], "Use dry powder to extinguish.");
}

#[test]
fn a_filled_in_blank_is_the_same_but_still_needs_review() {
    let codes_only = json!({"PrecautionaryStatements": [
        {"PrecautionaryStatementCode": "P264"},
        {"PrecautionaryStatementCode": "P210"}
    ]})
    .to_string();
    let filled = with_published_statements(&codes_only, "ja").unwrap();
    let checks = check_statement_texts(&filled, "ja").unwrap();
    assert_eq!(checks[0].status, TextStatus::Same);
    assert!(checks[0].unfilled && checks[0].requires_review);
    assert!(!checks[1].unfilled && !checks[1].requires_review);
}
