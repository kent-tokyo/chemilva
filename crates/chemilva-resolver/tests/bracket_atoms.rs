//! SMILES bracket atoms state their own hydrogens and charge.

use chemilva_resolver::parser::formula::{molecular_formula, molecular_weight};
use chemilva_resolver::parser::smiles::to_smiles;
use chemilva_resolver::parser::smiles_parser::parse_smiles;
use chemilva_resolver::smiles_to_iupac;

#[test]
fn hydrogens_and_charge_are_read_and_written_back() {
    for (smiles, formula, written) in [
        ("[OH2]", "H2O", "O"),
        ("[NH3]", "H3N", "N"),
        ("[CH3][CH2][OH]", "C2H6O", "CCO"),
        ("[NH4+]", "H4N+", "[NH4+]"),
        ("[OH3+]", "H3O+", "[OH3+]"),
        ("[OH-]", "HO-", "[OH-]"),
        ("[H+]", "H+", "[H+]"),
        ("[H][H]", "H2", "[H][H]"),
        ("[Cl-]", "Cl-", "[Cl-]"),
        ("[ClH]", "HCl", "Cl"),
        ("[O-2]", "O-2", "[O-2]"),
        ("[O--]", "O-2", "[O-2]"),
        ("[NH5++]", "H5N+2", "[NH5+2]"),
        ("[O]", "O", "[O]"),
        ("[CH3]", "CH3", "[CH3]"),
        ("C[NH3+]", "CH6N+", "C[NH3+]"),
        ("C[N+](C)(C)C", "C4H12N+", "C[N+](C)(C)C"),
        ("CC(=O)[O-]", "C2H3O2-", "CC(=O)[O-]"),
        ("[O-]S(=O)(=O)[O-]", "O4S-2", "[O-]S(=O)(=O)[O-]"),
        // The charges of a nitro group cancel.
        ("C[N+](=O)[O-]", "CH3NO2", "C[N+](=O)[O-]"),
        ("C1CC[NH2+]C1", "C4H10N+", "C1[NH2+]CCC1"),
    ] {
        let graph = parse_smiles(smiles).unwrap_or_else(|e| panic!("{smiles}: {e}"));
        assert_eq!(molecular_formula(&graph), formula, "{smiles}");
        let output = to_smiles(&graph);
        assert_eq!(output, written, "{smiles}");
        // The InChI library reads both strings on its own.
        #[cfg(feature = "inchi")]
        assert_eq!(
            chemilva_resolver::smiles_to_inchi(smiles).ok(),
            chemilva_resolver::smiles_to_inchi(&output).ok(),
            "{smiles} -> {output}"
        );
    }
    let ammonium = parse_smiles("[NH4+]").unwrap();
    assert!((molecular_weight(&ammonium) - 18.039).abs() < 1e-9);
}

#[test]
fn neutral_bracket_atoms_are_named() {
    assert_eq!(smiles_to_iupac("[CH4]").unwrap(), "methane");
    assert_eq!(smiles_to_iupac("[CH3][CH2][OH]").unwrap(), "ethan-1-ol");
}

#[test]
fn ions_and_radicals_are_not_named_as_the_neutral_compound() {
    for smiles in ["CC(=O)[O-]", "C[NH3+]", "[CH3]", "C[O]"] {
        let error = smiles_to_iupac(smiles).unwrap_err().to_string();
        assert!(error.contains("charges and radicals"), "{smiles}: {error}");
    }
}

#[test]
fn unsupported_bracket_syntax_names_what_is_wrong() {
    for (smiles, expected) in [
        ("[13CH4]", "isotopes"),
        ("[2H]O[2H]", "isotopes"),
        ("C[C@H](O)F", "stereochemistry"),
        ("[nH]", "aromatic"),
        ("[Na+]", "unsupported element in brackets"),
        ("[]", "unsupported element in brackets"),
        ("[é]", "unsupported element in brackets"),
        ("[HH]", "unexpected char 'H'"),
        ("[+N]", "unsupported element in brackets"),
        ("[N+H4]", "unexpected char 'H'"),
        ("[N+-]", "unexpected char '-'"),
        ("[CH3é]", "unexpected char 'é'"),
        ("[NH4+", "unclosed '['"),
    ] {
        let error = parse_smiles(smiles).unwrap_err().to_string();
        assert!(error.contains(expected), "{smiles}: {error}");
    }
}
