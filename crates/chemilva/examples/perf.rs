//! Fixed workloads for the performance regression check
//! (`scripts/checks/check_performance.py`). It uses only the JSON entry
//! points, so the same file also builds against an older revision.
use std::hint::black_box;
use std::time::{Duration, Instant};

use chemilva::classify::{RuleBook, classify_explained_json, classify_json};

/// Ten ingredients of 10 % each, or a range around it.
fn mixture(range: bool) -> String {
    let (min, max) = if range { (5, 15) } else { (10, 10) };
    let components: Vec<String> = (0..10)
        .map(|i| {
            let skin = match i {
                0 => "Category 1A",
                1 => "Category 2",
                _ => "Not classified",
            };
            let ate = 100 * (i + 1);
            format!(
                r#"{{"id":"c{i}","concentration":{{"min":"{min}","max":"{max}"}},"basis":"mass_percent","classifications":{{"skin_corrosion_irritation":"{skin}"}},"ate":{{"oral":{ate}}}}}"#
            )
        })
        .collect();
    format!(
        r#"{{"id":"perf","complete":true,"components":[{}]}}"#,
        components.join(",")
    )
}

/// A short SDS as text: section 3 with twenty rows.
fn sds_text() -> String {
    let mut text = String::from("SECTION 3: Composition/information on ingredients\n");
    for _ in 0..10 {
        text.push_str("Methanol 67-56-1 10 - 20 %\nToluene 108-88-3 < 5 %\n");
    }
    text.push_str("SECTION 4: First aid measures\n");
    format!(r#"{{"text":{}}}"#, quote(&text))
}

fn quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
    )
}

/// Nanoseconds per call: the fastest of several batches, because other load on
/// the machine only ever adds time.
fn time(mut work: impl FnMut()) -> u128 {
    // One batch takes about 20 ms.
    let start = Instant::now();
    work();
    let once = start.elapsed().max(Duration::from_nanos(100));
    let calls = (Duration::from_millis(20).as_nanos() / once.as_nanos()).max(1);
    (0..10)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..calls {
                work();
            }
            start.elapsed().as_nanos() / calls
        })
        .min()
        .unwrap()
}

fn main() {
    let fixed = mixture(false);
    let ranged = mixture(true);
    let sds = sds_text();
    let report = |name: &str, ns: u128| println!("{name} {ns}");
    report(
        "classify_10",
        time(|| {
            black_box(classify_json(black_box(&fixed), RuleBook::Jis).unwrap());
        }),
    );
    report(
        "classify_10_ranges",
        time(|| {
            black_box(classify_json(black_box(&ranged), RuleBook::Clp).unwrap());
        }),
    );
    report(
        "classify_explained_10_ranges",
        time(|| {
            black_box(classify_explained_json(black_box(&ranged), RuleBook::Clp).unwrap());
        }),
    );
    report(
        "sds_extract_20_rows",
        time(|| {
            black_box(chemilva::sds::extract_json(black_box(&sds), None).unwrap());
        }),
    );
    report(
        "pfas_screen_pfoa",
        time(|| {
            black_box(
                chemilva::regulatory::pfas_screen_json(black_box(
                    "OC(=O)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(F)(F)F",
                ))
                .unwrap(),
            );
        }),
    );
}
