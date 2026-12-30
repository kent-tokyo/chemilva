//! Names, SMILES syntax and the `chem` binary.
use std::process::Command;

use chemilva_resolver::parser::smiles_parser::parse_smiles;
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
        ("[2H]O[2H]", "no carbon atoms"),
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
