//! Edge cases of the transport rules: every category, every table column and
//! each kind of invalid input.
use chemilva_transport::{jp_road, jp_ship, us49};
use jp_road::{Amount, Applies, Category, Item, Load, Sharing, Unit, check, check_json};
use serde_json::json;
use us49::{
    AircraftRule, Form, Hazard, Package, PackingGroup, Route, VesselRule, precedence,
    segregate_aircraft, segregate_vessel,
};

fn hazard(class: &str, group: PackingGroup, route: Option<Route>, form: Option<Form>) -> Hazard {
    Hazard {
        class: class.into(),
        packing_group: group,
        route,
        form,
    }
}

#[test]
fn precedence_covers_routes_forms_and_unranked_pairs() {
    use Form::{Liquid, Solid};
    use PackingGroup::{I, II, III};
    use Route::{Dermal, Inhalation, Oral};
    let class = |a: &Hazard, b: &Hazard| precedence(a, b).unwrap().class;

    let acid = hazard("8", II, None, Some(Liquid));
    let p = |g, r| hazard("6.1", g, Some(r), None);
    assert_eq!(class(&p(I, Oral), &acid).as_deref(), Some("6.1"));
    assert_eq!(class(&p(I, Dermal), &acid).as_deref(), Some("6.1"));
    assert_eq!(class(&p(II, Inhalation), &acid).as_deref(), Some("6.1"));
    assert_eq!(class(&p(II, Oral), &acid).as_deref(), Some("8"));
    assert_eq!(
        class(&p(III, Oral), &hazard("8", I, None, Some(Solid))).as_deref(),
        Some("8")
    );

    let flammable = hazard("3", III, None, None);
    let pesticide = precedence(&flammable, &p(III, Oral)).unwrap();
    assert_eq!(pesticide.class.as_deref(), Some("3"));
    assert!(pesticide.notes[0].contains("pesticides"));

    let solid = hazard("4.1", II, None, None);
    assert_eq!(
        class(&solid, &hazard("4.2", II, None, None)).as_deref(),
        Some("4.2")
    );
    assert_eq!(
        class(&solid, &hazard("5.1", I, None, None)).as_deref(),
        Some("5.1")
    );
    assert_eq!(class(&solid, &solid).as_deref(), Some("4.1"));

    // Packing group I of 4.1 and inhalation toxicity of group I are not ranked.
    for other in [
        hazard("4.1", I, None, None),
        hazard("6.1", I, Some(Inhalation), None),
    ] {
        let r = precedence(&other, &hazard("3", II, None, None)).unwrap();
        assert_eq!(r.class, None);
        assert!(r.notes[0].contains("no result"));
    }
    // A missing route or form leaves the cell undecided.
    let r = precedence(
        &hazard("6.1", II, None, None),
        &hazard("8", II, None, None),
    )
    .unwrap();
    assert_eq!(r.class, None);
    assert!(r.notes.iter().any(|n| n.contains("class 8")));
}

fn of_classes(id: &str, classes: &[&str]) -> Package {
    serde_json::from_value(json!({"id": id, "hazards": classes})).unwrap()
}

#[test]
fn vessel_table_reads_every_row() {
    use VesselRule::*;
    let rule = |a: &[&str], b: &[&str]| {
        segregate_vessel(&[of_classes("a", a), of_classes("b", b)])
            .unwrap()
            .pairs[0]
            .rule
    };
    assert_eq!(rule(&["1.3"], &["3"]), LongitudinallyFrom);
    assert_eq!(rule(&["1.3"], &["8"]), SeparatedFrom);
    assert_eq!(rule(&["1.6"], &["2.1"]), SeparatedFrom);
    assert_eq!(rule(&["2.2"], &["3"]), AwayFrom);
    assert_eq!(rule(&["2.3"], &["3"]), SeparatedFrom);
    assert_eq!(rule(&["4.1"], &["8"]), AwayFrom);
    assert_eq!(rule(&["4.2"], &["2.1"]), SeparatedFrom);
    assert_eq!(rule(&["4.3"], &["8"]), AwayFrom);
    assert_eq!(rule(&["5.2"], &["6.1"]), AwayFrom);
    assert_eq!(rule(&["7"], &["2.2"]), AwayFrom);
    assert_eq!(rule(&["9"], &["3"]), NoGeneralRestriction);
    assert_eq!(rule(&["Comb liq"], &["3"]), NoGeneralRestriction);
    assert_eq!(rule(&["zz"], &["3"]), Undetermined);
    // A subsidiary explosive counts as 1.4, or 1.3 for organic peroxides.
    assert_eq!(rule(&["3", "1.1"], &["3"]), SeparatedFrom);
    assert_eq!(rule(&["5.2", "1.1"], &["3"]), LongitudinallyFrom);
}

#[test]
fn aircraft_table_notes_and_exceptions() {
    use AircraftRule::*;
    let pair = |a: Package, b: Package| segregate_aircraft(&[a, b]).unwrap();
    let rule = |a: &[&str], b: &[&str]| {
        pair(of_classes("a", a), of_classes("b", b)).pairs[0].rule
    };
    // Only explosives of 1.4S may be stowed with other classes.
    assert_eq!(rule(&["3"], &["1.4S"]), NoRestriction);
    assert_eq!(rule(&["3"], &["1.4G"]), Prohibited);
    assert_eq!(rule(&["1.1"], &["1.4"]), Compatibility);
    assert_eq!(rule(&["2.2"], &["4.3"]), NoRestriction);
    assert_eq!(rule(&["4.2"], &["5.1"]), KeepApart);
    assert_eq!(rule(&["4.3"], &["8"]), KeepApart);
    assert_eq!(rule(&["5.2"], &["8"]), NoRestriction);
    assert_eq!(rule(&["4.1"], &["6.1"]), NoRestriction);
    assert_eq!(rule(&["zz"], &["3"]), Undetermined);

    let numbered = |id: &str, number: &str, classes: &[&str]| -> Package {
        serde_json::from_value(json!({"id": id, "number": number, "hazards": classes})).unwrap()
    };
    let battery = pair(
        numbered("a", "UN3480", &["9"]),
        of_classes("b", &["3"]),
    );
    assert_eq!(battery.pairs[0].rule, KeepApart);
    assert!(battery.assumptions.iter().any(|a| a.contains("173.185")));

    let engine = pair(numbered("a", "UN3528", &["3"]), of_classes("b", &["5.1"]));
    assert_eq!(engine.pairs[0].rule, NoRestriction);

    // Packages of one UN number need not be kept apart.
    let same = pair(
        numbered("a", "UN1090", &["3"]),
        numbered("b", "UN1090", &["5.1"]),
    );
    assert_eq!(same.pairs[0].rule, NoRestriction);
}

#[test]
fn segregation_rejects_bad_package_lists() {
    assert!(segregate_aircraft(&[of_classes("a", &["3"])]).is_err());
    assert!(segregate_vessel(&[of_classes("a", &["3"]), of_classes("a", &["8"])]).is_err());
    assert!(segregate_vessel(&[of_classes(" ", &["3"]), of_classes("b", &["8"])]).is_err());
}

fn item(id: &str, category: Category, unit: Unit) -> Item {
    Item {
        id: id.into(),
        category: Some(category),
        quantity: "1".parse().unwrap(),
        unit,
        water_soluble: Some(false),
        alkali_metal_peroxide: Some(false),
        metal_powder_or_magnesium: Some(false),
        pyrophoric: Some(false),
        water_reactive: Some(false),
        liquid: None,
    }
}

fn one(item: Item) -> jp_road::ItemReport {
    check(&Load {
        id: "t".into(),
        items: vec![item],
    })
    .unwrap()
    .items
    .remove(0)
}

#[test]
fn every_category_has_its_designated_quantity_and_grade() {
    use Category::*;
    use Unit::{Kg, L};
    // 政令 別表第三 and 規則 第39条の2.
    let table = [
        (OxidizingSolidType1, 1, 50, Kg, "I"),
        (OxidizingSolidType2, 1, 300, Kg, "II"),
        (OxidizingSolidType3, 1, 1000, Kg, "III"),
        (PhosphorusSulfides, 2, 100, Kg, "II"),
        (RedPhosphorus, 2, 100, Kg, "II"),
        (Sulfur, 2, 100, Kg, "II"),
        (CombustibleSolidType1, 2, 100, Kg, "II"),
        (IronPowder, 2, 500, Kg, "III"),
        (CombustibleSolidType2, 2, 500, Kg, "III"),
        (FlammableSolid, 2, 1000, Kg, "III"),
        (Potassium, 3, 10, Kg, "I"),
        (Sodium, 3, 10, Kg, "I"),
        (Alkylaluminium, 3, 10, Kg, "I"),
        (Alkyllithium, 3, 10, Kg, "I"),
        (PyrophoricWaterReactiveType1, 3, 10, Kg, "I"),
        (YellowPhosphorus, 3, 20, Kg, "I"),
        (PyrophoricWaterReactiveType2, 3, 50, Kg, "II"),
        (PyrophoricWaterReactiveType3, 3, 300, Kg, "II"),
        (SpecialFlammable, 4, 50, L, "I"),
        (Petroleum1, 4, 200, L, "II"),
        (Alcohols, 4, 400, L, "II"),
        (Petroleum2, 4, 1000, L, "III"),
        (Petroleum3, 4, 2000, L, "III"),
        (Petroleum4, 4, 6000, L, "III"),
        (AnimalVegetableOil, 4, 10000, L, "III"),
        (SelfReactiveType1, 5, 10, Kg, "I"),
        (SelfReactiveType2, 5, 100, Kg, "II"),
        (OxidizingLiquid, 6, 300, Kg, "I"),
    ];
    for (category, class, designated, unit, grade) in table {
        let r = one(item("a", category, unit));
        assert_eq!(r.class, Some(class), "{category:?}");
        assert_eq!(r.designated_quantity, Some(designated), "{category:?}");
        assert_eq!(format!("{:?}", r.grade.unwrap()), grade, "{category:?}");
    }
    let soluble = |category| {
        let mut i = item("a", category, Unit::L);
        i.water_soluble = Some(true);
        one(i)
    };
    assert_eq!(soluble(Petroleum1).designated_quantity, Some(400));
    assert_eq!(soluble(Petroleum2).designated_quantity, Some(2000));
    assert_eq!(soluble(Petroleum3).designated_quantity, Some(4000));
    assert!(soluble(Petroleum1).cautions.contains("水溶性"));
}

#[test]
fn marks_depend_on_the_stated_properties() {
    use Category::*;
    let mut peroxide = item("a", OxidizingSolidType1, Unit::Kg);
    peroxide.alkali_metal_peroxide = Some(true);
    assert!(one(peroxide).cautions.contains("禁水"));

    let flammable = one(item("a", FlammableSolid, Unit::Kg));
    assert!(flammable.cautions.contains("火気厳禁"));
    let iron = one(item("a", IronPowder, Unit::Kg));
    assert!(iron.cautions.contains("禁水"));
    let mut metal = item("a", CombustibleSolidType1, Unit::Kg);
    metal.metal_powder_or_magnesium = None;
    assert!(one(metal).missing.contains("metal_powder_or_magnesium"));

    let mut pyro = item("a", Potassium, Unit::Kg);
    pyro.pyrophoric = Some(true);
    assert!(one(pyro).cautions.contains("空気接触厳禁"));
    let self_reactive = one(item("a", SelfReactiveType1, Unit::Kg));
    assert!(self_reactive.cautions.contains("衝撃注意"));
    assert!(self_reactive.missing.iter().any(|m| m.contains("55 °C")));
    assert!(
        one(item("a", OxidizingLiquid, Unit::Kg))
            .cautions
            .contains("可燃物接触注意")
    );
}

#[test]
fn mixed_loading_of_all_class_pairs() {
    use Category::*;
    let large = |id: &str, c, unit| {
        let mut i = item(id, c, unit);
        i.quantity = "100000".parse().unwrap();
        i
    };
    let r = check(&Load {
        id: "t".into(),
        items: vec![
            large("1", OxidizingSolidType1, Unit::Kg),
            large("2", Sulfur, Unit::Kg),
            large("3", Potassium, Unit::Kg),
            large("4", Petroleum1, Unit::L),
            large("5", SelfReactiveType1, Unit::Kg),
            large("6", OxidizingLiquid, Unit::Kg),
        ],
    })
    .unwrap();
    let allowed: Vec<(String, String)> = r
        .mixed_loading
        .iter()
        .filter(|p| p.sharing == Sharing::Allowed)
        .map(|p| (p.first.clone(), p.second.clone()))
        .collect();
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    // 規則 別表第4.
    assert_eq!(
        allowed,
        vec![
            pair("1", "6"),
            pair("2", "4"),
            pair("2", "5"),
            pair("3", "4"),
            pair("4", "5"),
        ]
    );
    assert_eq!(r.designated_quantity_measures, Applies::Required);
}

#[test]
fn an_uncategorised_item_is_reported() {
    let mut unknown = item("a", Category::Sulfur, Unit::Kg);
    unknown.category = None;
    let r = one(unknown);
    assert!(r.missing.contains("category"));
    assert_eq!(r.candidates.map(|_| ()), None);
}

#[test]
fn invalid_loads_are_errors() {
    let load = |id: &str, items| Load {
        id: id.into(),
        items,
    };
    let sulfur = || item("a", Category::Sulfur, Unit::Kg);
    assert!(check(&load(" ", vec![sulfur()])).is_err());
    assert!(check(&load("t", vec![])).is_err());
    assert!(check(&load("t", vec![sulfur(), sulfur()])).is_err());
    assert!(check(&load("t", vec![item("a", Category::Sulfur, Unit::L)])).is_err());
    assert!(check(&load("t", vec![item("a", Category::Petroleum1, Unit::Kg)])).is_err());
    let many = (0..1001)
        .map(|i| item(&i.to_string(), Category::Sulfur, Unit::Kg))
        .collect();
    assert!(check(&load("t", many)).is_err());
    assert!(check_json("{").is_err());
    let ok = check_json(r#"{"id":"t","items":[{"id":"a","quantity":"1.5","unit":"kg"}]}"#).unwrap();
    assert!(ok.contains("category"));
}

#[test]
fn amounts_are_strict_decimals() {
    for bad in [
        "",
        "1.",
        ".5",
        "-1",
        "abc",
        "1.1234567",
        "1,5",
        "1000000000001",
        "99999999999999999999",
    ] {
        assert!(bad.parse::<Amount>().is_err(), "{bad}");
    }
    let a: Amount = "12.500".parse().unwrap();
    assert_eq!(a.to_string(), "12.5");
    assert_eq!(serde_json::to_string(&a).unwrap(), r#""12.5""#);
    assert_eq!(serde_json::from_str::<Amount>(r#""3""#).unwrap().to_string(), "3");
    assert!(serde_json::from_str::<Amount>("3").is_err());
    assert!(serde_json::from_str::<Amount>(r#""x""#).is_err());
}

#[test]
fn ship_names_can_be_searched() {
    let found = jp_ship::answer(&jp_ship::Request::Search {
        name: " ACETONE ".into(),
    });
    assert!(found.entries.iter().any(|e| e.number == "UN1090"));
    let none = jp_ship::answer(&jp_ship::Request::Search { name: "  ".into() });
    assert_eq!(none.total, 0);
    let json = jp_ship::answer_json(r#"{"op":"search","name":"acetone"}"#).unwrap();
    assert!(json.contains("UN1090"));
    let huge = format!(r#"{{"op":"search","name":"{}"}}"#, "a".repeat(1 << 20));
    assert!(jp_ship::answer_json(&huge).is_err());
    assert!(jp_ship::answer_json(r#"{"op":"nope"}"#).is_err());
}
