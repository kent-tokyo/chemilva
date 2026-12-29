//! InChI and InChIKey match the published standard values.
#![cfg(feature = "inchi")]

use chemilva_resolver::{resolve, smiles_to_inchi, smiles_to_inchikey};

#[test]
fn resolved_names_have_the_standard_inchi_and_key() {
    for (name, inchi, key) in [
        (
            "methane",
            "InChI=1S/CH4/h1H4",
            "VNWKTOKETHGBQD-UHFFFAOYSA-N",
        ),
        (
            "ethanol",
            "InChI=1S/C2H6O/c1-2-3/h3H,2H2,1H3",
            "LFQSCWFLJHTTHZ-UHFFFAOYSA-N",
        ),
        // Mobile hydrogen
        (
            "acetic acid",
            "InChI=1S/C2H4O2/c1-2(3)4/h1H3,(H,3,4)",
            "QTBSBXVTEAMEQO-UHFFFAOYSA-N",
        ),
        (
            "propan-2-one",
            "InChI=1S/C3H6O/c1-3(2)4/h1-2H3",
            "CSCPPACGZOOCGX-UHFFFAOYSA-N",
        ),
        // Stored in the dictionary as SMILES
        ("water", "InChI=1S/H2O/h1H2", "XLYOFNOQVPJJNP-UHFFFAOYSA-N"),
        (
            "ベンゼン",
            "InChI=1S/C6H6/c1-2-4-6-5-3-1/h1-6H",
            "UHOVQNZJYSORNB-UHFFFAOYSA-N",
        ),
        (
            "aspirin",
            "InChI=1S/C9H8O4/c1-6(10)13-8-5-3-2-4-7(8)9(11)12/h2-5H,1H3,(H,11,12)",
            "BSYNRYMUTXBXSQ-UHFFFAOYSA-N",
        ),
        (
            "caffeine",
            "InChI=1S/C8H10N4O2/c1-10-4-9-6-5(10)7(13)12(3)8(14)11(6)2/h4H,1-3H3",
            "RYYVLZVUVIJVGH-UHFFFAOYSA-N",
        ),
    ] {
        let r = resolve(name).unwrap();
        assert_eq!(r.inchi.as_deref(), Some(inchi), "{name}");
        assert_eq!(r.inchi_key.as_deref(), Some(key), "{name}");
    }
}

#[test]
fn spelling_of_the_smiles_does_not_change_the_key() {
    for (a, b) in [
        ("CCO", "OCC"),
        ("CC(=O)O", "OC(C)=O"),
        ("c1ccccc1", "C1=CC=CC=C1"),
    ] {
        assert_eq!(
            smiles_to_inchikey(a).unwrap(),
            smiles_to_inchikey(b).unwrap(),
            "{a} {b}"
        );
    }
}

#[test]
fn stereochemistry_is_kept() {
    // L- and D-alanine
    assert_eq!(
        smiles_to_inchikey("C[C@H](N)C(=O)O").unwrap(),
        "QNAYBMKLOCPYGJ-REOHCLBHSA-N"
    );
    assert_eq!(
        smiles_to_inchikey("C[C@@H](N)C(=O)O").unwrap(),
        "QNAYBMKLOCPYGJ-UWTATZPHSA-N"
    );
}

#[test]
fn broken_smiles_is_an_error() {
    for smiles in ["", "C1CC", "CC(C", "CC)C", "C=", "Xx", "C\0C"] {
        assert!(smiles_to_inchi(smiles).is_err(), "{smiles:?}");
        assert!(smiles_to_inchikey(smiles).is_err(), "{smiles:?}");
    }
}
