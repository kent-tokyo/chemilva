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

#[test]
fn further_structures_take_their_line() {
    let e = estimator();
    for (smiles, code) in [
        ("COC(=O)c1ccccc1O", "291823"),
        ("CC(=O)OC(=O)C", "291524"),
        ("C=C(C)C(=O)OC(=O)C(C)=C", "2916"),
        ("CCC(=O)OC(=O)CC", "2915"),
        ("O=C(O)/C=C/c1ccccc1", "291639"),
        ("O=C(O)C1CCCCC1", "291620"),
        ("CCCCCCC(=O)O", "291590"),
        ("OC(=O)C=CC(=O)O", "291719"),
        ("OC(=O)c1ccccc1C(=O)O", "291739"),
        ("CC(C)(C)c1ccccc1", "290290"),
        ("OC1(C)CCCCC1", "290619"),
        ("Oc1cc(C)cc(C)c1", "290719"),
        ("Oc1ccccc1CCO", "290729"),
        ("Oc1ccc(Cl)cc1C(C)C", "290819"),
        ("O=CC(O)c1ccccc1", "291249"),
        ("CC(=O)c1ccc(OC)cc1", "291450"),
        ("CC(=O)C1CCCCC1", "291429"),
        ("NCCCCCCN", "292122"),
        ("c1ccccc1CN", "2921"),
        ("NC(=O)c1ccccc1", "292429"),
        ("CSSC", "293090"),
        ("CN(C)C(=S)S", "293020"),
        ("CN(C)C(=S)SSC(=S)N(C)C", "293030"),
        ("ClC(Cl)(Cl)C(=O)O", "291540"),
        ("CC(=O)[O-].[Na+]", "291529"),
        ("C=CC(=O)OCC", "291612"),
        ("OC(=O)CC(O)(C(=O)O)CC(=O)O", "291814"),
        ("OC(=O)CO", "291819"),
        ("CC(=O)Oc1ccccc1C(=O)O", "291822"),
    ] {
        let result = suggest(
            &e,
            json!({"smiles": smiles, "composition": {"kind": "substance"}}),
        );
        let codes: Vec<String> = result
            .candidates
            .iter()
            .map(|c| c.code.to_string())
            .collect();
        assert_eq!(codes, [code], "{smiles}");
    }
}

#[test]
fn each_stated_function_of_a_preparation_names_its_line() {
    let e = estimator();
    for (function, code) in [
        ("solvent", "3814"),
        ("antifreeze", "3820"),
        ("brake_fluid", "3819"),
        ("pesticide_or_disinfectant", "3808"),
        ("catalyst", "3815"),
        ("diagnostic_reagent", "3822"),
        ("metal_treatment", "3810"),
        ("fuel_or_oil_additive", "3811"),
        ("graphite", "3801"),
        ("activated_carbon", "3802"),
        ("finishing_agent", "3809"),
        ("rubber_or_plastics_additive", "3812"),
        ("fire_extinguisher_charge", "3813"),
        ("refractory_cement", "3816"),
        ("culture_medium", "3821"),
        ("industrial_fatty_acid_or_alcohol", "3823"),
        ("biodiesel", "3826"),
        ("insecticide", "380891"),
        ("fungicide", "380892"),
        ("herbicide", "380893"),
        ("disinfectant", "380894"),
        ("nickel_catalyst", "381511"),
        ("precious_metal_catalyst", "381512"),
        ("supported_catalyst", "381519"),
        ("unsupported_catalyst", "381590"),
        ("foundry_binder", "382410"),
        ("mortar_or_concrete", "382450"),
        ("residual", "3824"),
    ] {
        let result = suggest(
            &e,
            json!({"name": "product X", "composition": {"kind": "preparation"},
                   "preparation_function": function}),
        );
        let first = result.candidates.first().map(|c| c.code.to_string());
        assert!(
            first.as_deref().is_some_and(|c| c.starts_with(code)),
            "{function}: {first:?}"
        );
        let expected = if matches!(function, "antifreeze" | "culture_medium") {
            Status::MultipleCandidates
        } else {
            Status::SingleCandidate
        };
        assert_eq!(result.status, expected, "{function}");
    }
}

#[test]
fn further_acids_and_amines_take_their_line() {
    let e = estimator();
    let cases = [
        ("[Na+].[O-]C=O", "291512"),
        // No line names this anhydride, so the heading is as far as it goes.
        ("CCCCCCCC(=O)OC(=O)CCCCCCC", "2915"),
        ("OC(=O)C=Cc1ccccc1", "291639"),
        ("O=C(O)c1ccccc1C", "291639"),
        ("OC(=O)C1CCCCC1", "291620"),
        ("CC(N)CN", "292129"),
        ("OCCOCCOCCOCC", "290949"),
    ];
    for (smiles, expected) in cases {
        let r = suggest(
            &e,
            json!({"smiles": smiles, "composition": {"kind": "substance"}}),
        );
        let codes: Vec<_> = r.candidates.iter().map(|c| c.code.to_string()).collect();
        assert_eq!(codes, [expected], "{smiles}");
    }
}

#[test]
fn a_function_of_another_chapter_says_where_to_look() {
    let e = estimator();
    for (function, to) in [
        ("surface_active_or_cleaning", "34.02"),
        ("lubricant", "34.03"),
        ("wax", "34.04"),
        ("polish", "34.05"),
        ("polymer", "chapter 39"),
    ] {
        let result = suggest(
            &e,
            json!({"name": "product X", "composition": {"kind": "preparation"},
                   "preparation_function": function}),
        );
        assert!(result.candidates.is_empty(), "{function}");
        assert!(
            result.notes.iter().any(|n| n.detail.contains(to)),
            "{function}"
        );
    }
}

#[test]
fn a_compound_that_a_line_of_chapter_29_names_is_found_by_name() {
    let e = estimator();
    for (name, code) in [
        ("ascorbic acid", "293627"),
        ("ビタミンE", "293628"),
        ("大豆レシチン", "292320"),
        ("rutin", "293810"),
    ] {
        let result = suggest(
            &e,
            json!({"name": name, "composition": {"kind": "substance"}}),
        );
        let first = result.candidates.first().map(|c| c.code.to_string());
        assert!(
            first.as_deref().is_some_and(|c| c.starts_with(code)),
            "{name}: {first:?}"
        );
    }
}
