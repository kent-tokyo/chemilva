use chemilva_ghs::{
    Signal, check_label_json, check_sds_headings, detect_language, heading_source, label_json,
    sds_heading, signal_word, statement, statement_source,
};
use clap::Args;
use serde_json::{Map, Value, json};

#[derive(Args, Debug)]
pub struct Options {
    /// Hazard or precautionary codes, for example H225 or P305+P351+P338.
    codes: Vec<String>,
    /// bg, cs, da, de, el, en, es, et, fi, fr, ga, hr, hu, it, ja, ko, lt, lv,
    /// mt, nl, pl, pt, ro, sk, sl, sv or zh-tw.
    #[arg(long, required_unless_present_any = ["detect_language", "label", "check_label"])]
    lang: Option<String>,
    /// Instead, tell the language of an SDS text file (- for stdin) from its
    /// section titles or writing system.
    #[arg(long, value_name = "FILE", conflicts_with_all = ["codes", "lang", "heading"])]
    detect_language: Option<std::path::PathBuf>,
    /// Instead, list which of the 16 section titles of --lang a text file prints.
    #[arg(long, value_name = "FILE", conflicts_with_all = ["codes", "heading", "detect_language"])]
    check_headings: Option<std::path::PathBuf>,
    /// Instead, assemble label elements from a JSON request (- for stdin):
    /// classifications, hazard_statements, precautionary_statements, languages
    /// and rules (clp or un).
    #[arg(long, value_name = "FILE", conflicts_with_all = ["codes", "lang", "heading", "detect_language", "check_headings"])]
    label: Option<std::path::PathBuf>,
    /// Instead, check a printed label against its declarations, from a JSON
    /// request (- for stdin) with `elements` (as for --label) and `printed`.
    #[arg(long, value_name = "FILE", conflicts_with_all = ["codes", "lang", "heading", "detect_language", "check_headings", "label"])]
    check_label: Option<std::path::PathBuf>,
    /// SDS section or subsection number, for example 2 or 2.2.
    #[arg(long)]
    heading: Vec<String>,
}

/// One JSON object with the published texts; a text the sources do not give is
/// `null`.
pub fn run(o: Options) -> Result<(), String> {
    if let Some(path) = &o.detect_language {
        let text = crate::read_argument(path)?;
        let found = detect_language(&text);
        let report = json!({
            "lang": found.as_ref().map(|d| d.language),
            "evidence": found.as_ref().map(|d| d.evidence),
            "headings_matched": found.as_ref().map(|d| d.headings_matched),
            "also": found.map(|d| d.also),
        });
        return crate::write_output(None, &report.to_string());
    }
    if let Some(path) = &o.label {
        let report = label_json(&crate::read_argument(path)?).map_err(|e| e.to_string())?;
        return crate::write_output(None, &report);
    }
    if let Some(path) = &o.check_label {
        let report = check_label_json(&crate::read_argument(path)?).map_err(|e| e.to_string())?;
        return crate::write_output(None, &report);
    }
    let lang = o.lang.unwrap_or_default();
    if let Some(path) = &o.check_headings {
        let text = crate::read_argument(path)?;
        let check = check_sds_headings(&text, &lang).map_err(|e| e.to_string())?;
        let report = serde_json::to_string(&check).map_err(|e| e.to_string())?;
        return crate::write_output(None, &report);
    }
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
        "source": statement_source(&lang).map_err(|e| e.to_string())?,
        "heading_source": heading_source(&lang).map_err(|e| e.to_string())?,
    });
    let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
    crate::write_output(None, &text)
}
