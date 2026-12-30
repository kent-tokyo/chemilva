//! Compare a label as it will be printed with the elements its declarations
//! call for: pictograms, signal word, statements, product identifier and
//! supplier (CLP Article 17, UN GHS 1.4.10.5.2). Package quantity, UFI, sizes
//! and layout are not checked.

use crate::label::{IssueSeverity, LabelIssue, LabelStatement, clean_code, issue};
use crate::statements::fills_blanks;
use crate::{Error, Label, LabelRequest, LabelStatus, has_blank, label, same_statement_text};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintedSupplier {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub telephone: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintedStatement {
    pub code: String,
    #[serde(default)]
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintedText {
    pub language: String,
    #[serde(default)]
    pub signal_word: Option<String>,
    #[serde(default)]
    pub hazard_statements: Vec<PrintedStatement>,
    #[serde(default)]
    pub precautionary_statements: Vec<PrintedStatement>,
}

/// What is on the label, for example after editing it on screen.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PrintedLabel {
    /// GHS pictogram codes.
    #[serde(default)]
    pub pictograms: Vec<String>,
    #[serde(default)]
    pub product_identifier: String,
    #[serde(default)]
    pub supplier: PrintedSupplier,
    #[serde(default)]
    pub texts: Vec<PrintedText>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelCheckRequest {
    /// The declarations, as for [`label`].
    pub elements: LabelRequest,
    pub printed: PrintedLabel,
}

#[derive(Debug, Clone, Serialize)]
#[non_exhaustive]
pub struct LabelCheck {
    /// `complete` says only that nothing was found by these checks; it is
    /// neither an approval nor proof of compliance.
    pub status: LabelStatus,
    pub issues: Vec<LabelIssue>,
    /// The elements the declarations call for.
    pub label: Label,
}

/// Compare one list of printed statements with the expected one.
fn statements(
    expected: &[LabelStatement],
    printed: &[PrintedStatement],
    lang: &str,
    issues: &mut Vec<LabelIssue>,
) {
    use IssueSeverity::{Error as Fault, Info, Warning};
    let mut add = |severity, code, subject: &str, message: String| {
        issues.push(issue(severity, code, Some(subject), Some(lang), message));
    };
    let printed: Vec<(String, &str)> = printed
        .iter()
        .map(|p| (clean_code(&p.code), p.text.trim()))
        .collect();
    let has = |code: &str| expected.iter().any(|e| e.code == code);
    for e in expected {
        let mut found = false;
        for (_, text) in printed.iter().filter(|(c, _)| *c == e.code) {
            if text.is_empty() {
                continue;
            }
            found = true;
            let code = e.code.as_str();
            match e.text {
                _ if has_blank(text) => add(
                    Fault,
                    "text_unfilled",
                    code,
                    format!("{code}: the printed text has a blank to fill"),
                ),
                None => add(
                    Warning,
                    "text_unverified",
                    code,
                    format!("{code}: no published {lang} text to compare with"),
                ),
                Some(published) if same_statement_text(published, text) => {}
                Some(published) if fills_blanks(published, text) => add(
                    Info,
                    "filled_by_author",
                    code,
                    format!("{code}: blanks filled in by the author"),
                ),
                Some(_) => add(
                    Warning,
                    "text_differs",
                    code,
                    format!("{code}: differs from the published {lang} text"),
                ),
            }
        }
        if !found {
            // CLP Annex III lets these go beside the stronger statement.
            let omissible = (e.code == "H318" && has("H314")) || (e.code == "H400" && has("H410"));
            add(
                if omissible { Info } else { Fault },
                if omissible {
                    "omitted"
                } else {
                    "statement_missing"
                },
                &e.code,
                format!("{}: not printed in {lang}", e.code),
            );
        }
    }
    for (code, _) in &printed {
        if !has(code) {
            add(
                Fault,
                "statement_unexpected",
                code,
                format!("{code}: printed in {lang} but not declared"),
            );
        }
    }
}

/// Check a printed label against the elements of its declarations.
///
/// The findings of [`label`] are included, except its blanks and missing
/// texts, which are judged on the printed wording instead.
pub fn check_label(request: &LabelCheckRequest) -> Result<LabelCheck, Error> {
    use IssueSeverity::{Error as Fault, Warning};
    let label = label(&request.elements)?;
    let printed = &request.printed;
    let mut issues: Vec<LabelIssue> = label
        .issues
        .iter()
        .filter(|i| !matches!(i.code, "text_missing" | "text_unfilled"))
        .cloned()
        .collect();
    let mut add = |severity, code, subject: &str, language: Option<&str>, message: String| {
        issues.push(issue(severity, code, Some(subject), language, message));
    };

    let shown: BTreeSet<String> = printed
        .pictograms
        .iter()
        .map(|p| p.trim().to_ascii_uppercase())
        .collect();
    for &p in &label.pictograms {
        if !shown.contains(p) {
            add(
                Fault,
                "pictogram_missing",
                p,
                None,
                format!("{p} is not shown"),
            );
        }
    }
    for p in &shown {
        let listed = |l: &[crate::OmittedPictogram]| l.iter().any(|o| o.pictogram == p);
        if label.pictograms.contains(&p.as_str()) || listed(&label.optional_pictograms) {
            continue;
        }
        let code = if listed(&label.omitted_pictograms) {
            "pictogram_not_allowed"
        } else {
            "pictogram_unexpected"
        };
        add(Fault, code, p, None, format!("{p} must not be shown"));
    }

    for (field, value, code) in [
        (
            "product_identifier",
            &printed.product_identifier,
            "product_identifier_missing",
        ),
        ("supplier.name", &printed.supplier.name, "supplier_missing"),
        (
            "supplier.address",
            &printed.supplier.address,
            "supplier_missing",
        ),
        (
            "supplier.telephone",
            &printed.supplier.telephone,
            "supplier_missing",
        ),
    ] {
        if value.trim().is_empty() {
            add(Fault, code, field, None, format!("{field} is empty"));
        }
    }

    let mut lines = Vec::new();
    for expected in &label.texts {
        let lang = expected.language.as_str();
        let mut versions = printed
            .texts
            .iter()
            .filter(|t| t.language.eq_ignore_ascii_case(lang));
        let Some(text) = versions.next() else {
            add(
                Fault,
                "language_missing",
                lang,
                Some(lang),
                format!("nothing is printed in {lang}"),
            );
            continue;
        };
        if versions.next().is_some() {
            add(
                Fault,
                "language_repeated",
                lang,
                Some(lang),
                format!("{lang} is given twice"),
            );
        }
        let word = text
            .signal_word
            .as_deref()
            .map(str::trim)
            .filter(|w| !w.is_empty());
        let finding = match (label.signal, expected.signal_word, word) {
            (None, _, Some(_)) => Some((Fault, "signal_word_unexpected", "no signal word applies")),
            (Some(_), _, None) => {
                Some((Fault, "signal_word_missing", "the signal word is missing"))
            }
            (Some(_), None, Some(_)) => Some((
                Warning,
                "text_unverified",
                "no published signal word to compare with",
            )),
            (Some(_), Some(e), Some(w)) if !same_statement_text(e, w) => Some((
                Fault,
                "signal_word_differs",
                "the signal word is not the one that applies",
            )),
            _ => None,
        };
        if let Some((severity, code, message)) = finding {
            add(
                severity,
                code,
                "signal_word",
                Some(lang),
                format!("{lang}: {message}"),
            );
        }
        lines.push((expected, text));
    }
    for text in &printed.texts {
        let lang = text.language.to_ascii_lowercase();
        if !label.texts.iter().any(|t| t.language == lang) {
            add(
                Warning,
                "language_unexpected",
                &lang,
                Some(&lang),
                format!("{lang} is printed but was not asked for"),
            );
        }
    }
    let hazardous = label.texts.iter().any(|t| !t.hazard_statements.is_empty());
    if hazardous
        && label
            .texts
            .iter()
            .all(|t| t.precautionary_statements.is_empty())
    {
        add(
            Warning,
            "no_precautionary_statements",
            "precautionary_statements",
            None,
            "no precautionary statement is chosen".into(),
        );
    }
    for (expected, text) in lines {
        let lang = expected.language.as_str();
        statements(
            &expected.hazard_statements,
            &text.hazard_statements,
            lang,
            &mut issues,
        );
        statements(
            &expected.precautionary_statements,
            &text.precautionary_statements,
            lang,
            &mut issues,
        );
    }

    Ok(LabelCheck {
        status: LabelStatus::of(&issues),
        issues,
        label,
    })
}

/// [`check_label`] on the JSON form of [`LabelCheckRequest`], returning JSON.
pub fn check_label_json(request_json: &str) -> Result<String, Error> {
    let request = serde_json::from_str(request_json).map_err(|e| Error(e.to_string()))?;
    serde_json::to_string(&check_label(&request)?).map_err(|e| Error(e.to_string()))
}
