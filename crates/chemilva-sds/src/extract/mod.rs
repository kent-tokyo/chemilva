//! Reads section 3 (composition) out of the text of a supplier's SDS.
//!
//! The input is lines with their place in the original, as `pdftotext -layout`
//! or a PDF library gives them; no file is parsed here and nothing is sent
//! anywhere. The reader does not guess. Every non-empty line of the section ends
//! up in exactly one place: the sources of a component, the recognised headings
//! and labels, or `unread`. A result is [`ExtractionStatus::Complete`] only
//! when nothing is left for a person to decide.
mod amount;
mod draft;
mod positioned;
mod sorted;
mod words;

use crate::{Error, IdentityStatus};
pub use amount::{AmountUnit, Bounds};
use chematic_resolver::is_valid_cas;
use chemilva_regulatory::Date;
pub use draft::{Draft, Excluded};
pub use positioned::{
    MIN_CONFIDENCE, Page, Position, Word, extract_pages, lines_from_pages, needs_ocr,
};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use unicode_normalization::{IsNormalized, UnicodeNormalization, is_nfkc_quick};
use words::{WORDS, Words};

const MAX_LINES: usize = 200_000;

/// One line of the original. Cells are separated by tabs or two or more spaces.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Line {
    /// Page, cell or paragraph, as the caller names it.
    pub location: String,
    pub text: String,
}

/// Lines of plain text. A form feed starts a new page.
pub fn lines_from_text(text: &str) -> Vec<Line> {
    text.split('\u{c}')
        .enumerate()
        .flat_map(|(page, body)| {
            body.lines().enumerate().map(move |(n, text)| Line {
                location: format!("p.{} l.{}", page + 1, n + 1),
                text: text.into(),
            })
        })
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ExtractionStatus {
    /// Every line is accounted for and no component needs a decision. This says
    /// nothing about whether the SDS itself is right.
    Complete,
    NeedsReview,
    /// No composition section, or no component in it.
    NoComposition,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CasState {
    Stated,
    /// The check digit does not match. The number is not corrected.
    Invalid,
    Withheld,
    NotStated,
}

#[derive(Debug, Clone, Serialize)]
pub struct CasField {
    pub state: CasState,
    pub value: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConcentrationState {
    Stated,
    /// "Balance", "残部": the rest of the product, not computed here.
    Balance,
    Withheld,
    NotStated,
    Ambiguous,
}

#[derive(Debug, Clone, Serialize)]
pub struct ConcentrationField {
    pub state: ConcentrationState,
    pub bounds: Option<Bounds>,
    pub written: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SourceLine {
    /// Position in the input, from 0.
    pub index: usize,
    pub location: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Identity {
    pub status: IdentityStatus,
    pub findings: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Extracted {
    pub name: String,
    pub cas: CasField,
    pub concentration: ConcentrationField,
    /// Only when a basis date was given.
    pub identity: Option<Identity>,
    pub sources: Vec<SourceLine>,
    /// Why a person has to look; empty when nothing does.
    pub reasons: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Extraction {
    pub status: ExtractionStatus,
    /// Language of the section heading.
    pub language: Option<&'static str>,
    pub product_name: Option<SourceLine>,
    pub section: Option<Span>,
    pub components: Vec<Extracted>,
    /// Headings, captions, other labelled items and page numbers.
    pub recognised: Vec<SourceLine>,
    /// Lines of the section that could not be assigned.
    pub unread: Vec<SourceLine>,
    pub reasons: Vec<&'static str>,
}

/// First and last input line of the composition section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Span {
    pub first: usize,
    pub last: usize,
}

/// NFKC, without work for text that already is in that form, which most
/// lines of an SDS are.
fn nfkc(text: &str) -> Cow<'_, str> {
    if text.is_ascii() || is_nfkc_quick(text.chars()) == IsNormalized::Yes {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfkc().collect())
    }
}

/// NFKC, lowercase, without spaces: the form the word tables are written in.
pub(crate) fn squash(text: &str) -> String {
    let text = nfkc(text);
    if text.is_ascii() {
        // The same characters `char::is_whitespace` takes for spaces.
        text.bytes()
            .filter(|b| !matches!(b, b'\t'..=b'\r' | b' '))
            .map(|b| b.to_ascii_lowercase() as char)
            .collect()
    } else {
        text.chars()
            .filter(|c| !c.is_whitespace())
            .flat_map(char::to_lowercase)
            .collect()
    }
}

/// "1- <   2.5 %" is one amount: a comparator is not cut from its number.
fn push_cell(out: &mut Vec<String>, cell: String) {
    match out.last_mut() {
        Some(last)
            if last.ends_with(['<', '>', '≤', '≥', '≦', '≧'])
                && last.starts_with(|c: char| c.is_ascii_digit() || "<>≤≥≦≧".contains(c))
                && cell.starts_with(|c: char| c.is_ascii_digit()) =>
        {
            last.push(' ');
            last.push_str(&cell);
        }
        _ => out.push(cell),
    }
}

/// Cells of a line, each NFKC-normalised and trimmed.
fn cells(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut spaces = 0;
    for c in text.chars().chain(['\t']) {
        if c == '\t' || c == '|' || (c.is_whitespace() && spaces >= 1) {
            let done: String = nfkc(&cell).trim().into();
            if !done.is_empty() {
                push_cell(&mut out, done);
            }
            cell.clear();
            spaces += 1;
        } else if c.is_whitespace() {
            spaces += 1;
            cell.push(c);
        } else {
            spaces = 0;
            cell.push(c);
        }
    }
    out
}

/// A heading is short and holds the words, with or without its number.
fn heading(squashed: &str, words: &[&str]) -> bool {
    let ascii = squashed.is_ascii();
    squashed.chars().count() <= 90
        && words
            .iter()
            .any(|w| (!ascii || w.is_ascii()) && squashed.contains(w))
}

fn starts_section(text: &str) -> Option<&'static Words> {
    let s = squash(text);
    WORDS.iter().find(|w| heading(&s, w.composition))
}

fn ends_section(text: &str) -> bool {
    let s = squash(text);
    WORDS.iter().any(|w| heading(&s, w.next))
}

/// Find `\d{min,max}` runs joined as CAS (`2-7`-`2`-`1`) or EC (`3`-`3`-`1`)
/// numbers, returning byte ranges.
fn numbers(
    text: &str,
    first: std::ops::RangeInclusive<usize>,
    middle: usize,
) -> Vec<(usize, usize)> {
    let b = text.as_bytes();
    let digits = |mut i: usize| {
        let from = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        (i, i - from)
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if !b[i].is_ascii_digit() || (i > 0 && (b[i - 1] == b'-' || b[i - 1].is_ascii_digit())) {
            i += 1;
            continue;
        }
        let (a, n) = digits(i);
        if first.contains(&n) && b.get(a) == Some(&b'-') {
            let (m, n) = digits(a + 1);
            if n == middle && b.get(m) == Some(&b'-') {
                let (e, n) = digits(m + 1);
                if n == 1 && b.get(e) != Some(&b'-') {
                    out.push((i, e));
                }
            }
        }
        i = a.max(i + 1);
    }
    out
}

fn cas_numbers(text: &str) -> Vec<(usize, usize)> {
    numbers(text, 2..=7, 2)
}

/// Text without EC numbers, Japanese gazette numbers such as `(3)-2` and CAS
/// captions, none of which is an amount.
fn without_other_numbers(text: &str) -> String {
    let mut out = text.to_string();
    for (a, b) in numbers(text, 3..=3, 3).into_iter().rev() {
        out.replace_range(a..b, " ");
    }
    // "2-(8)-319": the digit before the parenthesis belongs to the number too.
    let b = out.as_bytes();
    let drop: Vec<usize> = (1..b.len())
        .filter(|&i| b[i..].starts_with(b"-(") && b[i - 1].is_ascii_digit())
        .collect();
    for i in drop.into_iter().rev() {
        out.replace_range(i - 1..=i, " ");
    }
    let mut cleaned = String::new();
    let mut rest = out.as_str();
    while let Some(at) = rest.find('(') {
        let (head, tail) = rest.split_at(at);
        cleaned.push_str(head);
        let inner: String = tail[1..].chars().take_while(char::is_ascii_digit).collect();
        let after = &tail[1 + inner.len()..];
        if !inner.is_empty() && after.starts_with(")-") {
            let n = after[2..].chars().take_while(char::is_ascii_digit).count();
            cleaned.push(' ');
            rest = &after[2 + n..];
        } else {
            cleaned.push('(');
            rest = &tail[1..];
        }
    }
    cleaned.push_str(rest);
    cleaned
}

fn any_word(squashed: &str, pick: fn(&Words) -> &'static [&'static str]) -> bool {
    // An ASCII line holds no word of another script.
    let ascii = squashed.is_ascii();
    WORDS.iter().any(|w| {
        pick(w)
            .iter()
            .any(|k| (!ascii || k.is_ascii()) && squashed.contains(k))
    })
}

/// A cell that is only a caption for the CAS number.
fn is_cas_caption(cell: &str) -> bool {
    let s = squash(cell);
    let s = s.trim_end_matches([':', '.', '#']);
    matches!(
        s,
        "cas" | "casno" | "casnumber" | "cas番号" | "cas号" | "cas번호" | "casrn"
    )
}

/// Which item of a one-per-line form a first cell labels.
#[derive(Clone, Copy, PartialEq)]
enum Label {
    Name,
    Cas,
    Amount,
    Other,
    Product,
}

fn label(cell: &str) -> Option<Label> {
    let s = squash(cell);
    let s = s.trim_end_matches([':']);
    let is =
        |pick: fn(&Words) -> &'static [&'static str]| WORDS.iter().any(|w| pick(w).contains(&s));
    if is(|w| w.other_label) {
        Some(Label::Other)
    } else if is(|w| w.product_label) {
        Some(Label::Product)
    } else if is(|w| w.cas_label) {
        Some(Label::Cas)
    } else if is(|w| w.name_label) {
        Some(Label::Name)
    } else if is(|w| w.amount_label) {
        Some(Label::Amount)
    } else {
        None
    }
}

/// `label: value` or `label  value`.
fn labelled(cells: &[String]) -> Option<(Label, String)> {
    let first = cells.first()?;
    if let Some((head, value)) = first.split_once(':')
        && let Some(l) = label(head)
    {
        let mut value = value.trim().to_string();
        for more in &cells[1..] {
            value = format!("{value} {more}").trim().into();
        }
        return Some((l, value));
    }
    label(first).map(|l| (l, cells[1..].join(" ")))
}

fn page_number(text: &str) -> bool {
    let s = squash(text);
    let digits_slash =
        |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit() || "-/of".contains(c));
    if let Some(at) = s.find("page") {
        return s.len() < 60 && digits_slash(&s[at + 4..]);
    }
    s.contains('/') && s.len() <= 8 && digits_slash(&s)
}

/// A caption line of a table: two caption words and no number to read.
fn caption(cells: &[String], joined: &str) -> bool {
    if !cas_numbers(joined).is_empty() {
        return false;
    }
    let s = squash(joined);
    let hit: std::collections::BTreeSet<&str> = WORDS
        .iter()
        .flat_map(|w| w.columns.iter())
        .filter(|k| s.contains(**k))
        .copied()
        .collect();
    // A caption holds no numbers: a line with one states something.
    // Captions sit in separate cells: a labelled value has one caption only.
    let captioned = cells
        .iter()
        .filter(|c| {
            let c = squash(c);
            hit.iter().any(|k| c.contains(*k))
        })
        .count();
    let several = hit.len() >= 2 && (cells.len() == 1 || captioned >= 2);
    !s.chars().any(|c| c.is_ascii_digit())
        && (several || (cells.len() >= 2 && !hit.is_empty() && s.contains('%')))
}

/// The unit a caption line gives to bare numbers below it.
fn caption_unit(joined: &str) -> Option<AmountUnit> {
    let s = squash(joined);
    amount::basis_in(joined)
        .or_else(|| s.contains("ppm").then_some(AmountUnit::Ppm))
        .or_else(|| {
            [
                "%",
                "含有",
                "濃度",
                "浓度",
                "함유",
                "concentration",
                "content",
            ]
            .iter()
            .any(|k| s.contains(k))
            .then_some(AmountUnit::Percent)
        })
}

fn has_letters(s: &str) -> bool {
    s.chars().any(char::is_alphabetic)
}

/// A cell that holds an amount and nothing like a name.
fn amount_cell(cell: &str, unit: Option<AmountUnit>) -> bool {
    let s = squash(cell);
    if any_word(&s, |w| w.balance) {
        return s.chars().count() <= 14;
    }
    let reading = amount::read(cell, unit);
    let written = match &reading {
        amount::Reading::None => return false,
        amount::Reading::One { written, .. } | amount::Reading::Ambiguous { written } => written,
    };
    // Little besides the amount itself: "約 10 %" or "10 % (w/w)".
    s.chars().count() <= squash(written).chars().count() + 8
}

/// "0007758-23-8" is how some suppliers pad a CAS number.
fn without_padding(number: &str) -> String {
    let short = number.trim_start_matches('0');
    if short.find('-').is_some_and(|at| at >= 2) {
        short.to_string()
    } else {
        number.to_string()
    }
}

/// What stands before the words that say something is withheld.
fn before_withheld(part: &str) -> Option<&str> {
    let at = part.char_indices().map(|(at, _)| at).find(|&at| {
        let rest = squash(&part[at..]);
        WORDS
            .iter()
            .any(|w| w.withheld.iter().any(|k| rest.starts_with(k)))
    })?;
    let head = part[..at].trim_end_matches(|c: char| c == '*' || c.is_whitespace());
    (!head.is_empty()).then_some(head)
}

/// "Solvent naphtha REACH #:" is a name and the caption of the next column.
fn without_identifier_caption(name: &str) -> &str {
    ["REACH #", "REACH:", "EC:"]
        .iter()
        .filter_map(|caption| name.find(caption))
        .filter(|&at| at > 0)
        .min()
        .map_or(name, |at| &name[..at])
}

/// A line that gives the identifier of the ingredient named above it: it opens
/// with "CAS" or with the number itself.
fn identifier_line(cells: &[String], number: &str) -> bool {
    let captioned = |cell: &String| {
        squash(cell).strip_prefix("cas").is_some_and(|rest| {
            rest.starts_with(|c: char| !c.is_alphabetic())
                || ["no", "number", "rn", "号", "號", "番号", "번호"]
                    .iter()
                    .any(|w| rest.starts_with(w))
        })
    };
    // The caption may follow the end of a name that wrapped: "one  CAS: …".
    cells.iter().take(2).any(captioned)
        || cells
            .first()
            .is_some_and(|c| without_padding(c.trim()) == number)
}

/// The range that opens a cell when a hazard class follows it after one space.
fn range_before_class(part: &str, unit: Option<AmountUnit>) -> Option<&str> {
    if !has_hazard_code(part) {
        return None;
    }
    let head = part[..part.find(char::is_alphabetic)?].trim();
    matches!(amount::read(head, unit), amount::Reading::One { bounds, .. }
        if bounds.min.is_some() && bounds.max.is_some() && bounds.min != bounds.max)
    .then_some(head)
}

/// A percentage inside parentheses is part of a name: "aromatics (2-25%)".
fn percent_in_parentheses(name: &str) -> bool {
    name.split('(')
        .skip(1)
        .any(|part| part.split(')').next().is_some_and(|p| p.contains('%')))
}

/// "H318", "EUH440".
fn has_hazard_code(text: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric())
        .any(|word| {
            word.strip_prefix("EUH")
                .or_else(|| word.strip_prefix('H'))
                .is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// The dates and version a supplier prints at the foot of each page.
fn dated_footer(text: &str) -> bool {
    let s = squash(text);
    [
        "dateofissue",
        "dateofrevision",
        "dateofpreviousissue",
        "revisiondate:",
    ]
    .iter()
    .any(|k| s.contains(k))
        && cas_numbers(text).is_empty()
}

/// Lines between an ingredient and the line with its CAS number.
const IDENTIFIER_REACH: usize = 8;

/// What one line says about one component.
struct Row {
    name: String,
    cas: Vec<String>,
    /// Text the concentration is read from.
    amount_text: String,
    withheld: bool,
    balance: bool,
}

/// "2-4" or "1-23" in a section with a column of Japanese gazette numbers.
fn gazette_number(text: &str) -> bool {
    text.split_once('-').is_some_and(|(class, n)| {
        class.len() == 1
            && matches!(class.as_bytes()[0], b'1'..=b'9')
            && (1..=4).contains(&n.len())
            && n.bytes().all(|b| b.is_ascii_digit())
    })
}

fn row(cells: &[String], unit: Option<AmountUnit>, gazette: bool) -> Row {
    let joined = cells.join("\t");
    let mut cas: Vec<String> = cas_numbers(&joined)
        .iter()
        .map(|&(a, b)| without_padding(&joined[a..b]))
        .collect();
    cas.dedup();
    let squashed = squash(&joined);
    let mut names = Vec::new();
    let mut amounts = Vec::new();
    let mut unnamed = None;
    for cell in cells {
        let mut rest = without_other_numbers(cell);
        for (a, b) in cas_numbers(&rest).into_iter().rev() {
            rest.replace_range(a..b, "\t");
        }
        for part in rest.split('\t').map(str::trim).filter(|p| !p.is_empty()) {
            let s = squash(part);
            if is_cas_caption(part) || any_word(&s, |w| w.not_stated) {
                continue;
            }
            if any_word(&s, |w| w.withheld) {
                // "0.5 - 1.5 Trade Secret *": the amount is still stated.
                match before_withheld(part) {
                    Some(head) if amount_cell(head, unit) => amounts.push(head.to_string()),
                    // "Proprietary silane" names an ingredient.
                    _ if unnamed.is_none() && has_letters(part) && part.chars().count() <= 60 => {
                        unnamed = Some(part.to_string());
                    }
                    _ => {}
                }
                continue;
            }
            if amount_cell(part, unit) {
                amounts.push(part.to_string());
            } else if let Some(head) = range_before_class(part, unit) {
                amounts.push(head.to_string());
            } else if has_letters(part) {
                names.push(part.to_string());
            }
        }
    }
    // Beside another amount, "2-4" is the gazette number; alone it is a range.
    if gazette && amounts.iter().any(|a| !gazette_number(a)) {
        amounts.retain(|a| !gazette_number(a));
    }
    let mut name = names
        .first()
        .cloned()
        .or_else(|| unnamed.filter(|_| !amounts.is_empty()))
        .unwrap_or_default();
    // Single-spaced text: the amount sits in the same cell as the name.
    if amounts.is_empty()
        && let amount::Reading::One { written, .. } = amount::read(&name, None)
        && written.contains(['%', '％'])
    {
        amounts.push(written.clone());
        name = name.replace(&written, " ").trim().to_string();
    }
    let name = without_identifier_caption(&name)
        .trim_end_matches(|c: char| ":,;".contains(c) || c.is_whitespace())
        .to_string();
    Row {
        name: if is_cas_caption(&name) {
            String::new()
        } else {
            name
        },
        cas,
        balance: any_word(&squashed, |w| w.balance),
        withheld: any_word(&squashed, |w| w.withheld),
        amount_text: amounts.join(" / "),
    }
}

fn concentration(row: &Row, unit: Option<AmountUnit>) -> ConcentrationField {
    let field = |state, bounds, written: String| ConcentrationField {
        state,
        bounds,
        written,
    };
    match amount::read(&row.amount_text, unit) {
        amount::Reading::One { bounds, written } => {
            field(ConcentrationState::Stated, Some(bounds), written)
        }
        amount::Reading::Ambiguous { written } => {
            field(ConcentrationState::Ambiguous, None, written)
        }
        amount::Reading::None if row.balance => {
            field(ConcentrationState::Balance, None, row.amount_text.clone())
        }
        amount::Reading::None if row.withheld && !row.cas.is_empty() => {
            field(ConcentrationState::Withheld, None, String::new())
        }
        amount::Reading::None => field(ConcentrationState::NotStated, None, String::new()),
    }
}

fn component(row: &Row, unit: Option<AmountUnit>, source: SourceLine) -> Vec<Extracted> {
    let mut found = concentration(row, unit);
    let many = row.cas.len() > 1;
    if many {
        // Which amount belongs to which substance is not decided here.
        found = ConcentrationField {
            state: ConcentrationState::Ambiguous,
            bounds: None,
            written: found.written,
        };
    }
    let cas: Vec<Option<&String>> = if row.cas.is_empty() {
        vec![None]
    } else {
        row.cas.iter().map(Some).collect()
    };
    cas.into_iter()
        .map(|number| Extracted {
            name: if many {
                String::new()
            } else {
                row.name.clone()
            },
            cas: CasField {
                state: match number {
                    Some(n) if is_valid_cas(n) => CasState::Stated,
                    Some(_) => CasState::Invalid,
                    None if row.withheld => CasState::Withheld,
                    None => CasState::NotStated,
                },
                value: number.cloned(),
            },
            concentration: found.clone(),
            identity: None,
            sources: vec![source.clone()],
            reasons: Vec::new(),
        })
        .collect()
}

/// A one-item-per-line block being collected.
#[derive(Default)]
struct Form {
    name: Option<String>,
    cas: Option<String>,
    amount: Option<String>,
    sources: Vec<SourceLine>,
}

impl Form {
    fn finish(&mut self, unit: Option<AmountUnit>, out: &mut Vec<Extracted>) {
        let form = std::mem::take(self);
        if form.sources.is_empty() {
            return;
        }
        let cells: Vec<String> = [&form.cas, &form.amount]
            .into_iter()
            .flatten()
            .cloned()
            .collect();
        let mut row = row(&cells, unit, false);
        row.name = form.name.unwrap_or_default();
        row.amount_text = form.amount.unwrap_or_default();
        for mut c in component(&row, unit, form.sources[0].clone()) {
            c.sources = form.sources.clone();
            out.push(c);
        }
    }
}

struct Reader {
    unit: Option<AmountUnit>,
    form: Form,
    components: Vec<Extracted>,
    recognised: Vec<SourceLine>,
    unread: Vec<SourceLine>,
    /// A text line that may be the name of the row below it.
    pending: Option<SourceLine>,
    /// Whether the last line read was a component row.
    after_row: bool,
    /// The section has gazette numbers, which look like ranges.
    gazette: bool,
    /// The amount of the last row when it was cut short: "45% ~".
    open_range: Option<String>,
    /// The last component, when it has a name and an amount and its CAS number
    /// may follow on a line below, with the index of its line.
    awaiting_cas: Option<(usize, usize)>,
    /// A CAS number came before any such component: in this table it opens an
    /// entry, so it is not given to the entry above.
    cas_first: bool,
    named_first: bool,
}

impl Reader {
    fn flush_pending(&mut self) {
        if let Some(line) = self.pending.take() {
            self.unread.push(line);
        }
    }

    /// Give `number` to the component above that is waiting for one.
    fn join_cas(&mut self, number: &str, source: &SourceLine) -> bool {
        let Some((at, from)) = self.awaiting_cas else {
            return false;
        };
        if self.cas_first || source.index - from > IDENTIFIER_REACH {
            return false;
        }
        let Some(component) = self.components.get_mut(at) else {
            return false;
        };
        component.cas = CasField {
            state: if is_valid_cas(number) {
                CasState::Stated
            } else {
                CasState::Invalid
            },
            value: Some(number.to_string()),
        };
        component.sources.push(source.clone());
        self.awaiting_cas = None;
        self.flush_pending();
        true
    }

    fn line(&mut self, source: SourceLine) {
        let cells = cells(&source.text);
        let joined = cells.join("\t");
        if caption(&cells, &joined) {
            self.flush_pending();
            self.unit = caption_unit(&joined).or(self.unit);
            self.recognised.push(source);
            self.after_row = false;
            return;
        }
        if page_number(&source.text) || dated_footer(&source.text) {
            self.recognised.push(source);
            return;
        }
        // The upper bound of "45% ~" on the next line.
        if let Some(open) = self.open_range.take()
            && cas_numbers(&joined).is_empty()
            // After "- <" the bound ends the line, after "~" it opens it.
            && let Some(first) = if open.ends_with('~') {
                cells.first()
            } else {
                cells.last()
            }
            && let Some(last) = self.components.last_mut()
            && let amount::Reading::One { bounds, written } =
                amount::read(&format!("{open} {first}"), self.unit)
            && bounds.min.is_some()
            && bounds.max.is_some()
            && bounds.min != bounds.max
        {
            last.concentration = ConcentrationField {
                state: ConcentrationState::Stated,
                bounds: Some(bounds),
                written,
            };
            last.sources.push(source);
            return;
        }
        if let Some((label, value)) = labelled(&cells)
            // A CAS number with an amount beside it is a table row.
            && !(label == Label::Cas
                && (cells.len() > 2 || cells[1..].iter().any(|c| amount_cell(c, self.unit))))
        {
            if label == Label::Cas && self.form.sources.is_empty() {
                let found = cas_numbers(&value);
                if let [(a, b)] = found[..]
                    && self.join_cas(&without_padding(&value[a..b]), &source)
                {
                    return;
                }
                if found.is_empty() {
                    let s = squash(&value);
                    let empty = s == "-" || any_word(&s, |w| w.not_stated);
                    // "CAS: -" under an ingredient says that it has none.
                    if empty && self.awaiting_cas.take().is_some() {
                        self.recognised.push(source);
                        return;
                    }
                    // A caption such as "CAS-No.  REACH-Reg No.".
                    if !empty && !any_word(&s, |w| w.withheld) && cells.len() > 1 {
                        self.recognised.push(source);
                        return;
                    }
                } else if !self.named_first {
                    self.cas_first = true;
                }
            }
            if label == Label::Name && caption_of_columns(&value) {
                self.recognised.push(source);
                return;
            }
            self.flush_pending();
            self.after_row = false;
            self.awaiting_cas = None;
            let slot = match label {
                Label::Name => &mut self.form.name,
                Label::Cas => &mut self.form.cas,
                Label::Amount => &mut self.form.amount,
                Label::Other | Label::Product => {
                    self.recognised.push(source);
                    return;
                }
            };
            if value.is_empty() {
                self.unread.push(source);
                return;
            }
            if slot.is_some() {
                self.form.finish(self.unit, &mut self.components);
            }
            let slot = match label {
                Label::Name => &mut self.form.name,
                Label::Cas => &mut self.form.cas,
                _ => &mut self.form.amount,
            };
            *slot = Some(value);
            self.form.sources.push(source);
            return;
        }
        let row = row(&cells, self.unit, self.gazette);
        let read = amount::read(&row.amount_text, self.unit);
        let explicit = matches!(&read, amount::Reading::One { bounds, .. }
            if bounds.unit != AmountUnit::Unstated);
        // An amount that is there but cut short still makes a row.
        let cut = matches!(&read, amount::Reading::Ambiguous { written } if written.contains('%'));
        // Without a CAS number a line must look like a row, not like prose that
        // mentions a percentage.
        if !explicit && let [number] = &row.cas[..] {
            if identifier_line(&cells, number) && self.join_cas(number, &source) {
                return;
            }
            // Any number without an amount before the first such component.
            self.cas_first |= !self.named_first;
        }
        // Inside an entry, a percentage may belong to the rest of the name, and
        // a line of classification text may state a concentration limit.
        if row.cas.is_empty()
            && (self.awaiting_cas.is_some()
                && percent_in_parentheses(&joined)
                && !cells.iter().any(|c| amount_cell(c, self.unit))
                || has_hazard_code(&joined)
                    && cells.first().is_some_and(|c| amount_cell(c, self.unit)))
        {
            self.flush_pending();
            self.unread.push(source);
            return;
        }
        let named = has_letters(&row.name)
            && row.name.chars().count() <= 60
            && !row.name.ends_with('。')
            && (!row.name.ends_with('.') || cells.len() >= 3)
            && (cells.len() >= 2 || row.name.split(' ').count() <= 4);
        // "≤50" in its own column is an amount even where no unit was read.
        let limit = matches!(&read, amount::Reading::One { bounds, .. }
            if bounds.min.is_none() || bounds.max.is_none())
            && cells.len() >= 3;
        let is_row = !row.cas.is_empty()
            || (named
                && (explicit || limit || cut || row.balance || (row.withheld && cells.len() >= 2)));
        if is_row {
            // A table row ends a one-item-per-line block; other text does not.
            self.form.finish(self.unit, &mut self.components);
            let index = source.index;
            let mut built = component(&row, self.unit, source);
            if let Some(above) = self.pending.take() {
                if built.len() == 1 && built[0].name.is_empty() {
                    built[0].name = squash_spaces(&above.text);
                    built[0].sources.insert(0, above);
                } else {
                    self.unread.push(above);
                }
            }
            // "45% ~ name" or ">= 0.25 - <": the upper bound is on the next line.
            if built.len() == 1 && built[0].concentration.state == ConcentrationState::Ambiguous {
                let written = &built[0].concentration.written;
                if let Some((head, _)) = cells[0].split_once(['~', '〜', '～']) {
                    self.open_range = Some(format!("{head}~"));
                } else if row.amount_text.ends_with(['<', '≤', '≦']) {
                    self.open_range = Some(row.amount_text.clone());
                } else if written.ends_with(['<', '≤', '≦']) {
                    self.open_range = Some(written.clone());
                }
            }
            let waits = built.len() == 1
                && built[0].cas.state == CasState::NotStated
                && built[0].concentration.state == ConcentrationState::Stated
                && !built[0].name.is_empty()
                && !row.withheld;
            self.components.extend(built);
            self.awaiting_cas = waits.then(|| (self.components.len() - 1, index));
            self.named_first |= waits;
            self.after_row = true;
            return;
        }
        // An amount on the line under its row.
        if self.after_row
            && cells.len() == 1
            && amount_cell(&cells[0], self.unit)
            && let Some(last) = self.components.last_mut()
            && last.concentration.state == ConcentrationState::NotStated
        {
            let mut row = row;
            row.amount_text = cells[0].clone();
            last.concentration = concentration(&row, self.unit);
            last.sources.push(source);
            return;
        }
        self.flush_pending();
        self.after_row = false;
        // Only a short line without digits or punctuation of prose can be a name.
        let s = squash(&source.text);
        if cells.len() == 1
            && has_letters(&s)
            && s.chars().count() <= 60
            && !s.ends_with(['.', '。', ':'])
        {
            self.pending = Some(source);
        } else {
            self.unread.push(source);
        }
    }
}

fn squash_spaces(text: &str) -> String {
    nfkc(text).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// "Identifier  Classification" after "Chemical name" is a table caption.
fn caption_of_columns(value: &str) -> bool {
    let s = squash(value);
    s.contains("identifier") || s.contains("classification")
}

fn reasons(c: &Extracted) -> Vec<&'static str> {
    let mut out = Vec::new();
    match c.cas.state {
        CasState::Invalid => out.push("cas_check_digit"),
        CasState::NotStated => out.push("no_cas"),
        CasState::Withheld => out.push("cas_withheld"),
        CasState::Stated => {}
    }
    if c.name.is_empty() {
        out.push("no_name");
    }
    match c.concentration.state {
        ConcentrationState::Ambiguous => out.push("concentration_ambiguous"),
        ConcentrationState::NotStated => out.push("no_concentration"),
        ConcentrationState::Withheld => out.push("concentration_withheld"),
        ConcentrationState::Balance => out.push("concentration_is_balance"),
        ConcentrationState::Stated => {
            if c.concentration
                .bounds
                .as_ref()
                .is_some_and(|b| b.unit == AmountUnit::Unstated)
            {
                out.push("no_unit");
            }
        }
    }
    out
}

/// The composition section: the first heading whose section holds a CAS
/// number, else the first heading at all.
fn section(lines: &[Line]) -> Option<(usize, usize, bool, &'static Words)> {
    let mut first = None;
    for (start, line) in lines.iter().enumerate() {
        let Some(words) = starts_section(&line.text) else {
            continue;
        };
        let end = lines[start + 1..]
            .iter()
            .position(|l| ends_section(&l.text))
            .map(|n| start + n + 1);
        let found = (start, end.unwrap_or(lines.len()), end.is_some(), words);
        let has_cas = lines[start..found.1]
            .iter()
            .any(|l| !cas_numbers(&nfkc(&l.text)).is_empty());
        if has_cas {
            return Some(found);
        }
        first.get_or_insert(found);
    }
    first
}

fn product_name(lines: &[Line]) -> Option<SourceLine> {
    lines.iter().enumerate().find_map(|(index, line)| {
        let (label, value) = labelled(&cells(&line.text))?;
        (label == Label::Product && !value.is_empty()).then(|| SourceLine {
            index,
            location: line.location.clone(),
            text: value,
        })
    })
}

/// Read the composition section of `lines`. With `as_of`, each component's CAS
/// number and name are also compared with the bundled Japanese lists.
pub fn extract(lines: &[Line], as_of: Option<&Date>) -> Result<Extraction, Error> {
    if lines.len() > MAX_LINES {
        return Err(Error(format!("more than {MAX_LINES} lines")));
    }
    let mut result = Extraction {
        status: ExtractionStatus::NoComposition,
        language: None,
        product_name: product_name(lines),
        section: None,
        components: Vec::new(),
        recognised: Vec::new(),
        unread: Vec::new(),
        reasons: Vec::new(),
    };
    let Some((start, end, ended, words)) = section(lines) else {
        result.reasons.push("no_composition_section");
        return Ok(result);
    };
    result.language = Some(words.language);
    result.section = Some(Span {
        first: start,
        last: end - 1,
    });
    let source = |index: usize| SourceLine {
        index,
        location: lines[index].location.clone(),
        text: lines[index].text.clone(),
    };
    let mut reader = Reader {
        unit: None,
        form: Form::default(),
        components: Vec::new(),
        recognised: vec![source(start)],
        unread: Vec::new(),
        pending: None,
        after_row: false,
        open_range: None,
        awaiting_cas: None,
        cas_first: false,
        named_first: false,
        gazette: lines[start..end].iter().any(|l| {
            let s = squash(&l.text);
            ["官報", "化審", "安衛"].iter().any(|w| s.contains(w))
        }),
    };
    for (index, line) in lines.iter().enumerate().take(end).skip(start + 1) {
        if line.text.trim().is_empty() {
            // A blank line ends an entry.
            reader.awaiting_cas = None;
            continue;
        }
        if starts_section(&line.text).is_some() {
            reader.recognised.push(source(index));
        } else {
            reader.line(source(index));
        }
    }
    reader.form.finish(reader.unit, &mut reader.components);
    reader.flush_pending();
    let Reader {
        mut components,
        recognised,
        mut unread,
        ..
    } = reader;
    unread.sort_by_key(|l| l.index);
    for c in &mut components {
        c.reasons = reasons(c);
        if let Some(as_of) = as_of
            && !c.name.is_empty()
            && let Some(cas) = c.cas.value.as_deref().filter(|c| is_valid_cas(c))
        {
            let (status, findings) = crate::matching::identify(cas, &c.name, as_of)?;
            if status == IdentityStatus::Conflict {
                c.reasons.push("identity_conflict");
            }
            c.identity = Some(Identity { status, findings });
        }
    }
    if !ended {
        result.reasons.push("section_end_not_found");
    }
    if !unread.is_empty() {
        result.reasons.push("unread_lines");
    }
    result.status = if components.is_empty() {
        ExtractionStatus::NoComposition
    } else if !result.reasons.is_empty() || components.iter().any(|c| !c.reasons.is_empty()) {
        ExtractionStatus::NeedsReview
    } else {
        ExtractionStatus::Complete
    };
    result.components = components;
    result.recognised = recognised;
    result.unread = unread;
    Ok(result)
}

/// [`extract`] for JSON: `{"text": "..."}`, `{"lines": [{"location", "text"}]}` or
/// `{"pages": [{"words": [{"text", "box", "confidence"}]}]}` (then `positions`
/// says where each input line is).
/// The answer is the [`Extraction`] with its [`Draft`] under `draft`.
pub fn extract_json(input: &str, as_of: Option<&str>) -> Result<String, Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: Option<String>,
        lines: Option<Vec<Line>>,
        pages: Option<Vec<Page>>,
    }
    let fail = |e: serde_json::Error| Error(e.to_string());
    let input: Input = serde_json::from_str(input).map_err(fail)?;
    let as_of: Option<Date> = as_of.map(str::parse).transpose()?;
    let (found, positions) = match (input.text, input.lines, input.pages) {
        (Some(text), None, None) => (extract(&lines_from_text(&text), as_of.as_ref())?, None),
        (None, Some(lines), None) => (extract(&lines, as_of.as_ref())?, None),
        (None, None, Some(pages)) => {
            let (found, positions) = extract_pages(&pages, as_of.as_ref())?;
            (found, Some(positions))
        }
        _ => {
            return Err(Error(
                "give exactly one of `text`, `lines` and `pages`".into(),
            ));
        }
    };
    let positions = positions
        .map(serde_json::to_value)
        .transpose()
        .map_err(fail)?;
    let draft = serde_json::to_value(found.draft()).map_err(fail)?;
    serde_json::to_string(&sorted::Answer::new(&found, positions.as_ref(), &draft)).map_err(fail)
}

#[cfg(test)]
mod sorted_tests {
    use super::*;

    #[test]
    fn the_answer_is_written_as_its_tree_would_be() {
        let text = "SECTION 1\nProduct name: Test\nSECTION 3: Composition/information on ingredients\n\
            Chemical name  CAS No.  Concentration\nToluene  108-88-3  10 - 20 %\n\
            Secret  proprietary  < 5 %\nWater  7732-18-5  balance\nodd line here\n\
            Methanol  67-56-1\nSECTION 4: First aid measures\n";
        for as_of in [None, Some("2027-01-01".parse::<Date>().unwrap())] {
            let found = extract(&lines_from_text(text), as_of.as_ref()).unwrap();
            assert!(!found.components.is_empty() && !found.unread.is_empty());
            let positions = serde_json::json!([{"page": 1}]);
            for positions in [None, Some(&positions)] {
                let mut tree = serde_json::to_value(&found).unwrap();
                if let Some(positions) = positions {
                    tree["positions"] = positions.clone();
                }
                let draft = serde_json::to_value(found.draft()).unwrap();
                tree["draft"] = draft.clone();
                assert_eq!(
                    serde_json::to_string(&sorted::Answer::new(&found, positions, &draft)).unwrap(),
                    tree.to_string()
                );
            }
        }
    }
}
