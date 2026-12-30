//! Structures the namer cannot name, and broken SMILES, are errors.

use chemilva_resolver::parser::smiles_parser::parse_smiles;
use chemilva_resolver::smiles_to_iupac;

#[test]
fn unsupported_structures_are_not_given_another_compounds_name() {
    for smiles in [
        "COC",         // dimethyl ether, was "methan-1-ol"
        "CCOCC",       // diethyl ether
        "CC(=O)OC",    // methyl acetate, was "ethanoic acid"
        "CNC",         // dimethylamine
        "CSC",         // dimethyl sulfide
        "CS(=O)(=O)C", // dimethyl sulfone, was "methane-1-thiol"
        "CN=C",        // imine
        "CC=S",        // thial
        "CCOO",        // hydroperoxide
        "OC(C)C(=O)O", // lactic acid, was "propanoic acid"
        "NCC(=O)O",    // glycine, was "ethanoic acid"
        "CC(=O)CO",    // hydroxyacetone
        "CC(=O)Cl",    // acetyl chloride, was "1-chloro-ethanal"
    ] {
        assert!(smiles_to_iupac(smiles).is_err(), "{smiles}");
    }
}

#[test]
fn supported_structures_are_still_named() {
    for (smiles, name) in [
        ("CCO", "ethan-1-ol"),
        ("CC(=O)O", "ethanoic acid"),
        ("OC(=O)C", "ethanoic acid"),
        ("CC(=O)N", "ethanamide"),
        ("C=C", "eth-1-ene"),
    ] {
        assert_eq!(smiles_to_iupac(smiles).unwrap(), name, "{smiles}");
    }
}

#[test]
fn broken_smiles_is_rejected_without_panicking() {
    for smiles in [
        "C1CC1)O", "CC)C", "CC(C", "(CC", "C=", "=C", "C==C", "C(=)C", "C=(O)C",
    ] {
        assert!(parse_smiles(smiles).is_err(), "{smiles}");
    }
}
