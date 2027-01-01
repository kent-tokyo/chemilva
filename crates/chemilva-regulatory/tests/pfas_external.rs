//! PFAS definitions against a list compiled by others: the structures of the
//! OECD's 2018 PFAS list (NORMAN-SLE S25, CC BY 4.0; see the fixture header).
//!
//! The list was selected for perfluoroalkyl chains, before the 2021 definition
//! was written. It has positives only, so this measures misses and says nothing
//! about wrong matches.
#![cfg(feature = "structure")]
use chemilva_regulatory::{PfasOutcome, pfas_screen};

#[test]
fn oecd_2018_list() {
    let list = include_str!("fixtures/pfas-oecd-2018.tsv");
    // [matched, not matched, undetermined] for each definition.
    let mut count = [[0usize; 3]; 2];
    for line in list.lines().filter(|l| !l.starts_with('#')) {
        let (id, smiles) = line.split_once('\t').unwrap();
        let report = pfas_screen(Some(smiles)).unwrap();
        for (n, definition) in report.definitions.iter().enumerate() {
            count[n][match definition.outcome {
                PfasOutcome::Matched => 0,
                PfasOutcome::NotMatched => 1,
                PfasOutcome::Undetermined => 2,
            }] += 1;
        }
        if report.definitions[0].outcome != PfasOutcome::Matched {
            println!("{id}\t{:?}\t{smiles}", report.definitions[0].outcome);
        }
    }
    println!("OECD 2021 {:?}, TSCA {:?}", count[0], count[1]);
    // Measured 2027-01-01. The two OECD misses, perfluorobutadiene and
    // octafluoronaphthalene, have no saturated CF2 or CF3, so the definition's
    // words leave them out. The seven undetermined are Markush or polymer
    // structures (`*`) and one chromium complex the SMILES reader rejects.
    assert_eq!(count[0], [3706, 2, 7]);
    assert_eq!(count[1], [3689, 19, 7]);
}
