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
        ("CCC(=O)OCC", "291550"),
        ("CC(C)C(=O)O", "291560"),
        ("CCCCCCCCCCCCCCCC(=O)O", "291570"),
        ("COC=O", "291513"),
        ("OC=O", "291511"),
        ("CC(=O)OC", "291539"),
        ("CC(=O)OCC", "291531"),
        ("[Na+].[O-]C=O", "291512"),
        ("C=CC(=O)OC", "291612"),
        ("C=C(C)C(=O)OC", "291614"),
        ("C=CC(=O)O", "291611"),
        ("C=CC(=O)OC(=O)C=C", "2916"),
        ("OC(=O)C1CCCCC1", "291620"),
        ("OC(=O)c1ccccc1", "291631"),
        ("OC(=O)Cc1ccccc1", "291634"),
        ("OC(=O)CCCCC(=O)O", "291712"),
        ("OC(=O)C1CCC(C(=O)O)CC1", "291720"),
        ("OC(=O)c1ccc(C(=O)O)cc1", "291736"),
        ("CCCCCCCCOC(=O)c1ccccc1C(=O)OCCCCCCCC", "291732"),
        ("CCCCCCCCCOC(=O)c1ccccc1C(=O)OCCCCCCCCC", "291733"),
        ("CCCCOC(=O)c1ccccc1C(=O)OCCCC", "291734"),
        ("CC(O)C(=O)O", "291811"),
        ("Oc1ccccc1C(=O)O", "291821"),
        ("CC(=O)CC(=O)O", "291830"),
        ("COCC(=O)O", "291899"),
        ("C=CC=C", "290124"),
        ("CC#C", "290129"),
        ("Cc1ccccc1", "290230"),
        ("OCC(O)CO", "290545"),
        ("OCCCO", "290539"),
        ("C=CCO", "290529"),
        ("CCCCO", "290513"),
        ("CCCCCCCCO", "290516"),
        ("OC1CCCCC1", "290612"),
        ("OCc1ccccc1", "290621"),
        ("Cc1ccc(O)cc1", "290712"),
        ("CCOOCC", "290960"),
        ("c1ccc(Oc2ccccc2)cc1", "290930"),
        ("C1CCC(OC2CCCCC2)CC1", "290920"),
        ("COc1ccc(O)cc1", "290950"),
        ("CCC1OC1", "291090"),
        ("CCCC=O", "291219"),
        ("O=CC1CCCCC1", "291229"),
        ("O=Cc1ccc(O)cc1", "291249"),
        ("O=C1C=CC(=O)C=C1", "291469"),
        ("CC(=O)CC(C)=O", "291419"),
        ("CC(=O)c1ccccc1", "291439"),
        ("CC(=O)CCl", "291479"),
        ("CC(=O)CO", "291440"),
        ("NCCN", "292121"),
        ("NC1CCCCC1", "292130"),
        ("CCNCC", "292119"),
        ("C[N+](C)(C)C.[Cl-]", "292390"),
        ("CCCC(N)=O", "292419"),
        ("CCC#N", "292690"),
        ("SC(=S)N(C)C", "293020"),
        ("CN(C)C(=S)SSC(=S)N(C)C", "293030"),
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
