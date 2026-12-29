use chemilva_ghs::{Signal, detect_sds_language, sds_heading, signal_word, statement};
use clap::Args;
use serde_json::{Map, Value, json};

#[derive(Args, Debug)]
pub struct Options {
    /// Hazard or precautionary codes, for example H225 or P305+P351+P338.
    codes: Vec<String>,
    /// bg, cs, da, de, el, en, es, et, fi, fr, ga, hr, hu, it, ja, lt, lv, mt,
    /// nl, pl, pt, ro, sk, sl or sv.
    #[arg(long, required_unless_present = "detect_language")]
    lang: Option<String>,
    /// Instead, tell the EU language of an SDS text file (- for stdin) from its
    /// section titles.
    #[arg(long, value_name = "FILE", conflicts_with_all = ["codes", "lang", "heading"])]
    detect_language: Option<std::path::PathBuf>,
    /// SDS section or subsection number, for example 2 or 2.2 (EU languages).
    #[arg(long)]
    heading: Vec<String>,
}

/// One JSON object with the published texts; a text the sources do not give is
/// `null`.
pub fn run(o: Options) -> Result<(), String> {
    if let Some(path) = &o.detect_language {
        let text = crate::read_argument(path)?;
        let report = json!({"lang": detect_sds_language(&text)});
        return crate::write_output(None, &report.to_string());
    }
    let lang = o.lang.unwrap_or_default();
    let mut statements = Map::new();
    let mut headings = Map::new();
    for code in &o.codes {
        let text = statement(code, &lang).map_err(|e| e.to_string())?;
        statements.insert(code.clone(), json!(text));
    }
    for number in &o.heading {
        let text = sds_heading(number, &lang).map_err(|e| e.to_string())?;
        headings.insert(number.clone(), json!(text));
    }
    let word = |s| {
        signal_word(s, &lang)
            .map(|w| json!(w))
            .map_err(|e| e.to_string())
    };
    let report: Value = json!({
        "lang": lang.to_ascii_lowercase(),
        "statements": statements,
        "headings": headings,
        "signal_words": {"danger": word(Signal::Danger)?, "warning": word(Signal::Warning)?},
    });
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    crate::write_output(None, &text)
}
