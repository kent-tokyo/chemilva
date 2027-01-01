//! Small JSON helpers: strict parsing, taking mapped items out of the source
//! tree and listing what is left.
use super::MhlwItem;
use crate::Error;
use serde::de::{Deserialize, Deserializer, MapAccess, SeqAccess, Visitor};
use serde_json::{Map, Value, map::Entry, value::RawValue};
use std::fmt::Write;
use std::{collections::BTreeMap, fmt};

pub(super) fn fail(e: impl fmt::Display) -> Error {
    Error(e.to_string())
}

/// A [`Value`] that rejects repeated member names, which would otherwise hide
/// all but one of the values.
struct Strict(Value);

impl<'de> Deserialize<'de> for Strict {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Strict;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON")
            }
            fn visit_bool<E>(self, v: bool) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_i64<E>(self, v: i64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_u64<E>(self, v: u64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_f64<E>(self, v: f64) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_str<E>(self, v: &str) -> Result<Strict, E> {
                Ok(Strict(v.into()))
            }
            fn visit_unit<E>(self) -> Result<Strict, E> {
                Ok(Strict(Value::Null))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Strict, A::Error> {
                let mut out = Vec::new();
                while let Some(Strict(v)) = seq.next_element()? {
                    out.push(v);
                }
                Ok(Strict(out.into()))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Strict, A::Error> {
                let mut out = Map::new();
                while let Some((key, Strict(v))) = map.next_entry::<String, Strict>()? {
                    match out.entry(key) {
                        Entry::Vacant(slot) => {
                            slot.insert(v);
                        }
                        Entry::Occupied(slot) => {
                            let key = slot.key();
                            return Err(serde::de::Error::custom(format!("duplicate field {key}")));
                        }
                    }
                }
                Ok(Strict(out.into()))
            }
        }
        d.deserialize_any(Read)
    }
}

/// The source tree and the untouched text of each top-level member.
pub(super) fn parse(text: &str) -> Result<(Value, BTreeMap<String, &RawValue>), Error> {
    let Strict(tree) = serde_json::from_str(text).map_err(fail)?;
    if !tree.is_object() {
        return Err(Error("MHLW SDS data must be a JSON object".into()));
    }
    Ok((tree, serde_json::from_str(text).map_err(fail)?))
}

/// Remove the member at a `/`-separated path. A list element is blanked, so
/// that the others keep their positions.
pub(super) fn take(v: &mut Value, path: &str) -> Option<Value> {
    let (parent, key) = match path.rsplit_once('/') {
        Some((parent, key)) => (get_mut(v, parent)?, key),
        None => (v, path),
    };
    if let Value::Array(a) = parent {
        let element = a.get_mut(key.parse::<usize>().ok()?)?;
        return Some(std::mem::take(element));
    }
    parent.as_object_mut()?.remove(key)
}

/// Remove and return a non-blank string; other values stay in place.
pub(super) fn string(v: &mut Value, path: &str) -> Option<String> {
    let found = get(v, path)?.as_str()?;
    if found.trim().is_empty() {
        return None;
    }
    take(v, path)?.as_str().map(str::to_string)
}

/// Remove and return a list made only of strings.
pub(super) fn strings(v: &mut Value, path: &str) -> Vec<String> {
    let all_text = get(v, path)
        .and_then(Value::as_array)
        .is_some_and(|a| a.iter().all(Value::is_string));
    if !all_text {
        return Vec::new();
    }
    take(v, path)
        .and_then(|a| serde_json::from_value(a).ok())
        .unwrap_or_default()
}

/// Number of elements of the list at `path`.
pub(super) fn count(v: &Value, path: &str) -> usize {
    get(v, path).and_then(Value::as_array).map_or(0, Vec::len)
}

/// The value at a `/`-separated path. Unlike [`Value::pointer`], nothing is
/// unescaped, so nothing is allocated; the paths are member names of the format,
/// none of which holds `~` or `/`.
pub(super) fn get<'a>(v: &'a Value, path: &str) -> Option<&'a Value> {
    path.split('/').try_fold(v, |v, key| match v {
        Value::Object(o) => o.get(key),
        Value::Array(a) => a.get(index(key)?),
        _ => None,
    })
}

fn get_mut<'a>(v: &'a mut Value, path: &str) -> Option<&'a mut Value> {
    path.split('/').try_fold(v, |v, key| match v {
        Value::Object(o) => o.get_mut(key),
        Value::Array(a) => a.get_mut(index(key)?),
        _ => None,
    })
}

/// A list position as a pointer writes it: digits, without a leading zero.
fn index(key: &str) -> Option<usize> {
    let digits = key.bytes().all(|b| b.is_ascii_digit());
    (digits && !(key.len() > 1 && key.starts_with('0')))
        .then(|| key.parse().ok())
        .flatten()
}

/// Every remaining scalar, by dotted path.
pub(super) fn leaves(v: &Value, path: &str, out: &mut Vec<MhlwItem>) {
    walk(v, &mut path.to_string(), out);
}

/// `path` is shared by the whole walk and left as it was found.
fn walk(v: &Value, path: &mut String, out: &mut Vec<MhlwItem>) {
    let length = path.len();
    let mut child = |key: &dyn fmt::Display, v: &Value, out: &mut Vec<MhlwItem>| {
        if length > 0 {
            path.push('.');
        }
        // Writing to a string cannot fail.
        let _ = write!(path, "{key}");
        walk(v, path, out);
        path.truncate(length);
    };
    match v {
        Value::Object(o) => o.iter().for_each(|(k, v)| child(k, v, out)),
        Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| child(&i, v, out)),
        Value::Null => {}
        Value::String(s) if s.trim().is_empty() => {}
        Value::String(s) => out.push(MhlwItem {
            path: path.clone(),
            value: s.clone(),
        }),
        other => out.push(MhlwItem {
            path: path.clone(),
            value: other.to_string(),
        }),
    }
}

#[cfg(test)]
mod strict_tests {
    use super::*;

    #[test]
    fn strict_parse_keeps_every_json_type() {
        let (tree, raw) = parse(r#"{"a":[null,true,-1,2,1.5,"s",{}]}"#).unwrap();
        assert_eq!(
            tree["a"],
            serde_json::json!([null, true, -1, 2, 1.5, "s", {}])
        );
        assert!(raw.contains_key("a"));
    }

    #[test]
    fn repeated_names_and_non_objects_are_refused() {
        assert!(
            parse(r#"{"a":1,"a":2}"#)
                .unwrap_err()
                .0
                .contains("duplicate field a")
        );
        assert!(
            parse("[1]")
                .unwrap_err()
                .0
                .contains("must be a JSON object")
        );
        assert!(parse("{").is_err());
    }

    #[test]
    fn taking_by_path() {
        let mut v = serde_json::json!({"a":{"l":["x"," "]},"b":" "});
        assert_eq!(take(&mut v, "a/l/0"), Some("x".into()));
        assert_eq!(v["a"]["l"][0], Value::Null);
        assert_eq!(take(&mut v, "a/l/9"), None);
        assert_eq!(take(&mut v, "a/l/x"), None);
        assert_eq!(take(&mut v, "missing/x"), None);
        assert_eq!(string(&mut v, "b"), None);
    }
}
