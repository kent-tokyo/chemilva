use chemilva_transport::us49::{
    AircraftRule, Package, VesselRule, answer_json, segregate_aircraft, segregate_vessel,
};

fn package(id: &str, number: &str) -> Package {
    serde_json::from_value(serde_json::json!({"id": id, "number": number})).unwrap()
}

fn of_class(id: &str, class: &str) -> Package {
    serde_json::from_value(serde_json::json!({"id": id, "hazards": [class]})).unwrap()
}

fn vessel(a: Package, b: Package) -> VesselRule {
    segregate_vessel(&[a, b]).unwrap().pairs[0].rule
}

fn air(a: Package, b: Package) -> AircraftRule {
    segregate_aircraft(&[a, b]).unwrap().pairs[0].rule
}

#[test]
fn vessel_table_cells() {
    let (flammable, corrosive) = (|| of_class("a", "3"), || of_class("b", "8"));
    assert_eq!(
        vessel(flammable(), corrosive()),
        VesselRule::NoGeneralRestriction
    );
    assert_eq!(
        vessel(flammable(), of_class("b", "5.1")),
        VesselRule::SeparatedFrom
    );
    assert_eq!(
        vessel(flammable(), of_class("b", "6.2")),
        VesselRule::CompartmentFrom
    );
    assert_eq!(
        vessel(of_class("a", "1.1"), corrosive()),
        VesselRule::LongitudinallyFrom
    );
    assert_eq!(
        vessel(of_class("a", "1.1"), of_class("b", "1.4")),
        VesselRule::Compatibility
    );
    assert_eq!(
        vessel(flammable(), package("b", "UN9999")),
        VesselRule::Undetermined
    );
}

#[test]
fn aircraft_table_cells() {
    assert_eq!(
        air(of_class("a", "3"), of_class("b", "5.1")),
        AircraftRule::KeepApart
    );
    assert_eq!(
        air(of_class("a", "3"), of_class("b", "8")),
        AircraftRule::NoRestriction
    );
    assert_eq!(
        air(of_class("a", "1.3C"), of_class("b", "3")),
        AircraftRule::Prohibited
    );
    assert_eq!(
        air(of_class("a", "1.4S"), of_class("b", "3")),
        AircraftRule::NoRestriction
    );
    // Lithium batteries are kept from flammable liquids; other class 9 is not.
    assert_eq!(
        air(package("a", "UN3480"), of_class("b", "3")),
        AircraftRule::KeepApart
    );
    assert_eq!(
        air(package("a", "UN1845"), of_class("b", "3")),
        AircraftRule::NoRestriction
    );
}

#[test]
fn segregation_mode_picks_the_table_and_source() {
    let request = |mode: &str| {
        answer_json(&format!(
            r#"{{"op":"segregation"{mode},"packages":[{{"id":"a","number":"UN1090"}},{{"id":"b","number":"UN1791","packing_group":"II"}}]}}"#
        ))
        .unwrap()
    };
    assert!(request("").contains("177.848"));
    assert!(request(r#","mode":"vessel""#).contains("176.83"));
    assert!(request(r#","mode":"aircraft""#).contains("175.78"));
}
