use clap::Args;
use std::path::{Path, PathBuf};

#[derive(Args, Debug)]
pub struct Options {
    /// Local structured SDS JSON, or - for stdin.
    input: PathBuf,
    /// Emit a schema-checked JSON roundtrip instead of the consistency report.
    #[arg(long, conflicts_with_all = ["compare", "strict"])]
    roundtrip: bool,
    /// Newer revision of the input document; emit the differences.
    #[arg(long, conflicts_with = "strict")]
    compare: Option<PathBuf>,
    /// Exit unsuccessfully unless every check passed.
    #[arg(long)]
    strict: bool,
    /// Check identities and screen the components against the Japanese lists.
    #[arg(long, requires = "as_of", conflicts_with_all = ["roundtrip", "compare", "strict", "impact"])]
    screen: bool,
    /// The input is the text of a supplier's SDS (for example from
    /// `pdftotext -layout`). Read its composition section; what cannot be
    /// assigned is listed, not dropped.
    #[arg(long, conflicts_with_all = ["roundtrip", "compare", "strict", "screen", "impact", "from_mhlw", "to_mhlw", "us49", "check_statements", "fill_statements"])]
    extract: bool,
    /// Date for --screen and for the identity check of --extract, YYYY-MM-DD.
    #[arg(long)]
    as_of: Option<String>,
    /// Add display names of the laws to the --screen report: ja, en, zh-cn,
    /// zh-tw or ko.
    #[arg(long, requires = "screen")]
    lang: Option<chemilva_regulatory::Lang>,
    /// Previous and current registry snapshot files. The input is then JSONL,
    /// one document per line.
    #[arg(long, num_args = 2, value_names = ["PREVIOUS", "CURRENT"],
          conflicts_with_all = ["roundtrip", "compare", "strict"])]
    impact: Option<Vec<PathBuf>>,
    /// Compare section 14 with the US Hazardous Materials Table.
    #[arg(long, conflicts_with_all = ["roundtrip", "compare", "strict", "screen", "impact", "from_mhlw", "to_mhlw"])]
    us49: bool,
    /// The input is MHLW SDS exchange-format JSON. Prints the document; what
    /// was kept only as text, or assumed, goes to standard error.
    #[arg(long, conflicts_with_all = ["roundtrip", "compare", "strict", "screen", "impact"])]
    from_mhlw: bool,
    /// Source record (JSON file) of the MHLW data, for --from-mhlw.
    #[arg(long, requires = "from_mhlw")]
    source: Option<PathBuf>,
    /// Write the document as MHLW exchange-format JSON. What the format cannot
    /// carry goes to standard error.
    #[arg(long, conflicts_with_all = ["roundtrip", "compare", "strict", "screen", "impact", "from_mhlw"])]
    to_mhlw: bool,
    /// The input is MHLW exchange-format JSON. Compare its H and P statement
    /// texts with the published wording in this language.
    #[arg(long, value_name = "LANG",
          conflicts_with_all = ["roundtrip", "compare", "strict", "screen", "impact", "from_mhlw", "to_mhlw", "us49"])]
    check_statements: Option<String>,
    /// The input is MHLW exchange-format JSON. Print it with the published
    /// wording as the text of each H and P code, to render it in this language.
    #[arg(long, value_name = "LANG",
          conflicts_with_all = ["roundtrip", "compare", "strict", "screen", "impact", "from_mhlw", "to_mhlw", "us49", "check_statements"])]
    fill_statements: Option<String>,
}

fn load(path: &Path) -> Result<chemilva_sds::StructuredDocument, String> {
    chemilva_sds::StructuredDocument::from_json(&read(path)?).map_err(|e| e.to_string())
}

fn read(path: &Path) -> Result<String, String> {
    crate::read_argument(path)
}

/// One JSON line per affected component or unreadable document, after the list
/// of changes. Documents are processed one at a time.
fn impact(input: &Path, previous: &Path, current: &Path) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    let changes = chemilva_sds::RuleChanges::from_json(&read(previous)?, &read(current)?)
        .map_err(|e| e.to_string())?;
    let reader: Box<dyn BufRead> = if input.as_os_str() == "-" {
        Box::new(BufReader::new(std::io::stdin()))
    } else {
        let file = std::fs::File::open(input).map_err(|e| e.to_string())?;
        Box::new(BufReader::new(file))
    };
    let mut out = std::io::stdout().lock();
    let head = serde_json::json!({"changes": changes.changes, "manual": changes.manual});
    writeln!(out, "{head}").map_err(|e| e.to_string())?;
    let mut failed = false;
    for (index, line) in reader.lines().enumerate() {
        let line = line.map_err(|e| e.to_string())?;
        if line.trim().is_empty() {
            continue;
        }
        let rows = match chemilva_sds::StructuredDocument::from_json(&line) {
            Ok(document) => serde_json::to_value(changes.affects(&document)),
            Err(e) => {
                failed = true;
                Ok(serde_json::json!([{"error": e.to_string()}]))
            }
        };
        for row in rows
            .map_err(|e| e.to_string())?
            .as_array()
            .into_iter()
            .flatten()
        {
            let row = serde_json::json!({"line": index + 1, "result": row});
            writeln!(out, "{row}").map_err(|e| e.to_string())?;
        }
    }
    if failed {
        return Err("some SDS lines could not be read; see the output".into());
    }
    Ok(())
}

fn from_mhlw(input: &Path, source: Option<&Path>) -> Result<(), String> {
    let source = source
        .map(|p| serde_json::from_str(&read(p)?).map_err(|e| e.to_string()))
        .transpose()?;
    let found = chemilva_sds::from_mhlw(&read(input)?, source).map_err(|e| e.to_string())?;
    let report = serde_json::json!({"text_only": found.text_only, "assumed": found.assumed});
    eprintln!("{report}");
    let document = found.document.to_json().map_err(|e| e.to_string())?;
    crate::write_output(None, &document)
}

fn to_mhlw(input: &Path) -> Result<(), String> {
    let written = chemilva_sds::to_mhlw(&load(input)?).map_err(|e| e.to_string())?;
    let report = serde_json::json!({"not_written": written.not_written});
    eprintln!("{report}");
    crate::write_output(None, &written.json)
}

/// `law_labels`: the display name of every law the screening report mentions.
fn add_law_labels(text: &str, lang: chemilva_regulatory::Lang) -> Result<String, String> {
    let mut report: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let mut names = serde_json::Map::new();
    let mut stack = vec![&report];
    while let Some(value) = stack.pop() {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(code) = map.get("law").and_then(|v| v.as_str())
                    && let Some(name) = chemilva_regulatory::label(code, lang)
                {
                    names.insert(code.into(), name.into());
                }
                stack.extend(map.values());
            }
            serde_json::Value::Array(items) => stack.extend(items),
            _ => {}
        }
    }
    report["law_labels"] = names.into();
    serde_json::to_string_pretty(&report).map_err(|e| e.to_string())
}

pub fn run(o: Options) -> Result<(), String> {
    if let Some([previous, current]) = o.impact.as_deref() {
        return impact(&o.input, previous, current);
    }
    if o.extract {
        let input = read(&o.input)?;
        // JSON with positioned words or lines; anything else is the SDS text.
        if input.trim_start().starts_with('{') {
            let text = chemilva_sds::extract_json(&input, o.as_of.as_deref())
                .map_err(|e| e.to_string())?;
            let value: serde_json::Value =
                serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
            return crate::write_output(None, &text);
        }
        let lines = chemilva_sds::lines_from_text(&input);
        let as_of = o
            .as_of
            .as_deref()
            .map(str::parse)
            .transpose()
            .map_err(|e: chemilva_sds::Error| e.to_string())?;
        let found = chemilva_sds::extract(&lines, as_of.as_ref()).map_err(|e| e.to_string())?;
        let mut value = serde_json::to_value(&found).map_err(|e| e.to_string())?;
        value["draft"] = serde_json::to_value(found.draft()).map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(&value).map_err(|e| e.to_string())?;
        return crate::write_output(None, &text);
    }
    if o.as_of.is_some() && !o.screen {
        return Err("--as-of needs --screen or --extract".into());
    }
    if o.screen {
        let as_of = o.as_of.as_deref().unwrap_or_default();
        let text = chemilva_sds::screen_json(&read(&o.input)?, as_of).map_err(|e| e.to_string())?;
        let text = match o.lang {
            Some(lang) => add_law_labels(&text, lang)?,
            None => text,
        };
        return crate::write_output(None, &text);
    }
    if o.us49 {
        let check = chemilva_sds::check_us49(&load(&o.input)?);
        let text = serde_json::to_string_pretty(&check).map_err(|e| e.to_string())?;
        return crate::write_output(None, &text);
    }
    if o.from_mhlw {
        return from_mhlw(&o.input, o.source.as_deref());
    }
    if o.to_mhlw {
        return to_mhlw(&o.input);
    }
    if let Some(lang) = &o.check_statements {
        let checks = chemilva_sds::check_statement_texts(&read(&o.input)?, lang)
            .map_err(|e| e.to_string())?;
        let text = serde_json::to_string_pretty(&checks).map_err(|e| e.to_string())?;
        return crate::write_output(None, &text);
    }
    if let Some(lang) = &o.fill_statements {
        let text = chemilva_sds::with_published_statements(&read(&o.input)?, lang)
            .map_err(|e| e.to_string())?;
        let unfilled: Vec<String> = chemilva_sds::check_statement_texts(&text, lang)
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|c| c.unfilled)
            .map(|c| c.code)
            .collect();
        if !unfilled.is_empty() {
            eprintln!("to complete by hand: {}", unfilled.join(", "));
        }
        return crate::write_output(None, &text);
    }
    let d = load(&o.input)?;
    if o.roundtrip {
        return crate::write_output(None, &d.to_json().map_err(|e| e.to_string())?);
    }
    if let Some(newer) = &o.compare {
        let diff = chemilva_sds::compare_structured(&d, &load(newer)?);
        let text = serde_json::to_string_pretty(&diff).map_err(|e| e.to_string())?;
        return crate::write_output(None, &text);
    }
    let review = d.review();
    let text = serde_json::to_string_pretty(&review).map_err(|e| e.to_string())?;
    crate::write_output(None, &text)?;
    if !review.report.consistent {
        return Err("SDS consistency errors; inspect JSON report".into());
    }
    if o.strict && review.status != chemilva_sds::CheckStatus::Passed {
        return Err("SDS checks did not all pass; inspect JSON report".into());
    }
    Ok(())
}

/// Print the per-area report and return the exit status: 0 passed, 1 failed,
/// 3 needs review or not evaluated. Input and parse errors are `Err` (2).
/// Only the `chemilva` binary offers this; `chematic sds` is unchanged.
pub fn run_detailed(o: Options) -> Result<i32, String> {
    if o.roundtrip {
        return Err("--detailed cannot be combined with --roundtrip".into());
    }
    if o.compare.is_some() || o.strict {
        return Err("--detailed cannot be combined with --compare or --strict".into());
    }
    let report = load(&o.input)?.validate_detailed();
    crate::write_output(
        None,
        &serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
    )?;
    Ok(match report.outcome {
        chemilva_sds::Outcome::Passed => 0,
        chemilva_sds::Outcome::Failed => 1,
        _ => 3,
    })
}
