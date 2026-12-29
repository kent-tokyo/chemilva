//! Accuracy on a random sample of the advance rulings that were set aside before
//! the rules were written. Inputs were typed by hand from each description with
//! the ruled code hidden, after the rules were fixed. Do not tune the rules or
//! the substance lists to these cases.
#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, Product, Status, Table};

#[derive(serde::Deserialize)]
struct Case {
    url: String,
    expected: String,
    product: serde_json::Value,
}

#[test]
fn set_aside_rulings() {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let cases: Vec<Case> = serde_json::from_str(include_str!("data/ruling-cases.json")).unwrap();
    let mut correct = [0usize; 3];
    let mut deepest = [0usize; 3];
    let mut answered = 0;
    let mut wrong_single = 0;
    for case in &cases {
        let mut product = case.product.clone();
        product["direction"] = "import".into();
        product["as_of"] = "2026-12-28".into();
        let product: Product = serde_json::from_value(product).unwrap();
        let result = estimator.suggest(&product).unwrap();
        let Some(first) = result.candidates.first() else {
            continue;
        };
        answered += 1;
        let code = first.code.as_str();
        for (n, digits) in [2, 4, 6].into_iter().enumerate() {
            if code.len() >= digits {
                deepest[n] += 1;
                if case.expected.starts_with(&code[..digits]) {
                    correct[n] += 1;
                }
            }
        }
        if result.status == Status::SingleCandidate && !case.expected.starts_with(code) {
            wrong_single += 1;
            println!("{} {code}, ruled {}", case.url, case.expected);
        }
    }
    println!(
        "cases {}, answered {answered}; correct/given at chapter {}/{}, heading {}/{}, \
         subheading {}/{}; wrong single candidates {wrong_single}",
        cases.len(),
        correct[0],
        deepest[0],
        correct[1],
        deepest[1],
        correct[2],
        deepest[2],
    );
}
