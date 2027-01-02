//! Schema version 2: the version 1 document plus structured `details` for
//! sections 1, 2, 3, 14 and 15. Version 1 input is read unchanged.
mod checks;
mod diff;
mod labels;
mod model;
mod values;

pub use diff::compare_structured;
pub use model::*;

pub(crate) fn details_checks(d: &Document, x: &Details, r: &mut ValidationReport) {
    checks::details(d, x, r);
}

use crate::{Document, Error, Review, ValidationReport};
use serde::de::{Deserializer, MapAccess, Visitor};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fmt};

/// A [`Document`] with its structured details.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct StructuredDocument {
    pub document: Document,
    pub details: Details,
}

/// Top-level members kept as source text, so that concentration precision is
/// still checked by [`Document`]. Duplicate keys are rejected.
struct Members(BTreeMap<String, Box<RawValue>>);

impl<'de> serde::Deserialize<'de> for Members {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Members;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an SDS document object")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Members, A::Error> {
                let mut members = BTreeMap::new();
                while let Some((key, value)) = map.next_entry::<String, Box<RawValue>>()? {
                    if members.insert(key.clone(), value).is_some() {
                        return Err(serde::de::Error::custom(format!("duplicate field {key}")));
                    }
                }
                Ok(Members(members))
            }
        }
        d.deserialize_map(Read)
    }
}

fn fail(e: impl fmt::Display) -> Error {
    Error(e.to_string())
}

/// The top-level members of an object written by `to_string_pretty`, whose keys
/// hold nothing to escape: each starts a line indented by two spaces, which no
/// deeper line and no string does.
fn top_members(pretty: &str) -> Option<BTreeMap<&str, &str>> {
    let body = pretty.strip_prefix("{\n  \"")?.strip_suffix("\n}")?;
    body.split(",\n  \"")
        .map(|member| member.split_once("\": "))
        .collect()
}

fn raw(text: &str) -> Result<Box<RawValue>, Error> {
    RawValue::from_string(text.into()).map_err(fail)
}

impl StructuredDocument {
    pub fn new(document: Document, details: Details) -> Self {
        Self { document, details }
    }

    /// Read schema version 1 or 2. `details` requires version 2.
    pub fn from_json(json: &str) -> Result<Self, Error> {
        let Members(mut members) = serde_json::from_str(json).map_err(fail)?;
        let details = members.remove("details");
        let version = members.get("schema_version").map(|v| v.get().to_string());
        if details.is_none() && version.as_deref() != Some("2") {
            // Parse the original text so error positions refer to it.
            return Ok(Self::new(Document::from_json(json)?, Details::default()));
        }
        if version.as_deref() == Some("2") {
            members.insert("schema_version".into(), raw("1")?);
        } else if details.is_some() {
            return Err(Error("SDS details require schema_version 2".into()));
        }
        let base = serde_json::to_string(&members).map_err(fail)?;
        let details = match details {
            Some(text) => serde_json::from_str(text.get()).map_err(fail)?,
            None => Details::default(),
        };
        Ok(Self::new(Document::from_json(&base)?, details))
    }

    /// Version 1 JSON when there are no details, otherwise version 2.
    pub fn to_json(&self) -> Result<String, Error> {
        if self.details.is_empty() {
            return self.document.to_json();
        }
        let document = self.document.to_json()?;
        let mut members = top_members(&document)
            .ok_or_else(|| Error("the document was not written as an object".into()))?;
        if self.document.schema_version == 1 {
            members.insert("schema_version", "2");
        }
        let details = serde_json::to_string(&self.details).map_err(fail)?;
        members.insert("details", &details);
        let mut json = String::with_capacity(document.len() + details.len() + 32);
        json.push('{');
        for (i, (key, value)) in members.into_iter().enumerate() {
            json.push_str(if i == 0 { "\n  \"" } else { ",\n  \"" });
            json.push_str(key);
            json.push_str("\": ");
            json.push_str(value);
        }
        json.push_str("\n}");
        Ok(json)
    }

    /// Version 1 checks followed by the checks across sections.
    pub fn validate(&self) -> ValidationReport {
        let mut report = self.document.validate();
        checks::details(&self.document, &self.details, &mut report);
        report
    }

    /// [`Document::validate_detailed`] with the checks across sections.
    pub fn validate_detailed(&self) -> crate::DetailedReport {
        crate::detailed::build(&self.document, Some(&self.details))
    }

    pub fn review(&self) -> Review {
        let unclassified = !self.details.unclassified_values.is_empty();
        crate::review::build(&self.document, self.validate(), unclassified)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_are_split_where_the_writer_put_them() {
        let value = serde_json::json!({
            "b": {"x": [1, {"y": ",\n  \"not a member\": 1"}]},
            "a": "}\n}",
            "c": [],
        });
        let pretty = serde_json::to_string_pretty(&value).unwrap();
        let members = top_members(&pretty).unwrap();
        assert_eq!(members.keys().copied().collect::<Vec<_>>(), ["a", "b", "c"]);
        for (key, text) in members {
            let read: serde_json::Value = serde_json::from_str(text).unwrap();
            assert_eq!(read, value[key]);
        }
    }
}
