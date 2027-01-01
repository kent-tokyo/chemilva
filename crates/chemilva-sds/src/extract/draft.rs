//! The components that can go into a structured document as they are.
use super::{AmountUnit, CasState, ConcentrationState, Extraction};
use crate::{Basis, Component, Concentration, Reference};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Excluded {
    /// Position in [`Extraction::components`].
    pub component: usize,
    pub reason: &'static str,
}

/// Input for [`crate::compare_structured`] and screening. It is not a finished
/// document: `excluded` says what is missing from it.
#[derive(Debug, Clone, Serialize)]
pub struct Draft {
    pub components: Vec<Component>,
    pub excluded: Vec<Excluded>,
    /// Components whose one-sided or exclusive bound became a closed interval.
    pub widened: Vec<String>,
}

impl Extraction {
    /// A component goes in when it has a name, no invalid or conflicting
    /// identifier, and an amount on a stated basis. Nothing is assumed.
    pub fn draft(&self) -> Draft {
        let mut draft = Draft {
            components: Vec::new(),
            excluded: Vec::new(),
            widened: Vec::new(),
        };
        for (n, c) in self.components.iter().enumerate() {
            let bounds = c.concentration.bounds.as_ref();
            let basis = bounds.and_then(|b| match b.unit {
                AmountUnit::MassPercent => Some(Basis::MassPercent),
                AmountUnit::VolumePercent => Some(Basis::VolumePercent),
                AmountUnit::MolePercent => Some(Basis::MolePercent),
                _ => None,
            });
            let reason = if c.name.is_empty() {
                Some("no_name")
            } else if c.cas.state == CasState::Invalid {
                Some("cas_check_digit")
            } else if c.reasons.contains(&"identity_conflict") {
                Some("identity_conflict")
            } else if c.reasons.contains(&"low_confidence") {
                Some("low_confidence")
            } else if c.concentration.state != ConcentrationState::Stated {
                Some("no_concentration")
            } else if basis.is_none() {
                Some("no_basis")
            } else {
                None
            };
            let (None, Some(bounds), Some(basis)) = (reason, bounds, basis) else {
                draft.excluded.push(Excluded {
                    component: n,
                    reason: reason.unwrap_or("no_basis"),
                });
                continue;
            };
            let number = |v: &Option<String>, missing: f64| {
                v.as_deref().and_then(|v| v.parse().ok()).unwrap_or(missing)
            };
            let id = format!("c{}", n + 1);
            if bounds.min.is_none()
                || bounds.max.is_none()
                || !bounds.min_inclusive
                || !bounds.max_inclusive
            {
                draft.widened.push(id.clone());
            }
            draft.components.push(Component {
                id,
                name: c.name.clone(),
                cas: c.cas.value.clone(),
                identity_note: String::new(),
                concentration: Concentration {
                    min: number(&bounds.min, 0.0),
                    max: number(&bounds.max, 100.0),
                    basis,
                },
                references: c
                    .sources
                    .iter()
                    .map(|s| Reference {
                        source_id: "original".into(),
                        locator: s.location.clone(),
                    })
                    .collect(),
            });
        }
        draft
    }
}
