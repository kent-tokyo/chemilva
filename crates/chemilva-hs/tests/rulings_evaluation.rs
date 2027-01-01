//! Accuracy on a random sample of the advance rulings that were set aside before
//! the rules were written. Inputs were typed by hand from each description with
//! the ruled code hidden, after the rules were fixed.
//!
//! The wrong answers of the first run were then read and the rules corrected, so
//! this set is now a regression test, not an independent measure of accuracy.
#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, Product, Status, Table, Verdict};

#[derive(serde::Deserialize)]
struct Case {
    url: String,
    expected: String,
    product: serde_json::Value,
}

struct Score {
    cases: usize,
    answered: usize,
    correct: [usize; 3],
    deepest: [usize; 3],
    wrong_single: usize,
}

fn score(data: &str) -> Score {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let cases: Vec<Case> = serde_json::from_str(data).unwrap();
    let mut correct = [0usize; 3];
    let mut deepest = [0usize; 3];
    let mut answered = 0;
    let mut wrong_single = 0;
    let mut agreed = [0usize; 3];
    let mut agreed_wrong = [0usize; 3];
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
        for (n, level) in result.agreement.iter().take(3).enumerate() {
            if level.verdict == Verdict::Agreed {
                agreed[n] += 1;
                let code = level.code.as_ref().unwrap();
                agreed_wrong[n] += usize::from(!case.expected.starts_with(code.as_str()));
            }
        }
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
    println!("agreed {agreed:?}, of which wrong {agreed_wrong:?}");
    // `agreed` must not be said of a code that customs ruled otherwise.
    assert_eq!(agreed_wrong, [0; 3]);
    Score {
        cases: cases.len(),
        answered,
        correct,
        deepest,
        wrong_single,
    }
}

#[test]
fn set_aside_rulings() {
    let s = score(include_str!("data/ruling-cases.json"));
    // Floors at the measured result: a change that answers less or less well
    // fails here. Raise them when the result improves.
    assert!(s.cases == 68 && s.answered >= 27, "answered {}", s.answered);
    assert!(s.correct[0] >= 27 && s.correct[1] >= 25 && s.correct[2] >= 16);
    assert_eq!(s.wrong_single, 0);
    check_readme(&s, 1);
}

/// The table in the README is what users read: keep it at the measured values.
/// `back` picks a "now" column, counted from the right.
fn check_readme(s: &Score, back: usize) {
    let readme = include_str!("../README.md");
    let readme = &readme[readme
        .find("### Set-aside rulings")
        .expect("README section")..];
    let row = |name: &str| {
        let line = readme
            .lines()
            .find(|l| l.starts_with(&format!("| {name}")))
            .unwrap_or_else(|| panic!("README has no row {name}"));
        line.trim_end_matches('|')
            .rsplit('|')
            .nth(back - 1)
            .unwrap()
            .trim()
    };
    assert_eq!(
        row("Cases answered"),
        format!("{} of {}", s.answered, s.cases)
    );
    for (n, name) in ["Chapter correct", "Heading correct", "Six digits correct"]
        .into_iter()
        .enumerate()
    {
        assert_eq!(row(name), format!("{} of {}", s.correct[n], s.deepest[n]));
    }
    assert_eq!(row("Wrong single candidate"), s.wrong_single.to_string());
}

/// A second sample of 30 set-aside rulings, typed with the code hidden after the
/// corrections above. Its first run, the independent measure, gave: answered 9,
/// heading 7/9, subheading 3/4, wrong single candidates 2. One of the two was a
/// reading bug (a nitrate ester written `O=[N+]([O-])O`), fixed afterwards, so
/// the floors below are the result with that fix.
#[test]
fn second_set_aside_rulings() {
    let s = score(include_str!("data/ruling-cases-2.json"));
    assert!(s.cases == 30 && s.answered >= 9, "answered {}", s.answered);
    assert!(s.correct[0] >= 9 && s.correct[1] >= 8 && s.correct[2] >= 3);
    assert!(s.wrong_single <= 1);
    check_readme(&s, 2);
}

/// All 21 chapter 28 rulings outside the two samples above, typed after the
/// chapter 28 rules were written and before the ruled codes were looked at.
/// First run: answered 15, heading and subheading 14/15, wrong single
/// candidates 1. That one, a double fluoride, now gets no candidate.
#[test]
fn chapter_28_rulings() {
    let s = score(include_str!("data/ruling-cases-ch28.json"));
    assert!(s.cases == 21 && s.answered >= 14, "answered {}", s.answered);
    assert_eq!(s.correct, s.deepest);
    assert!(s.correct[2] >= 14);
    assert_eq!(s.wrong_single, 0);
}

/// 109 rulings used by no earlier sample: the 87 set-aside ones still untyped
/// and 22 rulings of chapters 34 and 39, which the tables do not hold, picked by
/// a hash of their numbers. Typed with the codes hidden after the rules were
/// fixed; the rules have not been changed for them.
#[test]
fn third_unused_rulings() {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let cases: Vec<Case> = serde_json::from_str(include_str!("data/ruling-cases-3.json")).unwrap();
    // [in scope, chapters the tables do not hold]
    let (mut total, mut answered) = ([0usize; 2], [0usize; 2]);
    // Chapter, heading and subheading of the first and of any of the first three.
    let (mut top1, mut top3) = ([0usize; 3], [0usize; 3]);
    let mut given = [0usize; 3];
    let mut wrong_single = [0usize; 2];
    let mut agreed_wrong = 0;
    for case in &cases {
        let mut product = case.product.clone();
        product["direction"] = "import".into();
        product["as_of"] = "2026-12-28".into();
        let product: Product = serde_json::from_value(product).unwrap();
        let result = estimator.suggest(&product).unwrap();
        let out = usize::from(!["28", "29", "38"].contains(&&case.expected[..2]));
        total[out] += 1;
        for level in &result.agreement {
            if level.verdict == Verdict::Agreed {
                // The last level can carry the nine-digit statistical code.
                let code = level.code.as_ref().unwrap().as_str();
                agreed_wrong += usize::from(!case.expected.starts_with(&code[..code.len().min(6)]));
            }
        }
        let Some(first) = result.candidates.first() else {
            continue;
        };
        answered[out] += 1;
        if result.status == Status::SingleCandidate
            && !case.expected.starts_with(first.code.as_str())
        {
            wrong_single[out] += 1;
            println!(
                "{} {}, ruled {}",
                case.url,
                first.code.as_str(),
                case.expected
            );
        }
        if out == 1 {
            continue;
        }
        for (n, digits) in [2, 4, 6].into_iter().enumerate() {
            let matches =
                |code: &str| code.len() >= digits && case.expected.starts_with(&code[..digits]);
            if first.code.as_str().len() >= digits {
                given[n] += 1;
                top1[n] += usize::from(matches(first.code.as_str()));
            }
            top3[n] += usize::from(
                result
                    .candidates
                    .iter()
                    .take(3)
                    .any(|c| matches(c.code.as_str())),
            );
        }
    }
    println!(
        "total {total:?}, answered {answered:?}, given {given:?}, top1 {top1:?}, top3 {top3:?}, \
         wrong single {wrong_single:?}, agreed wrong {agreed_wrong}"
    );
    // The first run, measured on 2027-01-01; these are its floors.
    assert_eq!(total, [87, 22]);
    assert!(answered[0] >= 25 && top1[0] >= 25 && top1[1] >= 23 && top1[2] >= 9);
    assert!(top3[1] >= 24);
    assert_eq!(answered[1], 0);
    assert!(wrong_single[0] <= 1);
    assert_eq!(agreed_wrong, 0);
}
