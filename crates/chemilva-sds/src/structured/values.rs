//! Section 9, 11 and 12 values against the declared categories. Boundaries are
//! those of Regulation (EC) No 1272/2008, Annex I; acute toxicity category 5
//! follows UN GHS. Values that cannot be read are left alone.
use super::Details;
use crate::{Document, Severity::Warning, ValidationReport, property_key};
use std::collections::{BTreeMap, BTreeSet};

type Classes = BTreeMap<&'static str, BTreeSet<String>>;

/// One stated value: path, property key, value, unit and conditions.
struct Value<'a> {
    path: String,
    key: &'static str,
    value: &'a str,
    unit: &'a str,
    conditions: &'a str,
}

fn values<'a>(d: &'a Document, x: &'a Details) -> Vec<Value<'a>> {
    let classified = d.properties.iter().enumerate().filter_map(|(i, p)| {
        Some(Value {
            path: format!("properties.{i}"),
            key: property_key(&p.name)?,
            value: p.value.as_deref()?,
            unit: p.unit.as_deref().unwrap_or(""),
            conditions: &p.conditions,
        })
    });
    let other = x
        .unclassified_values
        .iter()
        .enumerate()
        .filter_map(|(i, p)| {
            Some(Value {
                path: format!("properties.unclassified.{i}"),
                key: property_key(&p.name)?,
                value: &p.value,
                unit: p.unit.as_deref().unwrap_or(""),
                conditions: &p.conditions,
            })
        });
    classified.chain(other).collect()
}

/// Lowest and highest value allowed by the text; open sides are infinite.
fn numbers(v: &Value<'_>, units: &[&str]) -> Option<(f64, f64)> {
    let unit: String = v.unit.chars().filter(|c| !c.is_whitespace()).collect();
    if !units.iter().any(|u| u.eq_ignore_ascii_case(&unit)) {
        return None;
    }
    crate::quantity::plain_bounds(v.value)
}

fn has_category_1(found: &BTreeSet<String>) -> bool {
    found.iter().any(|c| c.starts_with('1'))
}

fn warn(r: &mut ValidationReport, code: &str, v: &Value<'_>, message: &str) {
    r.add(Warning, code, &v.path, message);
}

fn boiling_point(v: &Value<'_>, classes: &Classes, r: &mut ValidationReport) {
    let Some(liquid) = classes.get("flammable_liquid") else {
        return;
    };
    let Some((lower, upper)) = crate::quantity::celsius_bounds(v.value, v.unit) else {
        return;
    };
    // Category 1 boils at 35 °C or below, category 2 above it.
    if (liquid.contains("1") && lower > 35.0) || (liquid.contains("2") && upper <= 35.0) {
        let message = "boiling point (section 9) disagrees with the flammable liquid category";
        warn(r, "boiling_point_classification", v, message);
    }
}

fn ph(v: &Value<'_>, classes: &Classes, r: &mut ValidationReport) {
    let Some((lower, upper)) = numbers(v, &["", "-", "pH"]) else {
        return;
    };
    if upper > 2.0 && lower < 11.5 {
        return;
    }
    for endpoint in ["skin_corrosion_irritation", "serious_eye_damage_irritation"] {
        if classes.get(endpoint).is_some_and(|c| !has_category_1(c)) {
            let message = format!(
                "a pH of 2 or less, or 11.5 or more, points to category 1 for {endpoint} \
                 unless reserve alkali/acid or test data show otherwise"
            );
            warn(r, "ph_classification", v, &message);
        }
    }
}

fn viscosity(v: &Value<'_>, classes: &Classes, r: &mut ValidationReport) {
    let at_40 = v.conditions.contains("40");
    let Some((lower, _)) = numbers(v, &["mm2/s", "mm²/s", "cSt"]) else {
        return;
    };
    let aspiration = classes.get("aspiration_hazard");
    if at_40 && lower > 20.5 && aspiration.is_some_and(|c| c.contains("1")) {
        let message = "kinematic viscosity at 40 °C is above the 20.5 mm²/s aspiration limit";
        warn(r, "viscosity_classification", v, message);
    }
}

/// Upper limits of acute toxicity categories 1 to 5 in mg/kg.
const ORAL: [f64; 5] = [5.0, 50.0, 300.0, 2000.0, 5000.0];
const DERMAL: [f64; 5] = [50.0, 200.0, 1000.0, 2000.0, 5000.0];

fn ld50(v: &Value<'_>, classes: &Classes, r: &mut ValidationReport) {
    let (endpoint, limits) = match v.key {
        "ld50_oral" => ("acute_toxicity_oral", ORAL),
        _ => ("acute_toxicity_dermal", DERMAL),
    };
    let Some(declared) = classes.get(endpoint) else {
        return;
    };
    let units = ["mg/kg", "mg/kgbw", "mg/kg体重"];
    let Some((lower, upper)) = numbers(v, &units) else {
        return;
    };
    // Categories whose range overlaps the stated value.
    let possible: Vec<usize> = (0..5)
        .filter(|&i| {
            let floor = if i == 0 { 0.0 } else { limits[i - 1] };
            upper > floor && lower < limits[i] || lower == upper && lower == limits[i]
        })
        .map(|i| i + 1)
        .collect();
    let contradiction = if declared.is_empty() {
        // Category 5 is optional, so "not classified" is accepted there.
        upper <= limits[3]
    } else {
        !declared
            .iter()
            .any(|c| c.parse::<usize>().is_ok_and(|n| possible.contains(&n)))
    };
    if contradiction {
        let message = format!("LD50 (section 11) disagrees with the {endpoint} classification");
        warn(r, "ld50_classification", v, &message);
    }
}

fn aquatic_acute(all: &[Value<'_>], classes: &Classes, r: &mut ValidationReport) {
    let Some(declared) = classes.get("aquatic_acute") else {
        return;
    };
    let read: Vec<(&Value<'_>, f64, f64)> = all
        .iter()
        .filter(|v| matches!(v.key, "lc50_fish" | "ec50_crustacea" | "erc50_algae"))
        .filter_map(|v| {
            let (lower, upper) = numbers(v, &["mg/L"])?;
            Some((v, lower, upper))
        })
        .collect();
    let category_1 = declared.contains("1");
    if let Some((v, ..)) = read.iter().find(|(_, _, upper)| *upper <= 1.0)
        && !category_1
    {
        let message = "an acute value of 1 mg/L or less points to aquatic acute category 1";
        warn(r, "aquatic_classification", v, message);
    } else if category_1
        && let Some((v, ..)) = read.first()
        && read.iter().all(|(_, lower, _)| *lower > 1.0)
    {
        let message = "every acute value is above 1 mg/L but aquatic acute category 1 is declared";
        warn(r, "aquatic_classification", v, message);
    }
}

pub(super) fn check(d: &Document, x: &Details, classes: &Classes, r: &mut ValidationReport) {
    let all = values(d, x);
    for v in &all {
        match v.key {
            "boiling_point" => boiling_point(v, classes, r),
            "ph" => ph(v, classes, r),
            "kinematic_viscosity" => viscosity(v, classes, r),
            "ld50_oral" | "ld50_dermal" => ld50(v, classes, r),
            _ => {}
        }
    }
    aquatic_acute(&all, classes, r);
}
