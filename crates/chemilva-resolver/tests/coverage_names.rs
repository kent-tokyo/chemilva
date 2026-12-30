//! Substituents, locant errors, normalisation and SMILES syntax errors.
use chemilva_resolver::parser::formula::molecular_formula;
use chemilva_resolver::parser::parse_iupac;
use chemilva_resolver::parser::smiles_parser::parse_smiles;
use chemilva_resolver::{normalize, smiles_to_iupac};

fn formula(name: &str) -> String {
    molecular_formula(&parse_iupac(name).unwrap_or_else(|e| panic!("{name}: {e}")))
}

#[test]
fn every_substituent_adds_its_atoms() {
    // Methane carbon chains of three carbons with one substituent on C-2.
    for (name, expected) in [
        ("2-bromo-propane", "C3H7Br"),
        ("2-fluoro-propane", "C3H7F"),
        ("2-iodo-propane", "C3H7I"),
        ("2-hydroxy-propane", "C3H8O"),
        ("2-amino-propane", "C3H9N"),
        ("2-mercapto-propane", "C3H8S"),
        ("2-cyano-propane", "C4H7N"),
        ("2-acetyl-propane", "C5H10O"),
        ("2-formyl-propane", "C4H8O"),
        ("2-oxo-propane", "C3H6O"),
        ("3-ethyl-pentane", "C7H16"),
        ("4-propyl-heptane", "C10H22"),
        ("4-isopropyl-heptane", "C10H22"),
        ("4-butyl-heptane", "C11H24"),
        ("4-sec-butyl-heptane", "C11H24"),
        ("4-isobutyl-heptane", "C11H24"),
        ("4-tert-butyl-heptane", "C11H24"),
        ("5-pentyl-nonane", "C14H30"),
        ("5-hexyl-nonane", "C15H32"),
    ] {
        assert_eq!(formula(name), expected, "{name}");
    }
}

#[test]
fn suffix_defaults() {
    for (name, expected) in [
        ("butanedioic acid", "C4H6O4"),
        ("propanamide", "C3H7NO"),
        ("propan-2-amine", "C3H9N"),
        ("butanedione", "C4H6O2"),
    ] {
        assert_eq!(formula(name), expected, "{name}");
    }
}

#[test]
fn locants_outside_the_chain_are_errors() {
    for name in [
        "5-chloro-propane",
        "but-4-ene",
        "but-4-yne",
        "propan-9-ol",
        "propan-9-one",
        "propanedioic acid-9",
        "propan-9-amide",
    ] {
        assert!(parse_iupac(name).is_err(), "{name}");
    }
}

#[test]
fn greek_letters_are_spelled_out() {
    let cases = [
        ('α', "alpha"),
        ('β', "beta"),
        ('γ', "gamma"),
        ('δ', "delta"),
        ('ε', "epsilon"),
        ('ζ', "zeta"),
        ('η', "eta"),
        ('θ', "theta"),
        ('κ', "kappa"),
        ('λ', "lambda"),
        ('μ', "mu"),
        ('ν', "nu"),
        ('ξ', "xi"),
        ('π', "pi"),
        ('σ', "sigma"),
        ('τ', "tau"),
        ('φ', "phi"),
        ('χ', "chi"),
        ('ψ', "psi"),
        ('ω', "omega"),
    ];
    for (letter, name) in cases {
        assert_eq!(normalize(&letter.to_string()), name);
    }
}

#[test]
fn smiles_syntax_errors() {
    for (smiles, expected) in [
        ("=C", "no preceding atom"),
        ("C==C", "no preceding atom"),
        ("C=(C)", "bond before '('"),
        ("C(C=)", "bond before ')'"),
        ("(C)", "'(' with no preceding atom"),
        ("1CC1", "ring closure with no current atom"),
        ("C=", "bond with no following atom"),
        ("[*]", "unsupported element in brackets"),
        ("C[Si]", "unsupported element in brackets"),
    ] {
        let error = parse_smiles(smiles).unwrap_err().to_string();
        assert!(error.contains(expected), "{smiles}: {error}");
    }
    assert_eq!(molecular_formula(&parse_smiles("[O]").unwrap()), "H2O");
}

#[test]
fn branched_structures_are_refused() {
    let error = smiles_to_iupac("CCCCCCC(CCCCC)CCCCCC")
        .unwrap_err()
        .to_string();
    assert!(error.contains("branched"), "{error}");
}

#[test]
fn phosphorus_carries_three_hydrogens() {
    assert_eq!(molecular_formula(&parse_smiles("P").unwrap()), "H3P");
    assert_eq!(molecular_formula(&parse_smiles("CP").unwrap()), "CH5P");
    let error = smiles_to_iupac("CP").unwrap_err().to_string();
    assert!(error.contains("functional group"), "{error}");
}
