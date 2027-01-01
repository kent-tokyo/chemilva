//! Fixed workloads for the performance regression check
//! (`scripts/checks/check_performance.py`). It uses only the JSON entry
//! points, so the same file also builds against an older revision.
use std::hint::black_box;
use std::process::Command;
use std::time::{Duration, Instant};

use chemilva::classify::{RuleBook, classify_explained_json, classify_json};
use chemilva::hs::{Composition, Direction, Estimator, Product, Table};
use chemilva::regulatory::registry::{Law, Registry};
use chemilva::regulatory::{Catalog, Identifier, suggest_names};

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

/// Loading a bundled table happens once per process, so each is timed in
/// processes of its own.
const COLD: [(&str, fn()); 12] = [
    ("cold_prtr_lookup", || {
        black_box(Catalog::japan().unwrap());
    }),
    ("cold_registry", || {
        black_box(Registry::japan().unwrap());
    }),
    ("cold_suggest_names", || {
        black_box(suggest_names("benzene", 10).unwrap());
    }),
    ("cold_ghs_statement", || {
        black_box(chemilva::ghs::statement("H225", "en").unwrap());
    }),
    ("cold_prtr_cas_lookup", || {
        black_box(
            Catalog::japan()
                .unwrap()
                .lookup(&Identifier::Cas("71-43-2".into()), "JP", &day())
                .unwrap(),
        );
    }),
    ("cold_registry_cas_lookup", || {
        black_box(
            Registry::japan()
                .unwrap()
                .lookup(&Identifier::Cas("71-43-2".into()), Law::JpIshl, &day())
                .unwrap(),
        );
    }),
    ("cold_registry_name_lookup", || {
        black_box(
            Registry::japan()
                .unwrap()
                .lookup(&Identifier::Name("ベンゼン".into()), Law::JpIshl, &day())
                .unwrap(),
        );
    }),
    ("cold_prtr_rules", || {
        black_box(chemilva::regulatory::mixture::RuleSet::japan_prtr().unwrap());
    }),
    ("cold_hs_table", || {
        black_box(Table::japan(Direction::Import).unwrap());
    }),
    ("cold_jp_air_lookup", || {
        black_box(chemilva::transport::jp_air::answer_json(JP_AIR).unwrap());
    }),
    ("cold_us49_lookup", || {
        black_box(chemilva::transport::us49::answer_json(US49).unwrap());
    }),
    ("cold_jp_ship_lookup", || {
        black_box(chemilva::transport::jp_ship::answer_json(JP_SHIP).unwrap());
    }),
];

fn day() -> chemilva::core::Date {
    "2027-01-01".parse().unwrap()
}

fn cold(name: &str) -> u128 {
    let program = std::env::current_exe().unwrap();
    (0..8)
        .map(|_| {
            let out = Command::new(&program).arg(name).output().unwrap();
            String::from_utf8(out.stdout)
                .unwrap()
                .trim()
                .parse::<u128>()
                .unwrap()
        })
        .min()
        .unwrap()
}

const US49: &str = include_str!("../../../tests/chemilva/inputs/synthetic-us49.json");
const JP_SHIP: &str = include_str!("../../../tests/chemilva/inputs/synthetic-jp-ship.json");
const JP_AIR: &str = include_str!("../../../tests/chemilva/inputs/synthetic-jp-air.json");
const SDS: &str = include_str!("../../../tests/chemilva/inputs/synthetic-sds.json");
const MHLW: &str = include_str!("../../../tests/chemilva/mhlw/docs/populated.json");

fn main() {
    if let Some(name) = std::env::args().nth(1) {
        let (_, work) = COLD.iter().find(|(n, _)| *n == name).unwrap();
        let start = Instant::now();
        work();
        println!("{}", start.elapsed().as_nanos());
        return;
    }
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
    let day: chemilva::core::Date = "2027-01-01".parse().unwrap();
    let benzene = Identifier::Cas("71-43-2".into());
    let registry = Registry::japan().unwrap();
    report(
        "registry_lookup",
        time(|| {
            black_box(registry.lookup(&benzene, Law::JpIshl, &day).unwrap());
        }),
    );
    report(
        "suggest_names",
        time(|| {
            black_box(suggest_names(black_box("benzene"), 10).unwrap());
        }),
    );
    report(
        "sds_validate",
        time(|| {
            black_box(chemilva::sds::validate_json(black_box(SDS)).unwrap());
        }),
    );
    report(
        "sds_screen",
        time(|| {
            black_box(chemilva::sds::screen_json(black_box(SDS), "2027-01-01").unwrap());
        }),
    );
    report(
        "sds_from_mhlw",
        time(|| {
            black_box(chemilva::sds::from_mhlw_json(black_box(MHLW), None).unwrap());
        }),
    );
    report(
        "sds_check_statements",
        time(|| {
            black_box(chemilva::sds::check_statement_texts(black_box(MHLW), "ja").unwrap());
        }),
    );
    report(
        "hs_table_load",
        time(|| {
            black_box(Table::japan(Direction::Import).unwrap());
        }),
    );
    let table = Table::japan(Direction::Import).unwrap();
    let benzene_code = "2902.20".parse().unwrap();
    report(
        "hs_lookup",
        time(|| {
            black_box(table.lookup(black_box(&benzene_code), &day));
        }),
    );
    report(
        "hs_search",
        time(|| {
            black_box(table.search(black_box("ベンゼン"), &day, 10).unwrap());
        }),
    );
    // What the JavaScript binding does for every product.
    let product = Product {
        name: Some("acetone".into()),
        cas: Some("67-64-1".into()),
        smiles: None,
        composition: Some(Composition::Substance),
        intended_use: None,
        preparation_function: None,
        direction: Direction::Import,
        as_of: day.clone(),
    };
    report(
        "hs_suggest",
        time(|| {
            let estimator = Estimator::new(table.clone()).unwrap();
            black_box(estimator.suggest(black_box(&product)).unwrap());
        }),
    );
    report(
        "us49_lookup",
        time(|| {
            black_box(chemilva::transport::us49::answer_json(black_box(US49)).unwrap());
        }),
    );
    for (name, _) in COLD {
        report(name, cold(name));
    }
}
