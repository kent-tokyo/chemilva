//! The period for which a bundled edition of a notice applies.
use chemilva_core::{Date, Error};
use serde::Serialize;

/// The days on which a bundled edition applies, both ends included.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[non_exhaustive]
pub struct Edition {
    pub effective_from: Date,
    /// `None` while no later edition is known to replace it.
    pub effective_until: Option<Date>,
}

impl Edition {
    pub(crate) fn new(from: &str, until: Option<&str>) -> Self {
        let date = |s: &str| s.parse().expect("edition dates are valid");
        Self {
            effective_from: date(from),
            effective_until: until.map(date),
        }
    }

    /// Whether the edition applies on `date`.
    pub fn applies_on(&self, date: &Date) -> bool {
        *date >= self.effective_from && self.effective_until.as_ref().is_none_or(|u| date <= u)
    }

    /// An error where the edition does not apply on `date`: an empty result
    /// would read as "not in the list".
    pub(crate) fn require(&self, date: &Date) -> Result<(), Error> {
        if self.applies_on(date) {
            return Ok(());
        }
        let until = self
            .effective_until
            .as_ref()
            .map_or_else(|| "further notice".into(), ToString::to_string);
        Err(Error(format!(
            "no bundled edition applies on {date}: the list covers {} to {until}",
            self.effective_from
        )))
    }
}

/// Take the optional `as_of` date out of a JSON request.
pub(crate) fn split_as_of(request_json: &str) -> Result<(Option<Date>, serde_json::Value), Error> {
    let mut value: serde_json::Value =
        serde_json::from_str(request_json).map_err(|e| Error(e.to_string()))?;
    let as_of = match value.as_object_mut().and_then(|map| map.remove("as_of")) {
        None | Some(serde_json::Value::Null) => None,
        Some(date) => Some(serde_json::from_value(date).map_err(|e| Error(format!("as_of: {e}")))?),
    };
    Ok((as_of, value))
}
