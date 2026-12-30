use chemilva_transport::us49::*;

fn package(id: &str, number: &str) -> Package {
    Package {
        id: id.into(),
        number: Some(number.into()),
        hazards: vec![],
        packing_group: None,
        zone: None,
        liquid: Some(true),
    }
}

#[test]
fn lookup_returns_every_packing_group() {
    let acetone = lookup("1090");
    assert_eq!(acetone.len(), 1);
    assert_eq!(acetone[0].class, "3");
    assert_eq!(acetone[0].packing_group, "II");
    let paint = lookup("UN1263");
    assert_eq!(
        paint
            .iter()
            .filter(|e| e.name.starts_with("Paint ("))
            .count(),
        3
    );
    assert!(lookup("9999").is_empty());
    assert!(lookup("").is_empty());
    assert!(search("acetylene, solvent free")[0].forbidden);
}

#[test]
fn packing_group_boundaries() {
    let group = |m: Measurements| packing_groups(&m)[0].packing_group;
    let liquid = |f: f64, b: f64| Measurements {
        flash_point_c: Some(f),
        initial_boiling_point_c: Some(b),
        ..Default::default()
    };
    use PackingGroup::{I, II, III};
    assert_eq!(group(liquid(-20.0, 35.0)), Some(I));
    assert_eq!(group(liquid(22.9, 36.0)), Some(II));
    assert_eq!(group(liquid(23.0, 36.0)), Some(III));
    assert_eq!(group(liquid(60.0, 100.0)), Some(III));
    assert_eq!(group(liquid(60.1, 100.0)), None);
    let toxic = Measurements {
        oral_ld50: Some(300.0),
        dermal_ld50: Some(50.0),
        ..Default::default()
    };
    assert_eq!(group(toxic), Some(I));
    let skin = |t: f64| Measurements {
        skin_damage_exposure_min: Some(t),
        ..Default::default()
    };
    assert_eq!(group(skin(3.0)), Some(I));
    assert_eq!(group(skin(60.0)), Some(II));
    assert_eq!(group(skin(240.0)), Some(III));
    assert_eq!(group(skin(241.0)), None);
}

#[test]
fn precedence_reads_the_table_either_way_round() {
    let hazard = |class: &str, group| Hazard {
        class: class.into(),
        packing_group: group,
        route: None,
        form: Some(Form::Liquid),
    };
    use PackingGroup::{I, II, III};
    let p = precedence(&hazard("8", II), &hazard("3", II)).unwrap();
    assert_eq!(p.class.as_deref(), Some("3"));
    let p = precedence(&hazard("3", III), &hazard("8", I)).unwrap();
    assert_eq!((p.class.as_deref(), p.packing_group), (Some("8"), I));
    let p = precedence(&hazard("4.3", I), &hazard("3", II)).unwrap();
    assert_eq!(p.class.as_deref(), Some("4.3"));
    assert!(precedence(&hazard("2.1", I), &hazard("3", II)).is_err());
}

#[test]
fn segregation_takes_the_most_restrictive_cell() {
    // Acetone (3), hydrochloric acid (8), hydrogen peroxide (5.1, 8).
    let packages = [
        package("acetone", "1090"),
        package("acid", "1789"),
        package("peroxide", "2015"),
    ];
    let rules: Vec<_> = segregate(&packages)
        .unwrap()
        .pairs
        .iter()
        .map(|p| p.rule)
        .collect();
    assert_eq!(rules, [Rule::NoRestriction, Rule::Separate, Rule::Separate]);
    let unknown = [package("a", "1090"), package("b", "9999")];
    assert_eq!(
        segregate(&unknown).unwrap().pairs[0].rule,
        Rule::Undetermined
    );
}

#[test]
fn json_requests_name_their_sources() {
    let out = answer_json(r#"{"op":"lookup","number":"1090"}"#).unwrap();
    assert!(out.contains("sha256") && out.contains("Acetone"));
    assert!(answer_json(r#"{"op":"nope"}"#).is_err());
}

#[test]
fn every_class_has_a_segregation_column_or_none() {
    use chemilva_transport::us49::{Package, Rule, segregate};
    let package = |id: &str, class: &str| -> Package {
        serde_json::from_value(serde_json::json!({"id": id, "hazards": [class]})).unwrap()
    };
    for class in [
        "1.1", "1.2", "1.3", "1.4", "1.5", "1.6", "2.1", "2.2", "2.3", "3", "4.1", "4.2", "4.3",
        "5.1", "5.2", "6.1", "6.2", "7", "8", "9", "Comb liq", "None",
    ] {
        let found = segregate(&[package("a", "1.1"), package("b", class)]).unwrap();
        assert_ne!(found.pairs[0].rule, Rule::Undetermined, "{class}");
    }
    let found = segregate(&[package("a", "3"), package("b", "not a class")]).unwrap();
    assert_eq!(found.pairs[0].rule, Rule::Undetermined);
}

#[test]
fn missing_facts_about_poisons_and_corrosives_are_stated() {
    use chemilva_transport::us49::{Package, Zone, segregate};
    let gas: Package =
        serde_json::from_value(serde_json::json!({"id": "g", "hazards": ["2.3"]})).unwrap();
    let mut zone_b = gas.clone();
    zone_b.id = "h".into();
    zone_b.zone = Some(Zone::B);
    let poison: Package =
        serde_json::from_value(serde_json::json!({"id": "p", "hazards": ["6.1"]})).unwrap();
    let acid: Package =
        serde_json::from_value(serde_json::json!({"id": "c", "hazards": ["8"]})).unwrap();
    let found = segregate(&[gas, zone_b, poison, acid]).unwrap();
    let text = found
        .assumptions
        .iter()
        .cloned()
        .collect::<Vec<_>>()
        .join("; ");
    for expected in [
        "g: hazard zone unstated",
        "p: not stated whether it is a zone A",
        "c: taken as a corrosive liquid",
    ] {
        assert!(text.contains(expected), "{text}");
    }
    assert!(!text.contains("h:"), "{text}");
}

#[test]
fn segregation_needs_unique_ids() {
    use chemilva_transport::us49::{Package, segregate};
    let p: Package =
        serde_json::from_value(serde_json::json!({"id": "a", "hazards": ["3"]})).unwrap();
    for bad in [vec![p.clone()], vec![p.clone(), p.clone()]] {
        assert!(segregate(&bad).is_err());
    }
}
