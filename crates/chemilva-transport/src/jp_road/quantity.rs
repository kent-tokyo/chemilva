use chemilva_core::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};

/// A non-negative amount with at most six fractional digits (kg or litres).
/// JSON is a decimal string, so no rounding can move a load across a limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Amount(u64);

impl Amount {
    pub(crate) const SCALE: u64 = 1_000_000;
    pub(crate) fn micros(self) -> u64 {
        self.0
    }
}

impl FromStr for Amount {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        let (whole, frac) = s.split_once('.').unwrap_or((s, ""));
        let digits = |p: &str| p.bytes().all(|b| b.is_ascii_digit());
        if whole.is_empty()
            || !digits(whole)
            || !digits(frac)
            || frac.len() > 6
            || (s.contains('.') && frac.is_empty())
        {
            return Err(Error(
                "quantity must be an unsigned decimal with at most 6 fractional digits".into(),
            ));
        }
        let whole: u64 = whole
            .parse()
            .map_err(|_| Error("quantity too large".into()))?;
        let frac: u64 = if frac.is_empty() {
            0
        } else {
            frac.parse::<u64>()
                .map_err(|_| Error("invalid quantity".into()))?
                * 10u64.pow(6 - frac.len() as u32)
        };
        whole
            .checked_mul(Self::SCALE)
            .and_then(|n| n.checked_add(frac))
            // 10^12 kg or litres keeps every later sum inside u128.
            .filter(|&n| n <= 1_000_000_000_000 * Self::SCALE)
            .map(Self)
            .ok_or_else(|| Error("quantity too large".into()))
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (whole, frac) = (self.0 / Self::SCALE, self.0 % Self::SCALE);
        if frac == 0 {
            write!(f, "{whole}")
        } else {
            write!(f, "{whole}.{}", format!("{frac:06}").trim_end_matches('0'))
        }
    }
}

impl Serialize for Amount {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
