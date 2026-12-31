//! Headings and subheadings read from a SMILES alone.
#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, Product, Status, Table};

fn assert_lines(cases: &[(&str, &str)]) {
    let estimator = Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap();
    let mut wrong = Vec::new();
    for &(smiles, expected) in cases {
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

#[test]
fn structures_take_their_line() {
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
    assert_lines(&cases);
}

/// Subheading note 1 of chapter 29: a derivative leaves the line of its parent
/// compound when the series has an "other" line. Japan Customs' explanatory
/// notes to 29.15 list ethyl chloroformate, acetyl chloride and the
/// bromoacetic acids there, and those to 29.17 list diethyl oxalate as an
/// ester of oxalic acid.
#[test]
fn substituted_acids_leave_the_line_of_the_acid() {
    assert_lines(&[
        ("CCOC(=O)Cl", "291590"),            // ethyl chloroformate
        ("COC(=O)Cl", "291590"),             // methyl chloroformate
        ("CC(Cl)C(=O)O", "291590"),          // 2-chloropropionic acid
        ("CC(Cl)C(=O)OC", "291590"),         // ester
        ("CC(Cl)C(=O)[O-].[Na+]", "291590"), // dalapon-like salt
        ("CCC(=O)Cl", "291590"),             // propionyl chloride
        ("CCCC(=O)Cl", "291590"),            // butyryl chloride
        ("CC(C)(C)C(=O)Cl", "291590"),       // pivaloyl chloride
        ("CC(Br)C(=O)Br", "291590"),
        ("CCCCCCCCCCCCCCCC(=O)Cl", "291590"), // palmitoyl chloride
        ("CC(C)CCCCCCCCCCCCCCC(=O)O", "291590"), // isostearic
        ("OC(=O)CCl", "291540"),              // chloroacetic
        ("OC(=O)C(Cl)(Cl)Cl", "291540"),      // tca
        ("COC(=O)CCl", "291540"),             // methyl chloroacetate
        ("OC(=O)C(F)(F)F", "291590"),         // tfa
        ("OC(=O)CBr", "291590"),              // bromoacetic
        ("ClCC(=O)Cl", "291590"),             // chloroacetyl chloride
        ("OC(=O)C(F)(F)Cl", "291590"),        // chlorodifluoroacetic
        ("CCOC(=O)C[N+](=O)[O-]", "291590"),  // ethyl nitroacetate
        ("CC(=O)OCCCl", "291539"),            // chloroethyl acetate
        ("CCC(=O)OCCCl", "291550"),           // chloroethyl propionate
        ("C=CC(=O)OCCCl", "291612"),          // chloroethyl acrylate
        ("C=C(C)C(=O)OCC(F)(F)F", "291614"),  // trifluoroethyl methacrylate
        ("C=C(Cl)C(=O)OC", "291619"),         // methyl chloroacrylate
        ("C#CC(=O)OC", "291619"),             // methyl propiolate
        ("C=CC(=O)Cl", "291619"),             // acryloyl chloride
        ("OC(=O)c1ccccc1Cl", "291639"),       // chlorobenzoic
        ("OC(=O)c1ccc([N+](=O)[O-])cc1", "291639"), // nitrobenzoic
        ("O=C(OCCCl)c1ccccc1", "291631"),     // chloroethyl benzoate
        ("OC(=O)Cc1ccccc1Cl", "291639"),      // chlorophenylacetic
        ("O=C(Cl)Cc1ccccc1", "291639"),       // phenylacetyl chloride
        ("CCOC(=O)Cc1ccccc1", "291639"),      // ethyl phenylacetate
        ("CCOC(=O)C(=O)OCC", "291711"),       // diethyl oxalate
        ("CCCCC(CC)COC(=O)CCCCC(=O)OCC(CC)CCCC", "291712"), // DOA
        ("CCCCOC(=O)CCCCCCCCC(=O)OCCCC", "291713"), // dibutyl sebacate
        ("CCOC(=O)CC(=O)OCC", "291719"),      // diethyl malonate
        ("CCCCOC(=O)c1c(Cl)c(Cl)c(Cl)c(Cl)c1C(=O)OCCCC", "291739"), // tetrachlorophthalate
        ("CCOC(=O)c1ccccc1C(=O)O", "291734"), // monoethyl phthalate
        ("CC(=O)[O-].[Ca+2].CC(=O)[O-]", "291529"),
        ("CCC(=O)[O-].[Na+]", "291550"),
        ("CCCCCCCCC=CCCCCCCCC(=O)OCC", "291615"), // ethyl oleate
        ("CCCCCC=CCC=CCCCCCCCC(=O)OC", "291615"), // methyl linoleate
        ("CCCCCCCCCCCCCCCCCC(=O)OCCCC", "291570"), // butyl stearate
        ("CCCCCCCCCCCCCCCCCC(=O)[O-].[Na+]", "291570"), // sodium stearate
        ("CCCCC(CC)COC(=O)c1ccccc1C(=O)OCC(CC)CCCC", "291732"), // DEHP
        ("CCOC(=O)CCCCCCCC(=O)OCC", "291713"),    // diethyl azelate
        ("ClC(=O)C(=O)Cl", "291719"),             // oxalyl chloride
        ("O=C(Cl)CCCCC(=O)Cl", "291719"),         // adipoyl chloride
        ("O=C(Cl)c1ccccc1C(=O)Cl", "291739"),     // phthaloyl chloride
        ("CC/C=C/C(=O)OC", "291619"),             // methyl pentenoate
        ("CC=CC(=O)OC", "291619"),                // methyl crotonate
        ("O=C1C(Cl)=C(Cl)C(=O)C(Cl)=C1Cl", "291479"), // chloranil
        ("OCC(=O)CCl", "291479"),                 // chlorohydroxyacetone
        ("OC(=O)C(Cl)(Cl)Br", "291590"),
        ("[Na+].[O-]C(=O)CCl", "291540"),
        ("CC(=O)OCC(Cl)(Cl)Cl", "291539"),
        ("[O-]C(=O)c1ccccc1.[Na+]", "291631"),
    ]);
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
