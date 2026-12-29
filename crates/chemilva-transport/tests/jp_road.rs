use chemilva_transport::jp_road::*;

fn item(id: &str, category: Category, quantity: &str, unit: Unit) -> Item {
    Item {
        id: id.into(),
        category: Some(category),
        quantity: quantity.parse().unwrap(),
        unit,
        water_soluble: Some(false),
        alkali_metal_peroxide: Some(false),
        metal_powder_or_magnesium: Some(false),
        pyrophoric: Some(false),
        water_reactive: Some(true),
        liquid: None,
    }
}

fn load(items: Vec<Item>) -> Report {
    check(&Load {
        id: "t".into(),
        items,
    })
    .unwrap()
}

#[test]
fn one_designated_quantity_is_reached_exactly() {
    use Category::{Alcohols, Petroleum1};
    // 0.5 + 0.5 of the designated quantities.
    let r = load(vec![
        item("a", Petroleum1, "100", Unit::L),
        item("b", Alcohols, "200", Unit::L),
    ]);
    assert_eq!(r.total_multiple, "1");
    assert_eq!(r.designated_quantity_measures, Applies::Required);
    let r = load(vec![item("a", Petroleum1, "199.999999", Unit::L)]);
    assert_eq!(r.designated_quantity_measures, Applies::NotRequired);
}

#[test]
fn mixed_loading_follows_the_table_and_the_one_tenth_rule() {
    use Category::*;
    let r = load(vec![
        item("oil", Petroleum1, "100", Unit::L),
        item("ox", OxidizingLiquid, "100", Unit::Kg),
        item("solid", Sulfur, "50", Unit::Kg),
    ]);
    let sharing: Vec<_> = r.mixed_loading.iter().map(|p| p.sharing).collect();
    assert_eq!(
        sharing,
        [Sharing::Prohibited, Sharing::Allowed, Sharing::Prohibited]
    );
    // Exactly one tenth (30 kg of 300) is exempt, just above is not.
    for (quantity, expected) in [
        ("30", Sharing::ExemptSmallQuantity),
        ("30.000001", Sharing::Prohibited),
    ] {
        let r = load(vec![
            item("oil", Petroleum1, "100", Unit::L),
            item("ox", OxidizingLiquid, quantity, Unit::Kg),
        ]);
        assert_eq!(r.mixed_loading[0].sharing, expected, "{quantity}");
    }
    // Two small lots of one class add up.
    let r = load(vec![
        item("oil", Petroleum1, "100", Unit::L),
        item("ox1", OxidizingLiquid, "20", Unit::Kg),
        item("ox2", OxidizingLiquid, "20", Unit::Kg),
    ]);
    assert_eq!(r.mixed_loading.len(), 2);
    assert!(
        r.mixed_loading
            .iter()
            .all(|p| p.sharing == Sharing::Prohibited)
    );
}

#[test]
fn missing_category_is_never_treated_as_unregulated() {
    let mut unknown = item("u", Category::Petroleum1, "1", Unit::L);
    unknown.category = None;
    let r = load(vec![
        item("ox", Category::OxidizingLiquid, "1", Unit::Kg),
        unknown,
    ]);
    assert!(!r.complete);
    assert_eq!(r.designated_quantity_measures, Applies::Undetermined);
    assert_eq!(r.mixed_loading[0].sharing, Sharing::Undetermined);
}

#[test]
fn unstated_solubility_gives_an_upper_bound() {
    use Category::Petroleum1;
    let ask = |q: &str| {
        let mut i = item("a", Petroleum1, q, Unit::L);
        i.water_soluble = None;
        load(vec![i])
    };
    assert_eq!(
        ask("100").designated_quantity_measures,
        Applies::NotRequired
    );
    assert_eq!(
        ask("300").designated_quantity_measures,
        Applies::Undetermined
    );
    assert_eq!(ask("400").designated_quantity_measures, Applies::Required);
    assert!(ask("300").items[0].missing.contains("water_soluble"));
}

#[test]
fn cautions_and_coverings_depend_on_the_class() {
    let r = load(vec![item("k", Category::Potassium, "1", Unit::Kg)]);
    assert!(r.items[0].cautions.contains("禁水"));
    let mut unknown = item("k", Category::Potassium, "1", Unit::Kg);
    unknown.water_reactive = None;
    assert!(
        load(vec![unknown]).items[0]
            .missing
            .contains("water_reactive")
    );
    let r = load(vec![item("e", Category::SpecialFlammable, "1", Unit::L)]);
    assert!(r.items[0].cautions.contains("火気厳禁"));
    assert_eq!(r.items[0].grade, Some(Grade::I));
    assert_eq!(r.items[0].coverings.len(), 1);
}

#[test]
fn flash_point_boundaries_suggest_categories() {
    let at = |flash: f64| {
        class4_candidates(&LiquidProperties {
            flash_point_c: Some(flash),
            boiling_point_c: Some(100.0),
            ignition_point_c: Some(400.0),
        })
        .categories
    };
    assert_eq!(at(20.9), [Category::Petroleum1]);
    assert_eq!(at(21.0), [Category::Petroleum2]);
    assert_eq!(at(70.0), [Category::Petroleum3]);
    assert_eq!(at(200.0), [Category::Petroleum4]);
    assert!(at(250.0).is_empty());
    let special = class4_candidates(&LiquidProperties {
        flash_point_c: Some(-20.0),
        boiling_point_c: Some(40.0),
        ignition_point_c: None,
    });
    assert_eq!(special.categories, [Category::SpecialFlammable]);
}

#[test]
fn bad_input_is_an_error() {
    assert!("1.0000001".parse::<Amount>().is_err());
    let wrong_unit = Load {
        id: "t".into(),
        items: vec![item("a", Category::Petroleum1, "1", Unit::Kg)],
    };
    assert!(check(&wrong_unit).is_err());
    assert!(check_json(r#"{"id":"t","items":[]}"#).is_err());
}
