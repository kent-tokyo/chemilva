//! Headings and subheadings read from a SMILES alone.
#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, Product, Status, Table};

#[test]
fn structures_take_their_line() {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let cases = [
        // Derivatives of phenols, aldehydes and acetals.
        ("Oc1ccc(Cl)cc1", "290819"),
        ("Oc1ccc([N+](=O)[O-])cc1", "290899"),
        ("O=Cc1ccc(Cl)cc1", "291300"),
        ("CC(OC)OC", "291100"),
        // Acids, their salts, esters and anhydrides.
        ("CC(=O)Oc1ccccc1C(=O)O", "291822"),
        ("C1=CC=CC=C1", "290220"),
        ("CC(=O)[O-].[Na+]", "291529"),
        ("CC(=O)Cl", "291590"),
        ("CCCCCC(=O)O", "291590"),
        ("CC(=O)OC(C)=O", "291524"),
        ("CCOCC", "290911"),
        ("COCCO", "290944"),
        ("CCCCOCCO", "290943"),
        ("OCCOCCOCCO", "290949"),
        ("CCCCCC", "290110"),
        ("NCC(=O)O", "292249"),
        ("NCCC(O)=O", "292249"),
        ("CN", "292111"),
        ("Cl.CCN", "292119"),
        ("c1ccncc1", "293331"),
        ("CSC", "293090"),
        ("CS(C)=O", "293090"),
        ("CC(=O)Nc1ccc(O)cc1", "292429"),
        ("O=C=Nc1ccccc1", "2929"),
        ("CP(=O)(O)O", "293144"),
        ("NS(=O)(=O)c1ccccc1", "2935"),
        ("C1COCCO1", "2932"),
        ("CC(F)F", "290343"),
        ("Clc1ccccc1", "290391"),
        ("CCCCCCO", "290519"),
        ("C[Si](C)(C)C", "2931"),
    ];
    let mut wrong = Vec::new();
    for (smiles, expected) in cases {
        let product: Product = serde_json::from_value(serde_json::json!({
            "smiles": smiles, "composition": {"kind": "substance"},
            "direction": "import", "as_of": "2026-12-28"
        }))
        .unwrap();
        let result = estimator.suggest(&product).unwrap();
        let codes: Vec<_> = result
            .candidates
            .iter()
            .map(|c| c.code.to_string())
            .collect();
        if codes != [expected] {
            wrong.push(format!("{smiles}: expected {expected}, got {codes:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// Goods the structure alone must not place.
#[test]
fn unsettled_structures_stay_unanswered() {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    for smiles in [
        "OCC1OC(O)C(O)C(O)C1O",
        "OCC(O)C(O)C(O)C(O)C=O",
        "CC12CCC3C(CCC4=CC(=O)CCC34C)C1CCC2O",
        "[Na+].[Cl-]",
        "CCO.CC(C)=O",
    ] {
        let product: Product = serde_json::from_value(serde_json::json!({
            "smiles": smiles, "composition": {"kind": "substance"},
            "direction": "import", "as_of": "2026-12-28"
        }))
        .unwrap();
        let result = estimator.suggest(&product).unwrap();
        assert_eq!(result.status, Status::Unknown, "{smiles}");
    }
}
