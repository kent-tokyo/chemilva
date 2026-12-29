use chemilva_ghs::{Signal, sds_heading, signal_word, statement};
use clap::Args;
use serde_json::{Map, Value, json};

#[derive(Args, Debug)]
pub struct Options {
    /// Hazard or precautionary codes, for example H225 or P305+P351+P338.
    codes: Vec<String>,
    /// bg, cs, da, de, el, en, es, et, fi, fr, ga, hr, hu, it, ja, lt, lv, mt,
    /// nl, pl, pt, ro, sk, sl or sv.
    #[arg(long)]
    lang: String,
    /// SDS section or subsection number, for example 2 or 2.2 (EU languages).
    #[arg(long)]
    heading: Vec<String>,
}

/// One JSON object with the published texts; a text the sources do not give is
/// `null`.
pub fn run(o: Options) -> Result<(), String> {
    let mut statements = Map::new();
    let mut headings = Map::new();
    for code in &o.codes {
        let text = statement(code, &o.lang).map_err(|e| e.to_string())?;
        statements.insert(code.clone(), json!(text));
    }
    for number in &o.heading {
        let text = sds_heading(number, &o.lang).map_err(|e| e.to_string())?;
        headings.insert(number.clone(), json!(text));
    }
    let word = |s| {
        signal_word(s, &o.lang)
            .map(|w| json!(w))
            .map_err(|e| e.to_string())
    };
    let report: Value = json!({
        "lang": o.lang.to_ascii_lowercase(),
        "statements": statements,
        "headings": headings,
        "signal_words": {"danger": word(Signal::Danger)?, "warning": word(Signal::Warning)?},
    });
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    crate::write_output(None, &text)
}
