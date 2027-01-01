#![cfg(feature = "structure")]
use chemilva_regulatory::{PfasOutcome, pfas_screen};

/// (name, SMILES, OECD, TSCA)
const CASES: &[(&str, &str, bool, bool)] = &[
    ("TFA", "OC(=O)C(F)(F)F", true, false),
    (
        "PFOA",
        "OC(=O)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(F)(F)C(F)(F)F",
        true,
        true,
    ),
    ("difluoromethane", "FCF", false, false),
    ("CF2H end", "CC(F)F", false, false),
    ("CF2Cl end", "CC(F)(F)Cl", false, false),
    ("CF3I", "FC(F)(F)I", false, false),
    ("trifluorotoluene", "FC(F)(F)c1ccccc1", true, false),
    ("fluorobenzene ring", "Fc1c(F)c(F)c(F)c(F)c1F", false, false),
    ("1,1,1,2-tetrafluoroethane", "FCC(F)(F)F", true, true),
    ("perfluoro ether", "CC(F)(F)OC(F)(F)C", true, true),
    ("ether with H", "FC(F)(F)OC", true, false),
    (
        "hexafluoroisobutylene skeleton",
        "CC(C)(C(F)(F)F)C(F)(F)F",
        true,
        true,
    ),
    ("tetrafluoroethylene", "FC(F)=C(F)F", false, false),
    ("ethanol", "CCO", false, false),
];

#[test]
fn definitions_differ_where_their_words_do() {
    for &(name, smiles, oecd, tsca) in CASES {
        let report = pfas_screen(Some(smiles)).unwrap();
        let got: Vec<bool> = report
            .definitions
            .iter()
            .map(|d| d.outcome == PfasOutcome::Matched)
            .collect();
        assert_eq!(got, [oecd, tsca], "{name}: {report:?}");
    }
}

#[test]
fn unknown_structures_are_undetermined() {
    for smiles in [None, Some(""), Some("not a smiles ("), Some("*CC(F)(F)*")] {
        let report = pfas_screen(smiles).unwrap();
        assert!(report.reason.is_some());
        assert!(
            report
                .definitions
                .iter()
                .all(|d| d.outcome == PfasOutcome::Undetermined)
        );
    }
}
