//! Packing group criteria: 173.121 (class 3), 173.133 (division 6.1, except
//! inhalation of vapours) and 173.137 (class 8).
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PackingGroup {
    I,
    II,
    III,
}

/// Test values. The groups of the table apply when the Hazardous Materials
/// Table lists more than one.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Measurements {
    /// Closed cup flash point, °C.
    pub flash_point_c: Option<f64>,
    /// Initial boiling point, °C.
    pub initial_boiling_point_c: Option<f64>,
    /// LD50, mg/kg.
    pub oral_ld50: Option<f64>,
    /// LD50, mg/kg.
    pub dermal_ld50: Option<f64>,
    /// LC50 of dusts and mists, mg/L.
    pub dust_mist_lc50: Option<f64>,
    /// Shortest exposure, in minutes, that irreversibly damages intact skin
    /// (within the observation period of the test).
    pub skin_damage_exposure_min: Option<f64>,
    /// Corrosion of steel or aluminium at 55 °C, mm per year.
    pub metal_corrosion_mm_per_year: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Assigned {
    /// `3`, `6.1` or `8`.
    pub class: String,
    /// `None` when the values are outside the criteria of this class, or
    /// facts are missing.
    pub packing_group: Option<PackingGroup>,
    pub missing: BTreeSet<String>,
    pub note: Option<String>,
}

/// One result per class that a value was supplied for. Outside a class's
/// criteria is not a finding that the goods are harmless.
pub fn packing_groups(m: &Measurements) -> Vec<Assigned> {
    use PackingGroup::{I, II, III};
    let mut out = Vec::new();
    let assigned = |class: &str, group, missing: Vec<&str>, note: Option<&str>| Assigned {
        class: class.into(),
        packing_group: group,
        missing: missing.into_iter().map(String::from).collect(),
        note: note.map(String::from),
    };
    if m.flash_point_c.is_some() || m.initial_boiling_point_c.is_some() {
        let a = match (m.flash_point_c, m.initial_boiling_point_c) {
            (Some(f), _) if f > 60.0 => assigned(
                "3",
                None,
                vec![],
                Some(
                    "flash point above 60 °C: not a class 3 flammable liquid; combustible and elevated temperature rules may apply",
                ),
            ),
            (Some(_), Some(b)) if b <= 35.0 => assigned("3", Some(I), vec![], None),
            (Some(f), Some(_)) => assigned(
                "3",
                Some(if f < 23.0 { II } else { III }),
                vec![],
                Some("the viscous liquid and sustained combustion exceptions are not applied"),
            ),
            (None, _) => assigned("3", None, vec!["flash_point_c"], None),
            (_, None) => assigned("3", None, vec!["initial_boiling_point_c"], None),
        };
        out.push(a);
    }
    let toxic = [
        (m.oral_ld50, [5.0, 50.0, 300.0]),
        (m.dermal_ld50, [50.0, 200.0, 1000.0]),
        (m.dust_mist_lc50, [0.2, 2.0, 4.0]),
    ];
    if toxic.iter().any(|(v, _)| v.is_some()) {
        let group = toxic
            .iter()
            .filter_map(|&(value, limits)| {
                let value = value?;
                [I, II, III]
                    .into_iter()
                    .zip(limits)
                    .find(|&(_, limit)| value <= limit)
                    .map(|(g, _)| g)
            })
            .min();
        out.push(assigned(
            "6.1",
            group,
            vec![],
            Some("the most toxic of the supplied routes decides; inhalation of vapours is not evaluated"),
        ));
    }
    if m.skin_damage_exposure_min.is_some() || m.metal_corrosion_mm_per_year.is_some() {
        let skin = m.skin_damage_exposure_min.and_then(|t| {
            [(I, 3.0), (II, 60.0), (III, 240.0)]
                .into_iter()
                .find(|&(_, limit)| t <= limit)
                .map(|(g, _)| g)
        });
        let metal = m
            .metal_corrosion_mm_per_year
            .is_some_and(|c| c > 6.25)
            .then_some(III);
        out.push(assigned(
            "8",
            skin.into_iter().chain(metal).min(),
            vec![],
            None,
        ));
    }
    out
}
