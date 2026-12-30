//! Lines of chapter 29 read from structures, and requests that stop early.
#![cfg(feature = "structure")]
use chemilva_hs::{Direction, Estimator, Product, Status, Suggestion, Table};
use serde_json::{Value, json};

fn estimator() -> Estimator {
    Estimator::new(Table::japan(Direction::Import).unwrap()).unwrap()
}

fn suggest(e: &Estimator, mut product: Value) -> Suggestion {
    let base = json!({"direction": "import", "as_of": "2026-12-28"});
    let map = product.as_object_mut().unwrap();
    for (k, v) in base.as_object().unwrap() {
        map.entry(k.clone()).or_insert(v.clone());
    }
    let product: Product = serde_json::from_value(product).unwrap();
    e.suggest(&product).unwrap()
}

#[test]
fn structures_take_their_line() {
    let e = estimator();
    let cases = [
        // Hydrocarbons and alcohols.
        ("C=CC=C", "290124"),
        ("C1CCCCC1", "290211"),
        ("OCC(O)CO", "290545"),
        ("CC(C)O", "290512"),
        ("CCC(C)O", "290514"),
        ("CCCCCCCCO", "290516"),
        ("CCCCCCCCCCCCCCCCO", "290517"),
        ("OCCCO", "290539"),
        ("C=CCO", "290529"),
        ("OCCC(Cl)", "290559"),
        ("OC1CCCCC1", "290612"),
        ("c1ccc(CO)cc1", "290621"),
        // Phenols, peroxides and ethers.
        ("Cc1ccccc1O", "290712"),
        ("Oc1ccc2ccccc2c1", "290715"),
        ("Oc1ccccc1O", "290729"),
        ("CCOOCC", "290960"),
        ("COc1ccccc1O", "290950"),
        ("c1ccccc1Oc1ccccc1", "290930"),
        ("C1CCCCC1OC", "290920"),
        ("COC(C)C", "290919"),
        // Aldehydes and ketones.
        ("O=CC1CCCCC1", "291229"),
        ("O=C1CCCCC1", "291422"),
        ("CC(=O)c1ccccc1", "291439"),
        ("O=C1C=CC(=O)C=C1", "291469"),
        ("ClCC(C)=O", "291479"),
        ("CCC(=O)CCC", "291419"),
        // Acids, their salts and esters.
        ("CC(=O)O", "291521"),
        ("CCC(=O)O", "291550"),
        ("CCCC(=O)O", "291560"),
        ("CCCCCCCCCCCCCCCC(=O)O", "291570"),
        ("C=CC(=O)O", "291611"),
        ("C=C(C)C(=O)O", "291613"),
        ("C=C(C)C(=O)OC", "291614"),
        ("O=C(O)c1ccccc1", "291631"),
        ("O=C(O)Cc1ccccc1", "291634"),
        ("OC(=O)CCC(=O)O", "291719"),
        ("OC(=O)C1CCCC(C(=O)O)C1", "291720"),
        ("COC(=O)c1ccccc1C(=O)OC", "291734"),
        ("OC(=O)c1ccc(C(=O)O)cc1", "291736"),
        ("CC(O)C(=O)O", "291811"),
        ("OC(=O)c1ccccc1O", "291821"),
        ("CC(=O)CC(=O)OCC", "291830"),
        // Nitrogen functions.
        ("CCN(CC)CC", "292119"),
        ("NCCN", "292121"),
        ("NC1CCCCC1", "292130"),
        ("NCCO", "292211"),
        ("C=CC#N", "292610"),
        // Esters of inorganic acids: phosphates are 29.19, phosphites 29.20.
        ("CCOP(=O)(OCC)OCC", "291990"),
        ("CCOP(=O)(O)OCC", "291990"),
        ("CCOP(=O)(O)O", "291990"),
        ("COP(=O)OC", "292021"),
        ("CCOP(=O)OCC", "292022"),
        ("COP(OC)OC", "292023"),
        ("COP(C)(=O)OC", "293141"),
    ];
    let mut wrong = Vec::new();
    for (smiles, expected) in cases {
        let r = suggest(
            &e,
            json!({"smiles": smiles, "composition": {"kind": "substance"}}),
        );
        let codes: Vec<_> = r.candidates.iter().map(|c| c.code.to_string()).collect();
        if codes != [expected] {
            wrong.push(format!("{smiles}: expected {expected}, got {codes:?}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn requests_that_cannot_be_answered_say_why() {
    let e = estimator();
    let empty = suggest(&e, json!({}));
    assert_eq!(empty.status, Status::NeedsInformation);
    assert_eq!(empty.missing_information, ["cas", "name", "smiles"]);
    let early = suggest(&e, json!({"cas": "64-17-5", "as_of": "1999-01-01"}));
    assert!(
        early
            .notes
            .iter()
            .any(|n| format!("{n:?}").contains("outside the table"))
    );
    for (use_, chapter) in [
        ("dosed_medicament", "chapter 30"),
        ("colouring", "chapter 32"),
        ("cosmetic", "chapter 33"),
    ] {
        let r = suggest(&e, json!({"cas": "67-64-1", "intended_use": use_}));
        assert_eq!(r.status, Status::OutOfScope, "{use_}");
        assert!(
            format!("{:?}", r.notes).contains(chapter),
            "{use_}: {:?}",
            r.notes
        );
    }
    let unknown = suggest(&e, json!({"name": "no such substance"}));
    assert_eq!(unknown.status, Status::NeedsInformation);
    assert!(!unknown.missing_information.is_empty(), "{unknown:?}");
}

#[test]
fn a_solution_in_solvent_asks_what_is_missing() {
    let e = estimator();
    let r = suggest(
        &e,
        json!({"cas": "67-64-1", "composition": {"kind": "solution_in_solvent"}}),
    );
    let missing = format!("{:?}", r.missing_information);
    assert!(
        missing.contains("for_safety_or_transport_only"),
        "{missing}"
    );
    assert!(missing.contains("suited_to_specific_use"), "{missing}");
}
