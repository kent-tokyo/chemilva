use chemilva_core::Error;
use serde::{Deserialize, Serialize, Serializer};
use std::{fmt, str::FromStr};

/// The level of a tariff code. The first three are international (HS); the
/// nine-digit statistical code is national and differs by trade direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Chapter,
    Heading,
    Subheading,
    Statistical,
}

/// A 2, 4, 6 or 9 digit code, stored without punctuation.
// Held in place, so a table of codes allocates none. The digits are padded with
// zeros, which sorts them as their text does.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Code {
    digits: [u8; 9],
    len: u8,
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Code").field(&self.as_str()).finish()
    }
}

impl Code {
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.digits[..usize::from(self.len)]).expect("ASCII digits")
    }

    /// The first `len` digits.
    fn prefix(&self, len: usize) -> Code {
        let mut digits = [0; 9];
        digits[..len].copy_from_slice(&self.digits[..len]);
        Code {
            digits,
            len: len as u8,
        }
    }

    pub fn level(&self) -> Level {
        match self.len {
            2 => Level::Chapter,
            4 => Level::Heading,
            6 => Level::Subheading,
            _ => Level::Statistical,
        }
    }

    /// The two-digit chapter.
    pub fn chapter(&self) -> &str {
        &self.as_str()[..2]
    }

    /// The next level up, `None` for a chapter.
    pub fn parent(&self) -> Option<Code> {
        let len = match self.len {
            4 => 2,
            6 => 4,
            9 => 6,
            _ => return None,
        };
        Some(self.prefix(len))
    }
}

/// Accepts `29`, `29.14`, `2914.11`, `2914.11-000` and the same digits alone.
impl FromStr for Code {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        let s = s.trim();
        let invalid = || Error(format!("invalid HS or statistical code: {s}"));
        let mut digits = [0; 9];
        let mut len = 0;
        for (i, c) in s.chars().enumerate() {
            match c {
                '0'..='9' if len < 9 => {
                    digits[len] = c as u8;
                    len += 1;
                }
                // Punctuation is only accepted where the tariff prints it.
                '.' if i == 2 || i == 4 => {}
                '-' | ' ' if len == 6 => {}
                _ => return Err(invalid()),
            }
        }
        if matches!(len, 2 | 4 | 6 | 9) {
            Ok(Self {
                digits,
                len: len as u8,
            })
        } else {
            Err(invalid())
        }
    }
}

impl fmt::Display for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for Code {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for Code {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Text;
        impl serde::de::Visitor<'_> for Text {
            type Value = Code;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<Code, E> {
                s.parse().map_err(E::custom)
            }
        }
        deserializer.deserialize_str(Text)
    }
}
