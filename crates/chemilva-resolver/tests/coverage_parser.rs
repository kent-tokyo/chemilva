//! Names, SMILES syntax and the `chem` binary.
use chemilva_resolver::parser::formula::molecular_formula;
use chemilva_resolver::parser::parse_iupac;
use chemilva_resolver::parser::smiles_parser::parse_smiles;
use std::process::Command;

use chemilva_resolver::{resolve, smiles_to_iupac};

#[test]
fn straight_chains_are_named() {
    for (smiles, name) in [
        ("C", "methane"),
        ("CCCCCCCCCCCC", "dodecane"),
        ("C#CC", "prop-1-yne"),
        ("CC#N", "ethanenitrile"),
        ("C=O", "methanal"),
        ("CCC(=O)CC", "pentan-3-one"),
        ("CCS", "ethane-1-thiol"),
        ("CCCl", "1-chloro-ethane"),
        ("FC(F)F", "1,1,1-trifluoro-methane"),
        ("BrCCBr", "1,2-dibromo-ethane"),
        ("CI", "1-iodo-methane"),
        ("CC(N)=O", "ethanamide"),
    ] {
        assert_eq!(smiles_to_iupac(smiles).unwrap(), name, "{smiles}");
    }
}

#[test]
fn unsupported_syntax_names_what_is_wrong() {
    for (smiles, expected) in [
        ("", "empty molecule"),
        ("[H]O[H]", "no carbon atoms"),
        ("C1CCCCC1", "cyclic"),
        ("C%10CC%10", "cyclic"),
        ("CC(C)C", "branched"),
        ("CCOC(=O)C", "functional group"),
        ("c1ccccc1", "aromatic"),
        ("F/C=C/F", "stereochemistry"),
        ("CCO.O", "disconnected"),
        ("*C", "unexpected character"),
        ("C$C", "unexpected character"),
        ("[Fe]", "unsupported element in brackets"),
        ("[CH3:1]C", "in bracket atom"),
        ("[C", "unclosed '['"),
        ("C(", "unclosed '('"),
        ("C)", "unmatched ')'"),
        ("C1CC", "unclosed ring"),
        ("%1", "two digits"),
        ("C%", "digit after %"),
        ("C%ab", "non-digit"),
        ("B", "bare 'B'"),
    ] {
        let error = smiles_to_iupac(smiles).unwrap_err().to_string();
        assert!(error.contains(expected), "{smiles}: {error}");
    }
    assert!(parse_smiles("C C").is_ok());
}

#[test]
fn names_resolve_to_structures() {
    for (name, smiles) in [
        ("2-methylpropane", "CC(C)C"),
        ("2,2-dimethylpropane", "CC(C)(C)C"),
        ("3-ethyl-2-methylpentane", "CC(C)C(CC)CC"),
        ("cyclohexanol", "OC1CCCCC1"),
        ("but-3-en-2-one", "CC(=O)C=C"),
        ("hexane-1,6-diol", "C(CCCCCO)O"),
        ("trichloromethane", "C(Cl)(Cl)Cl"),
    ] {
        assert_eq!(resolve(name).unwrap().smiles, smiles, "{name}");
    }
    for name in ["", "4-nitrophenol", "N-methylethanamine", "nonsense-xyz"] {
        assert!(resolve(name).is_err(), "{name}");
    }
}

fn chem(args: &[&str]) -> (Option<i32>, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_chem"))
        .args(args)
        .output()
        .unwrap();
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn the_chem_binary_prints_json_or_smiles() {
    let (code, out, _) = chem(&["resolve", "propan-2-ol"]);
    assert_eq!(code, Some(0));
    assert!(out.contains("\"smiles\""), "{out}");
    for flag in ["--smiles", "-s"] {
        assert_eq!(chem(&["resolve", flag, "propan-2-ol"]).1, "CC(C)O\n");
    }
    let (code, _, err) = chem(&["resolve", "nonsense-xyz"]);
    assert_eq!(code, Some(1));
    assert!(err.starts_with("Error:"), "{err}");
    let (code, _, err) = chem(&[]);
    assert_eq!(code, Some(1));
    assert!(err.contains("Usage:"), "{err}");
}

#[test]
fn the_scanner_consumes_only_what_matches() {
    use chemilva_resolver::parser::scanner::Scanner;
    let mut scanner = Scanner::new("di12ol");
    assert_eq!(scanner.peek_char(), Some('d'));
    assert!(!scanner.eat_str("tri"));
    assert_eq!(scanner.byte_pos(), 0);
    assert!(scanner.eat_str("di"));
    assert_eq!(scanner.byte_pos(), 2);
    assert_eq!(scanner.eat_digits(), "12");
    assert!(!scanner.is_empty());
    assert_eq!(scanner.eat_while(|c| c.is_alphabetic()), "ol");
    assert!(scanner.is_empty());
    assert_eq!(scanner.peek_char(), None);
}

#[test]
fn every_element_has_a_weight_and_can_be_written_in_brackets() {
    use chemilva_resolver::parser::formula::molecular_weight;
    for (smiles, weight) in [
        ("[H][H]", 2.016),
        ("FF", 37.996),
        ("BrBr", 159.808),
        ("II", 253.808),
        ("ClCl", 70.90),
        ("[P]([H])([H])[H]", 33.998),
        ("[S]([H])[H]", 34.076),
        ("[F][H]", 20.006),
        ("[Br][H]", 80.912),
        ("[I][H]", 127.912),
        ("[N]#[N]", 28.014),
        ("[C](=O)=O", 44.009),
    ] {
        let graph = parse_smiles(smiles).unwrap_or_else(|e| panic!("{smiles}: {e}"));
        let got = molecular_weight(&graph);
        assert!((got - weight).abs() < 1e-3, "{smiles}: {got}");
    }
    for smiles in ["[Xx]", "Xx", "=C", "C%1", "C%", "C%aa", "[C"] {
        assert!(parse_smiles(smiles).is_err(), "{smiles}");
    }
    // A bond order stated at either end of a ring closure is kept.
    for smiles in ["C=1CCCCC1", "C1CCCCC=1"] {
        let graph = parse_smiles(smiles).unwrap();
        assert_eq!(molecular_formula(&graph), "C6H10", "{smiles}");
    }
}

/// Endings without locants take the usual positions.
#[test]
fn endings_without_locants_take_default_positions() {
    for (name, formula_) in [
        ("propanediol", "C3H8O2"),
        ("butanediene", "C4H6"),
        ("butanediyne", "C4H2"),
        ("propanetriol", "C3H8O3"),
        ("pentanedione", "C5H8O2"),
        ("ethanone", "C2H4O"),
        ("butanedial", "C4H6O2"),
        ("butanedioic acid", "C4H6O4"),
        ("butanedinitrile", "C4H4N2"),
        ("butanediamide", "C4H8N2O2"),
        ("butanamine", "C4H11N"),
        ("butanethiol", "C4H10S"),
    ] {
        let graph = parse_iupac(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(molecular_formula(&graph), formula_, "{name}");
    }
}
