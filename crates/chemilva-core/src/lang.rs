use crate::Error;
use std::str::FromStr;

/// A display language for labels. Results themselves keep their stable codes
/// and the source wording.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Lang {
    #[default]
    Ja,
    En,
    ZhCn,
    ZhTw,
    Ko,
}

impl Lang {
    pub const ALL: [Self; 5] = [Self::Ja, Self::En, Self::ZhCn, Self::ZhTw, Self::Ko];

    /// The entry of a table ordered as [`Lang::ALL`].
    pub fn pick<'a>(self, table: &[&'a str; 5]) -> &'a str {
        table[self as usize]
    }
}

impl FromStr for Lang {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Error> {
        match s.to_ascii_lowercase().as_str() {
            "ja" => Ok(Self::Ja),
            "en" => Ok(Self::En),
            "zh-cn" => Ok(Self::ZhCn),
            "zh-tw" => Ok(Self::ZhTw),
            "ko" => Ok(Self::Ko),
            _ => Err(Error(
                "unknown language; use ja, en, zh-cn, zh-tw or ko".into(),
            )),
        }
    }
}
