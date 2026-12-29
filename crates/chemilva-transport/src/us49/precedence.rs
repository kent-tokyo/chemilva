//! Which hazard is primary for a material that has two (173.2a(b)).
use super::{PackingGroup, tables};
use chemilva_core::Error;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    Oral,
    Dermal,
    Inhalation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Form {
    Liquid,
    Solid,
}

/// One hazard of a material.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hazard {
    /// `3`, `4.1`, `4.2`, `4.3`, `5.1`, `6.1` or `8`.
    pub class: String,
    pub packing_group: PackingGroup,
    /// Division 6.1 of packing group I or II.
    #[serde(default)]
    pub route: Option<Route>,
    /// Class 8.
    #[serde(default)]
    pub form: Option<Form>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Primary {
    /// `None` when the table does not decide.
    pub class: Option<String>,
    /// The more severe of the two packing groups.
    pub packing_group: PackingGroup,
    pub notes: Vec<String>,
}

fn row_label(h: &Hazard) -> Option<String> {
    use PackingGroup::{I, II, III};
    let group = match h.packing_group {
        I => "I",
        II => "II",
        III => "III",
    };
    Some(match (h.class.as_str(), h.packing_group, h.route) {
        ("3" | "4.3" | "5.1", ..) => format!("{} {group}", h.class),
        ("4.1" | "4.2", II | III, _) => format!("{} {group}", h.class),
        ("6.1", I, Some(Route::Oral)) => "6.1 I, Oral".into(),
        ("6.1", I, Some(Route::Dermal)) => "6.1 I, Dermal".into(),
        ("6.1", II, Some(r)) => format!("6.1 II, {r:?}"),
        ("6.1", III, _) => "6.1 III".into(),
        _ => return None,
    })
}

fn column_label(h: &Hazard) -> Option<String> {
    use PackingGroup::{I, II, III};
    let group = match h.packing_group {
        I => "I",
        II => "II",
        III => "III",
    };
    Some(match (h.class.as_str(), h.packing_group) {
        ("4.2" | "4.3", _) => h.class.clone(),
        ("5.1", _) => format!("5.1 {group}"),
        ("6.1", I) => match h.route? {
            Route::Oral => "6.1, I oral".into(),
            Route::Dermal => "6.1, I dermal".into(),
            Route::Inhalation => return None,
        },
        ("6.1", II) => "6.1 II".into(),
        ("6.1", III) => "6.1 III".into(),
        ("8", _) => format!(
            "8, {group} {}",
            match h.form? {
                Form::Liquid => "liquid",
                Form::Solid => "solid",
            }
        ),
        _ => return None,
    })
}

/// The primary class of two hazards. The table is not applied to materials
/// listed by name, nor to classes 1, 2, 7, 4.1 self-reactive, 5.2 or 6.2.
pub fn precedence(a: &Hazard, b: &Hazard) -> Result<Primary, Error> {
    let supported = ["3", "4.1", "4.2", "4.3", "5.1", "6.1", "8"];
    for h in [a, b] {
        if !supported.contains(&h.class.as_str()) {
            return Err(Error(format!(
                "class {} is not in the precedence table",
                h.class
            )));
        }
    }
    let packing_group = a.packing_group.min(b.packing_group);
    let mut notes = Vec::new();
    let table = &tables().precedence;
    let cell = |row: &Hazard, column: &Hazard| -> Option<String> {
        let row = row_label(row)?;
        let column = column_label(column)?;
        let values = &table.rows.iter().find(|r| r.hazard == row)?.values;
        let at = table.columns.iter().position(|c| *c == column)?;
        values.get(at).filter(|v| !v.is_empty()).cloned()
    };
    let class = if a.class == b.class {
        Some(a.class.clone())
    } else {
        cell(a, b).or_else(|| cell(b, a))
    };
    let class = class.map(|c| {
        if c == "3*" {
            notes.push("for pesticides of these two hazards division 6.1 is primary".into());
            "3".into()
        } else {
            c
        }
    });
    if class.is_none() {
        notes.push(
            "the table gives no result; a needed route or form may be missing, or the combination is not ranked"
                .into(),
        );
    }
    if [a, b].iter().any(|h| h.class == "8") {
        notes.push(
            "a class 8 material with packing group I inhalation toxicity of dusts or mists is treated separately (173.2a, note 2)"
                .into(),
        );
    }
    Ok(Primary {
        class,
        packing_group,
        notes,
    })
}
