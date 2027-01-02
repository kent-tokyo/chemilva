//! Quality checks on an MHLW JSON document, for `eval-corpus`. Ported from the
//! `quality_check.py` (r33) of sdsforge; the rule identifiers are unchanged.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;
use unicode_normalization::UnicodeNormalization as _;

/// Whether the text has a match. Each pattern is compiled once.
macro_rules! found {
    ($text:expr, $($pattern:literal),+ $(,)?) => {
        regex!($($pattern),+).is_match($text.as_ref())
    };
}

macro_rules! regex {
    ($($pattern:literal),+ $(,)?) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::RegexBuilder::new(concat!($($pattern),+))
                .case_insensitive(true)
                .build()
                .expect("valid pattern")
        });
        &*PATTERN
    }};
}

/// The sixteen sections of JIS Z 7253.
const SECTIONS: [&str; 16] = [
    "Identification",
    "HazardIdentification",
    "Composition",
    "FirstAidMeasures",
    "FireFightingMeasures",
    "AccidentalReleaseMeasures",
    "HandlingAndStorage",
    "ExposureControlPersonalProtection",
    "PhysicalChemicalProperties",
    "StabilityReactivity",
    "ToxicologicalInformation",
    "EcologicalInformation",
    "DisposalConsiderations",
    "TransportInformation",
    "RegulatoryInformation",
    "OtherInformation",
];

const SIGNAL_WORDS: &[&str] = &[
    "危険",
    "警告",
    "Danger",
    "Warning",
    "N/A",
    "不適用",
    "Not applicable",
    "不适用",
    "危险",
    "无资料",
    "危險",
    "なし",
    "該当区分なし",
    "該当しない",
    "なし（GHSの危険有害性なし）",
    "危険性なし",
    "警告なし",
];

const DANGER: &[&str] = &["Danger", "危険", "危险"];
const ACTIVE: &[&str] = &["Danger", "Warning", "危険", "警告", "危险"];

/// Codes of categories 1 and 2, which go with the signal word Danger.
const CATEGORY_1_2: &[&str] = &[
    "H200", "H201", "H202", "H203", "H204", "H205", "H220", "H221", "H222", "H223", "H224", "H225",
    "H260", "H261", "H270", "H271", "H280", "H281", "H290", "H300", "H301", "H310", "H311", "H330",
    "H331", "H314", "H317", "H318", "H334", "H340", "H341", "H350", "H351", "H360", "H361", "H370",
    "H371", "H400", "H410", "H420",
];

const FLAMMABLE_LIQUID: &[&str] = &["H224", "H225", "H226"];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize)]
pub enum Level {
    #[serde(rename = "CRIT")]
    Critical,
    #[serde(rename = "HIGH")]
    High,
    #[serde(rename = "MED")]
    Medium,
}

#[derive(Debug, Serialize)]
pub struct Issue {
    pub level: Level,
    pub rule: &'static str,
    pub message: String,
}

/// The findings, the most severe first.
#[derive(Debug, Serialize)]
pub struct Report {
    pub crit: usize,
    pub high: usize,
    pub med: usize,
    pub issues: Vec<Issue>,
}

/// `lang` is `ja`, `en`, `zh-cn` or `zh-tw`; `this_year` decides what is stale.
pub fn check(root: &Value, lang: &str, this_year: i32) -> Report {
    let hazard = text(at(root, "HazardIdentification"));
    let codes = |pattern: &regex::Regex| -> BTreeSet<String> {
        pattern
            .find_iter(&hazard)
            .flat_map(|m| m.as_str().split('+'))
            .map(str::to_string)
            .collect()
    };
    let mut checker = Checker {
        root,
        lang,
        h: codes(regex!(r"(?-i)\bH[2-4]\d{2}[A-Z]?\b")),
        p: codes(regex!(r"(?-i)\bP\d{3}(?:\+P\d{3})*\b")),
        mixture: matches!(
            string(at(at(root, "Composition"), "CompositionType"))
                .to_lowercase()
                .as_str(),
            "混合物" | "mixture"
        ),
        issues: Vec::new(),
    };
    checker.identification();
    checker.hazards(&hazard);
    checker.composition();
    checker.first_aid();
    checker.fire_fighting();
    checker.release();
    checker.handling();
    checker.exposure();
    checker.properties();
    checker.stability();
    checker.toxicology();
    checker.ecology();
    checker.disposal();
    checker.transport();
    checker.regulation();
    checker.dates();
    checker.across_sections();
    checker.stale_date(this_year);
    let mut issues = checker.issues;
    issues.sort_by_key(|issue| issue.level);
    let count = |level| issues.iter().filter(|i| i.level == level).count();
    Report {
        crit: count(Level::Critical),
        high: count(Level::High),
        med: count(Level::Medium),
        issues,
    }
}

/// The member of an object; null for anything else.
fn at<'a>(value: &'a Value, key: &str) -> &'a Value {
    value.get(key).unwrap_or(&Value::Null)
}

/// An array's items, or a single value as the only item.
fn items(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) => items.iter().collect(),
        v if is_empty(v) => Vec::new(),
        v => vec![v],
    }
}

fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(s) => s.is_empty(),
        Value::Array(a) => a.is_empty(),
        Value::Object(o) => o.is_empty(),
        Value::Bool(b) => !b,
        Value::Number(n) => n.as_f64() == Some(0.0),
    }
}

/// The first value that is not empty.
fn first<'a>(value: &'a Value, keys: &[&str]) -> &'a Value {
    keys.iter()
        .map(|key| at(value, key))
        .find(|v| !is_empty(v))
        .unwrap_or(&Value::Null)
}

/// Every string in the value, NFKC normalized and joined with spaces, so that
/// full-width digits and units match.
fn text(value: &Value) -> String {
    fn join<'a>(values: impl Iterator<Item = &'a Value>) -> String {
        values.map(text).collect::<Vec<_>>().join(" ")
    }
    match value {
        Value::String(s) => s.nfkc().collect(),
        Value::Array(a) => join(a.iter()),
        Value::Object(o) => join(o.values()),
        _ => String::new(),
    }
}

fn has_text(value: &Value) -> bool {
    !text(value).trim().is_empty()
}

/// A scalar field as text, also when a list was given for it.
fn string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_string(),
        Value::Array(a) => a.iter().map(string).collect::<Vec<_>>().join(" "),
        Value::Object(_) => text(value),
        other => other.to_string(),
    }
}

/// The same with full-width digits and hyphens made half-width.
fn narrow(value: &Value) -> String {
    string(value).nfkc().collect()
}

/// Every value of the `NumericRangeWithUnitAndQualifier` members.
fn numbers(value: &Value) -> Vec<f64> {
    let mut out = Vec::new();
    match value {
        Value::Object(members) => {
            let range = at(value, "NumericRangeWithUnitAndQualifier");
            for key in ["ExactValue", "LowerValue", "UpperValue"] {
                out.extend(match at(at(range, key), "Value") {
                    Value::Number(n) => n.as_f64(),
                    Value::String(s) => s.trim().parse().ok(),
                    _ => None,
                });
            }
            out.extend(members.values().flat_map(numbers));
        }
        Value::Array(a) => out.extend(a.iter().flat_map(numbers)),
        _ => {}
    }
    out
}

fn has_katakana(s: &str) -> bool {
    s.chars().any(|c| ('゠'..='ヿ').contains(&c))
}

fn chars(s: &str) -> usize {
    s.trim().chars().count()
}

fn start(s: &str) -> String {
    s.chars().take(60).collect()
}

fn cas_check_digit_matches(cas: &str) -> bool {
    let mut digits = cas.chars().rev().filter_map(|c| c.to_digit(10));
    let check = digits.next();
    let sum: u32 = (1..).zip(digits).map(|(weight, d)| weight * d).sum();
    check == Some(sum % 10)
}

struct Checker<'a> {
    root: &'a Value,
    lang: &'a str,
    h: BTreeSet<String>,
    p: BTreeSet<String>,
    mixture: bool,
    issues: Vec<Issue>,
}

impl<'a> Checker<'a> {
    fn add(&mut self, level: Level, rule: &'static str, message: impl Into<String>) {
        self.issues.push(Issue {
            level,
            rule,
            message: message.into(),
        });
    }

    fn crit(&mut self, rule: &'static str, message: impl Into<String>) {
        self.add(Level::Critical, rule, message);
    }

    fn high(&mut self, rule: &'static str, message: impl Into<String>) {
        self.add(Level::High, rule, message);
    }

    fn med(&mut self, rule: &'static str, message: impl Into<String>) {
        self.add(Level::Medium, rule, message);
    }

    fn section(&self, name: &str) -> &'a Value {
        at(self.root, name)
    }

    fn h_any(&self, codes: &[&str]) -> bool {
        codes.iter().any(|code| self.h.contains(*code))
    }

    /// Those of `codes` that the document has, for a message.
    fn h_of(&self, codes: &[&str]) -> String {
        let found: Vec<_> = codes
            .iter()
            .filter(|c| self.h.contains(**c))
            .copied()
            .collect();
        found.join(", ")
    }

    fn hazardous(&self) -> bool {
        !self.h.is_empty()
    }

    fn chinese(&self) -> bool {
        matches!(self.lang, "zh-cn" | "zh-tw")
    }

    fn components(&self) -> Vec<&'a Value> {
        items(at(
            self.section("Composition"),
            "CompositionAndConcentration",
        ))
    }

    fn identification(&mut self) {
        let lang = self.lang;
        let ident = self.section("Identification");
        let names = at(ident, "TradeProductIdentity");
        let names = ["TradeNameJP", "TradeNameEN"].map(|key| string(at(names, key)));
        if names.iter().all(String::is_empty) {
            self.crit(
                "S1-NO-PRODUCT-NAME",
                "Sec1: Both TradeNameJP and TradeNameEN are absent or empty",
            );
        } else if lang != "ja" && names.iter().any(|name| has_katakana(name)) {
            self.crit(
                "S1-KATAKANA-PRODUCT-NAME",
                format!("Sec1: Katakana in product name for non-Japanese SDS (lang={lang})"),
            );
        }

        let supplier = at(ident, "SupplierInformation");
        if supplier.is_null() && self.hazardous() {
            self.high(
                "S1-ALL-SUPPLIER-FIELDS-ABSENT",
                "Sec1: SupplierInformation block is completely absent for a hazardous product \
                 (source SDS has no supplier contact data — JIS Z 7253 Sec.1 violation)",
            );
        }
        let company = string(at(supplier, "CompanyName"));
        if company.is_empty() {
            self.high(
                "S1-NO-COMPANY-NAME",
                "Sec1: SupplierInformation.CompanyName is absent or empty",
            );
        } else if lang != "ja" && has_katakana(&company) {
            self.high(
                "S1-KATAKANA-COMPANY-NAME",
                format!("Sec1: Katakana CompanyName in non-Japanese SDS (lang={lang})"),
            );
        }
        let phone = string(at(supplier, "Phone"));
        if phone.is_empty() {
            self.med("S1-NO-PHONE", "Sec1: SupplierInformation.Phone is absent");
        } else if phone.nfkc().filter(char::is_ascii_digit).count() < 7 {
            self.med(
                "S1-SHORT-PHONE",
                format!("Sec1: SupplierInformation.Phone has fewer than 7 digits: '{phone}'"),
            );
        }
        if string(at(at(ident, "UseAndUseAdvisedAgainst"), "Use")).is_empty() {
            self.med(
                "S1-NO-USE",
                "Sec1: UseAndUseAdvisedAgainst.Use is absent or empty",
            );
        }

        let emergency = items(at(ident, "EmergencyContact"));
        if emergency
            .iter()
            .any(|contact| has_text(contact) && !found!(text(contact), r"\d"))
        {
            self.med(
                "S1-EMERGENCY-NO-PHONE",
                "Sec1: EmergencyContact entry has no phone digits",
            );
        }
        if self.chinese() && !company.is_empty() {
            let contacts = if emergency.is_empty() {
                items(at(supplier, "EmergencyContact"))
            } else {
                emergency
            };
            if !contacts.into_iter().any(has_text) {
                self.med(
                    "S1-ZH-NO-EMERGENCY",
                    format!(
                        "Sec1: {lang} SDS has no EmergencyContact (required by GB/T 16483 / CNS 15030)"
                    ),
                );
            }
        }
    }

    fn hazards(&mut self, hazard_text: &str) {
        let section = self.section("HazardIdentification");
        let section = section.get(0).unwrap_or(section);
        let labelling = at(section, "HazardLabelling");
        let signal = string(at(labelling, "SignalWord"));
        let danger = DANGER.contains(&signal.as_str());
        let active = ACTIVE.contains(&signal.as_str());
        if !signal.is_empty() {
            self.signal_word(&signal, danger);
        }

        if let Some(code) = regex!(r"(?-i)\bH\d{3,4}[A-Z]?\b")
            .find_iter(hazard_text)
            .map(|m| m.as_str())
            .find(|code| !found!(code, r"(?-i)^H[2-4]\d{2}[A-Z]?$"))
        {
            self.high(
                "S2-H-FORMAT",
                format!("Sec2: H-code format violation: '{code}'"),
            );
        }
        let statements = items(at(labelling, "HazardStatement"));
        if active
            && !statements.is_empty()
            && statements
                .iter()
                .all(|s| is_empty(at(s, "HazardStatementCode")))
        {
            self.crit(
                "S2-HS-CODES-EMPTY",
                "Sec2: HazardStatement entries present but all HazardStatementCode are empty",
            );
        }
        if active && !self.hazardous() {
            self.high(
                "S2-SIGNAL-NO-HCODES",
                "Sec2: SignalWord present but no H-codes found",
            );
        }
        if active && statements.is_empty() {
            self.high(
                "S2-SIGNAL-NO-HAZARDSTATEMENT",
                "Sec2: SignalWord present but HazardStatement completely absent",
            );
        }
        if self.h.len() > 12 {
            self.med(
                "S2-TOO-MANY-HCODES",
                format!(
                    "Sec2: More than 12 H-codes found ({}) — possible duplication",
                    self.h.len()
                ),
            );
        }
        if danger && self.hazardous() && !self.h_any(CATEGORY_1_2) {
            self.med(
                "S2-DANGER-NO-CAT12",
                "Sec2: Danger signal word but no Cat1/2 H-code found",
            );
        }
        self.precautions(hazard_text, &signal, danger);
        if self.hazardous() && is_empty(at(section, "Classification")) {
            self.med(
                "S2-NO-CLASSIFICATION",
                "Sec2: H-codes present but Classification section missing",
            );
        }
        self.pictograms(&items(at(labelling, "Pictogram")), active);
    }

    fn signal_word(&mut self, signal: &str, danger: bool) {
        let known = |word: &str, words: &[&str]| {
            words
                .iter()
                .any(|w| w.to_lowercase() == word.to_lowercase())
        };
        if !known(signal, SIGNAL_WORDS) {
            let parts: Vec<_> = signal
                .split(['、', ',', '，', '/', '／'])
                .map(str::trim)
                .filter(|part| !part.is_empty())
                .collect();
            let words = ["危険", "警告", "Danger", "Warning", "危险", "危險"];
            if parts.len() >= 2 && parts.iter().all(|part| known(part, &words)) {
                self.high(
                    "S2-MULTIPLE-SIGNAL-WORDS",
                    format!(
                        "Sec2: SignalWord '{signal}' concatenates multiple GHS signal words \
                         — GHS requires exactly one (Danger OR Warning, not both)"
                    ),
                );
            } else {
                self.med(
                    "S2-INVALID-SIGNAL-WORD",
                    format!("Sec2: SignalWord '{signal}' not in valid set"),
                );
            }
        }
        if self.chinese() && has_katakana(signal) {
            let lang = self.lang;
            self.high(
                "S2-KATAKANA-SIGNAL-WORD",
                format!("Sec2: Katakana SignalWord in Chinese SDS (lang={lang}): '{signal}'"),
            );
        }
        if self.lang == "en" && !known(signal, &["danger", "warning", "n/a", "not applicable"]) {
            self.med(
                "S2-NON-ENGLISH-SIGNAL-WORD",
                format!("Sec2: Non-English SignalWord in English SDS: '{signal}'"),
            );
        }
        if self.h_any(&["H224"]) && !danger {
            self.high(
                "S2-H224-NO-DANGER",
                "Sec2: H224 (extremely flammable) present but SignalWord is not Danger",
            );
        }
        if danger && self.h_any(&["H226"]) && !self.h_any(CATEGORY_1_2) {
            self.med(
                "S2-H226-ALONE-DANGER",
                "Sec2: H226 alone but SignalWord is Danger (Cat3 flammable is normally Warning)",
            );
        }
    }

    fn precautions(&mut self, hazard_text: &str, signal: &str, danger: bool) {
        if let Some(code) = regex!(r"(?-i)\bP\d{4}\b").find(hazard_text) {
            self.high(
                "S2-P-FORMAT",
                format!("Sec2: P-code format violation: '{}'", code.as_str()),
            );
        }
        let count = self.p.len();
        if !signal.is_empty() && self.hazardous() && count == 0 {
            self.high(
                "S2-NO-PCODES",
                "Sec2: Signal word + H-codes present but zero P-codes extracted",
            );
        }
        if danger && (1..4).contains(&count) {
            self.med(
                "S2-DANGER-FEW-PCODES",
                format!("Sec2: Danger product has fewer than 4 P-codes ({count})"),
            );
        }
        if matches!(signal, "Warning" | "警告") && (1..3).contains(&count) {
            self.med(
                "S2-WARNING-FEW-PCODES",
                format!("Sec2: Warning product has fewer than 3 P-codes ({count})"),
            );
        }
        // One of the P-codes has to go with the H-codes.
        for (codes, wanted, rule, message) in [
            (
                FLAMMABLE_LIQUID,
                &["P210"][..],
                "S2-H22X-NO-P210",
                "Sec2: H224/225/226 present but P210 (away from heat) not found",
            ),
            (
                &["H300", "H301", "H302"],
                &["P301", "P330"],
                "S2-H3XX-NO-P301",
                "Sec2: Oral acute-tox H-code but P301 or P330 not found",
            ),
            (
                &["H330", "H331", "H332"],
                &["P304", "P261"],
                "S2-H33X-NO-P304",
                "Sec2: Inhalation H-code but P304 or P261 not found",
            ),
            (
                &["H318", "H319"],
                &["P305"],
                "S2-H318-NO-P305",
                "Sec2: H318/H319 present but P305 (eye rinse) not found",
            ),
        ] {
            if self.h_any(codes) && !wanted.iter().any(|p| self.p.contains(*p)) {
                self.med(rule, message);
            }
        }
        if self.h_any(&["H314"]) {
            let missing: Vec<_> = ["P280", "P301", "P305"]
                .into_iter()
                .filter(|p| !self.p.contains(*p))
                .collect();
            if !missing.is_empty() {
                self.med(
                    "S2-H314-MISSING-P",
                    format!(
                        "Sec2: H314 present but P-code(s) {} not found",
                        missing.join(", ")
                    ),
                );
            }
        }
    }

    fn pictograms(&mut self, pictograms: &[&Value], active: bool) {
        let names: Vec<String> = pictograms.iter().map(|p| string(p)).collect();
        for name in names.iter().filter(|name| !name.is_empty()) {
            if !found!(name, r"(?-i)GHS-?0[1-9]|絵表示0[1-9]") {
                self.med(
                    "S2-INVALID-PICTOGRAM",
                    format!("Sec2: Pictogram '{name}' outside GHS01-GHS09 set"),
                );
            }
        }
        if names.is_empty() {
            if active && self.hazardous() {
                self.med(
                    "S2-HAZARD-NO-PICTOGRAM",
                    "Sec2: Active signal word + H-codes present but Pictogram list is completely \
                     empty — pictograms may be image-only in source PDF (not extractable as text)",
                );
            }
            return;
        }
        let names = names.join(" ");
        for (codes, pictogram, rule, message) in [
            (
                &["H200", "H201", "H202", "H203", "H204", "H205"][..],
                "GHS01",
                "S2-EXPLOSIVE-NO-GHS01",
                "Sec2: H200-H205 (explosive) present but GHS01 pictogram not found",
            ),
            (
                &["H410", "H411", "H412", "H413"],
                "GHS09",
                "S2-ENV-NO-GHS09",
                "Sec2: H410/H411/H412/H413 present but GHS09 (environmental) pictogram not found",
            ),
            (
                &[
                    "H224", "H225", "H226", "H220", "H221", "H222", "H223", "H228", "H242", "H252",
                ],
                "GHS02",
                "S2-FLAMMABLE-NO-GHS02",
                "Sec2: Flammable H-code present but GHS02 (flame) pictogram not found",
            ),
            (
                &["H314"],
                "GHS05",
                "S2-CORROSIVE-NO-GHS05",
                "Sec2: H314 (skin corrosion) present but GHS05 (corrosion) pictogram not found",
            ),
            (
                &["H300", "H301", "H310", "H311", "H330", "H331"],
                "GHS06",
                "S2-ACUTETOX-NO-GHS06",
                "Sec2: Acute-tox H300/H301/H310/H311/H330/H331 present but GHS06 (skull) \
                 pictogram not found",
            ),
        ] {
            if self.h_any(codes) && !names.contains(pictogram) {
                self.med(rule, message);
            }
        }
    }

    fn composition(&mut self) {
        let components = self.components();
        let count = components.len();
        if count == 0 {
            self.crit(
                "S3-EMPTY",
                "Sec3: CompositionAndConcentration is empty — no ingredients extracted",
            );
            return;
        }
        if self.mixture && count == 1 {
            self.med(
                "S3-MIXTURE-ONE-COMPONENT",
                "Sec3: CompositionType is mixture but only 1 substance found",
            );
        }
        if self.mixture && count > 10 {
            self.med(
                "S3-MIXTURE-TOO-MANY",
                format!("Sec3: Mixture with {count} components (>10) — likely over-extraction"),
            );
        }

        let mut seen = HashSet::new();
        let mut concentrations = Vec::new();
        let mut units_alone = Vec::new();
        for component in components.iter().filter(|c| c.is_object()) {
            self.substance(component, &mut seen);
            let concentration = at(component, "Concentration");
            let values = self.concentration(concentration);
            let unit = at(
                at(concentration, "NumericRangeWithUnitAndQualifier"),
                "Unit",
            );
            if self.mixture
                && values.is_empty()
                && !is_empty(unit)
                && !has_text(at(concentration, "AdditionalInfo"))
            {
                units_alone.push(string(unit));
            }
            concentrations.extend(values);
        }

        // One finding for the whole mixture replaces those of its components.
        let alone = units_alone.len();
        if self.mixture && count > 2 && concentrations.is_empty() {
            self.high(
                "S3-MIXTURE-ALL-CONC-MISSING",
                format!(
                    "Sec3: Mixture with {count} components — ALL lack numeric concentration values \
                     (LLM may have extracted unit strings only; source concentrations not captured)"
                ),
            );
        } else if self.mixture && count > 3 && alone * 2 > count {
            self.high(
                "S3-MAJORITY-CONC-MISSING",
                format!(
                    "Sec3: Mixture with {count} components — {alone}/{count} ({}%) lack numeric \
                     concentration values (source PDF has range/range values; LLM captured unit \
                     only)",
                    100 * alone / count
                ),
            );
        } else {
            for unit in units_alone {
                self.med(
                    "S3-CONC-UNIT-NO-VALUE",
                    format!(
                        "Sec3: Mixture component has concentration unit ('{unit}') but no numeric \
                         value extracted"
                    ),
                );
            }
        }
        let sum: f64 = concentrations.iter().sum();
        if concentrations.len() > 1 && sum > 102.0 {
            self.med(
                "S3-CONC-SUM-EXCEEDS",
                format!("Sec3: Sum of numeric concentrations is {sum:.1}% (>102%)"),
            );
        }
        if let ([only], false) = (&components[..], self.mixture) {
            let names = at(at(only, "SubstanceIdentifiers"), "SubstanceNames");
            if string(first(names, &["GenericName", "IupacName"])).is_empty() {
                self.med(
                    "S3-SINGLE-NO-NAME",
                    "Sec3: Single-component product with no substance name",
                );
            }
            if !has_text(at(only, "Concentration")) {
                self.med(
                    "S3-SINGLE-NO-CONC",
                    "Sec3: Single-component product with no concentration/purity",
                );
            }
        }
    }

    /// CAS numbers, names and molecular weight of one component.
    fn substance(&mut self, component: &Value, seen: &mut HashSet<String>) {
        let identifiers = at(component, "SubstanceIdentifiers");
        let identity = at(identifiers, "SubstanceIdentity");
        let names = at(identifiers, "SubstanceNames");
        let names = ["GenericName", "IupacName"].map(|key| (key, string(at(names, key))));

        let mut has_cas = false;
        for cas in items(at(at(identity, "CASno"), "FullText")) {
            let cas = narrow(cas);
            // GHS allows a CAS number to be withheld as a trade secret.
            if cas.is_empty()
                || found!(
                    cas,
                    r"proprietary|trade.?secret|confidential|not.?disclosed|withheld|",
                    r"未特定|機密|専売品|不明|秘密|未公開|営業秘密|",
                    r"商业机密|保密|不公开|未知",
                )
            {
                continue;
            }
            if !found!(cas, r"^\d{1,7}-\d{2}-\d$") {
                self.high(
                    "S3-CAS-FORMAT",
                    format!("Sec3: CAS format violation: '{cas}'"),
                );
            } else if !cas_check_digit_matches(&cas) {
                self.high(
                    "S3-CAS-CHECKDIGIT",
                    format!("Sec3: CAS check-digit mismatch: '{cas}'"),
                );
            } else {
                has_cas = true;
                if seen.contains(&cas) {
                    self.med(
                        "S3-DUPLICATE-CAS",
                        format!("Sec3: Duplicate CAS number: '{cas}'"),
                    );
                }
                seen.insert(cas);
            }
        }
        if self.mixture && !has_cas {
            self.med(
                "S3-MISSING-CAS",
                "Sec3: Multi-component product has component without CAS number",
            );
        }

        if self.lang != "ja"
            && let Some((_, name)) = names.iter().find(|(_, name)| has_katakana(name))
        {
            self.crit(
                "S3-KATAKANA-SUBSTANCE",
                format!("Sec3: Katakana substance name in non-Japanese SDS: '{name}'"),
            );
        }
        if let Some((key, name)) = names
            .iter()
            .find(|(_, name)| found!(name, r"^\d{1,7}-\d{2}-\d$"))
        {
            self.high(
                "S3-NAME-IS-CAS",
                format!("Sec3: Substance name field '{key}' contains bare CAS number: '{name}'"),
            );
        }
        for weight in numbers(at(identity, "MolecularWeight")) {
            if weight <= 0.0 || weight > 200_000.0 {
                self.high(
                    "S3-MW-RANGE",
                    format!("Sec3: Molecular weight out of range: {weight}"),
                );
            }
        }
    }

    fn concentration(&mut self, concentration: &Value) -> Vec<f64> {
        let written = text(concentration);
        if found!(written, r"\b(19|20|21)\d{2}-\d{2}-\d{2}\b") {
            self.high(
                "S3-DATE-IN-CONC",
                format!(
                    "Sec3: Date string in Concentration field: '{}'",
                    start(&written)
                ),
            );
        }
        // Not a temperature.
        if found!(written, r"\b(19|20|21)\d{2}\b") && !found!(written, r"(19|20|21)\d{2}\s*[℃°]")
        {
            self.high(
                "S3-YEAR-IN-CONC",
                format!(
                    "Sec3: Year-like string in Concentration field: '{}'",
                    start(&written)
                ),
            );
        }
        numbers(concentration)
    }

    fn first_aid(&mut self) {
        let section = self.section("FirstAidMeasures");
        let routes = at(section, "ExposureRoute");
        let written = text(section);
        let filled = [
            "FirstAidEye",
            "FirstAidIngestion",
            "FirstAidInhalation",
            "FirstAidSkin",
        ]
        .into_iter()
        .filter(|route| has_text(at(routes, route)))
        .count();
        if filled == 0 && chars(&written) > 10 {
            self.high(
                "S4-NO-ROUTES",
                "Sec4: ExposureRoute has no non-empty route texts",
            );
        }
        if self.hazardous() && filled < 2 {
            self.med(
                "S4-FEW-ROUTES",
                format!("Sec4: Hazardous product with fewer than 2 first-aid routes ({filled})"),
            );
        }
        if self.hazardous()
            && !found!(
                written,
                r"doctor|physician|medical|医師|醫師|就医|就醫|医生|醫生|医疗|醫療|",
                r"就診|求醫|求医|就诊|医院|seek medical|診断|手当|送醫|送医",
            )
        {
            self.med(
                "S4-NO-PHYSICIAN",
                "Sec4: No physician/doctor/medical mention for hazardous product",
            );
        }
        if self.h_any(&["H318", "H319", "H314"])
            && !has_text(at(routes, "FirstAidEye"))
            && !found!(
                written,
                r"eye|眼|rinse|洗眼|目|look\b|コンタクトレンズ|まぶた|contact.*lens|eyelid",
            )
        {
            self.med(
                "S4-EYE-HCODE-NO-EYE-AID",
                "Sec4: H318/H319/H314 but no eye first-aid keywords found",
            );
        }
        if self.h_any(&["H330", "H331", "H332", "H333", "H334", "H335"])
            && !found!(
                written,
                r"inhal|吸入|fresh air|新鮮な空気|空気|換気|通風|呼吸"
            )
        {
            self.med(
                "S4-INHAL-HCODE-NO-INHAL-AID",
                "Sec4: Inhalation H-code but no inhalation first-aid keywords found",
            );
        }
        if self.h_any(&["H314", "H315"]) && !found!(written, r"skin|皮膚|wash|洗|水|water") {
            self.med(
                "S4-SKIN-HCODE-NO-SKIN-AID",
                "Sec4: H314/H315 but no skin contact first-aid keywords found",
            );
        }
        if self.h_any(&["H314"]) {
            let skin = text(at(routes, "FirstAidSkin"));
            let searched = if skin.is_empty() { &written } else { &skin };
            if !found!(
                searched,
                r"remov.*cloth|take.?off.*cloth|contaminat.*cloth|衣類.*脱|脱.*衣|汚染.*衣|",
                r"除去.*衣|立即.*脱|立刻.*脱|脱掉|脫掉|脫去|脫.*衣",
            ) {
                self.med(
                    "S4-H314-NO-REMOVE-CLOTHING",
                    "Sec4: H314 present but no 'remove contaminated clothing' instruction found \
                     (P361 requirement)",
                );
            }
        }
    }

    fn fire_fighting(&mut self) {
        let written = text(self.section("FireFightingMeasures"));
        if chars(&written) < 15 {
            self.high(
                "S5-EMPTY",
                "Sec5: FireFightingMeasures section is empty (< 15 chars)",
            );
        } else if !found!(
            written,
            r"foam|water|CO2|carbon dioxide|powder|sand|dry chemical|halon|nitrogen|",
            r"inert gas|extinguish|泡|二酸化炭素|炭酸|粉|砂|消火|灭火|surrounding|appropriate|",
            r"水|ABC|spray",
        ) {
            self.med(
                "S5-NO-EXTINGUISHING-AGENT",
                "Sec5: No extinguishing agent keywords found",
            );
        }
    }

    fn release(&mut self) {
        let written = text(self.section("AccidentalReleaseMeasures"));
        if chars(&written) < 30 {
            self.med(
                "S6-EMPTY",
                "Sec6: AccidentalReleaseMeasures section is empty (< 30 chars)",
            );
        } else if !found!(
            written,
            r"absorb|collect|sweep|dike|sand|berm|ventilat|",
            r"吸収|吸收|回収|回收|吸附|収集|收集|围堤|围堵|通风|通風|盛土|",
            r"おがくず|乾燥|砂|沙|吸着|囲|收容|处置|處置",
        ) {
            self.med(
                "S6-NO-CLEANUP-KEYWORDS",
                "Sec6: No cleanup/containment keywords found",
            );
        }
    }

    fn handling(&mut self) {
        let section = self.section("HandlingAndStorage");
        let storage = text(at(section, "Storage"));
        let written = text(section);
        if !has_text(at(section, "SafeHandling")) && storage.trim().is_empty() {
            self.high(
                "S7-BOTH-ABSENT",
                "Sec7: Both Handling and Storage information are completely absent",
            );
            return;
        }
        if self.h_any(FLAMMABLE_LIQUID) {
            if !found!(
                written,
                r"cool|heat|ignition|flame|spark|火気|冷所|远离|冷暗|炎|点火"
            ) {
                self.med(
                    "S7-FLAMMABLE-NO-HEAT-KW",
                    "Sec7: H224/225/226 but no heat/ignition source keywords",
                );
            }
            if !found!(
                storage,
                r"\d+\s*[°℃]|\d+\s*degrees?|below\s+\d+|",
                r"涼しい|冷所|冷暗|low temperature|冷凉处|低温|",
                r"keep cool|cool place|cool.*area|cool.*dry|cool.*location|阴凉|陰涼",
            ) {
                self.med(
                    "S7-FLAMMABLE-NO-STORAGE-TEMP",
                    "Sec7: Flammable H-code but no specific storage temperature found",
                );
            }
        }
        if self.h_any(&["H260", "H261", "H250"])
            && !found!(written, r"dry|moisture|water|乾燥|防湿|水分|湿気")
        {
            self.med(
                "S7-WATER-REACTIVE-NO-DRY",
                "Sec7: H260/261/250 but no dry/moisture keywords",
            );
        }
        if self.h_any(&[
            "H330", "H331", "H332", "H333", "H334", "H335", "H224", "H225", "H226",
        ]) && !found!(written, r"ventilat|exhaust|fume hood|換気|局排|通风|排気")
        {
            self.med(
                "S7-VOLATILE-NO-VENTILATION",
                "Sec7: Volatile/toxic H-code but no ventilation keywords",
            );
        }
    }

    fn exposure(&mut self) {
        let section = self.section("ExposureControlPersonalProtection");
        let controls = first(
            section,
            &["AppropriateEngineeringControls", "EngineeringControls"],
        );
        let equipment = at(section, "PersonalProtectionEquipment");
        let limits = text(first(section, &["OccupationalExposureLimits", "OEL"]));
        let has_limits = !limits.trim().is_empty();
        if !has_text(controls) && !has_text(equipment) && !has_limits {
            self.high(
                "S8-ALL-ABSENT",
                "Sec8: EngineeringControls, PPE, and OEL all absent",
            );
            return;
        }
        if self.hazardous() {
            let filled = [
                "EyeProtection",
                "HandProtection",
                "RespiratoryProtection",
                "SkinProtection",
                "BodyProtection",
            ]
            .into_iter()
            .filter(|kind| has_text(at(equipment, kind)))
            .count();
            if filled < 2 {
                self.med(
                    "S8-FEW-PPE-FIELDS",
                    format!(
                        "Sec8: Hazardous product with fewer than 2 PPE sub-fields populated ({filled})"
                    ),
                );
            }
            if !has_text(controls) && has_text(equipment) {
                self.med(
                    "S8-NO-ENG-CONTROLS",
                    "Sec8: Hazardous product has PPE but no engineering controls (local \
                     exhaust/ventilation) specified",
                );
            }
            if !self.mixture && !has_limits {
                self.med(
                    "S8-NO-OEL",
                    "Sec8: Hazardous single-substance product with no OEL",
                );
            }
        }
        if has_limits
            && !found!(
                limits,
                r"\d+\.?\d*[*＊]*\s*(mg/m|ppm|mg/L|f/cc|µg|μg)|",
                r"(mg/m\d*|ppm|mg/L)[^0-9A-Za-z]{0,5}\d+\.?\d*",
            )
            && !found!(
                limits,
                r"設定されていない|not established|not set|no limit|not available|情報なし|なし|N/A|",
                r"does not contain|含有していない|含まれていない|限界値.*含有|",
                r"no hazardous material|no applicable|not required|no substances.*limit|",
                r"没有.*接触限值|无职业接触限值|不适用|无需监控|",
                r"未制订|无资料|不监控|监视.*不.*含|该产品不含|不要求|未設定|",
                r"使用粉尘的职业接触限值|在控制.*职业接触限值|",
                r"不含.*職業接觸限值|不含.*職業暴露極限值|不含.*职业接触限值|",
                r"无.*职业接触限值的物质|無相關|無資料|\b無\b|\b无\b|",
                r"no.*biological.*limit|not.*allocated|無職業接觸限值|未建立職業接觸限值|",
                // A dash for "none", as in "TWA：－".
                r"[：:]\s*[-－—]\s*[；;]|[：:]\s*[-－—]\s*$",
            )
        {
            self.med(
                "S8-OEL-NO-NUMERIC",
                "Sec8: OEL present but contains no numeric value (ppm/mg/m³ etc.)",
            );
        }
        if self.h_any(&["H314"])
            && !found!(
                text(section),
                r"face shield|goggles|フェイス|ゴーグル|面罩|护目"
            )
        {
            self.med(
                "S8-H314-NO-FACE-SHIELD",
                "Sec8: H314 (corrosive) but no face shield/goggles keywords",
            );
        }
        let gloves = text(at(equipment, "HandProtection"));
        if self.h_any(&["H314", "H315", "H316", "H317"])
            && !gloves.trim().is_empty()
            && !found!(
                gloves,
                r"nitrile|butyl|neoprene|rubber|latex|viton|PVC|polyethylene|",
                r"ニトリル|ブチル|ネオプレン|ゴム|丁腈|丁基|氯丁|橡胶|橡膠",
            )
        {
            self.med(
                "S8-SKIN-NO-GLOVE-MATERIAL",
                "Sec8: Skin/corrosive H-code but glove material not specified",
            );
        }
        let respirator = text(at(equipment, "RespiratoryProtection"));
        if self.h_any(&["H330", "H331", "H332", "H333", "H334", "H335"])
            && !respirator.trim().is_empty()
            && !found!(
                respirator,
                r"P1|P2|P3|A1|ABEK|FFP|half mask|full face|SCBA|organic vapou?r|",
                r"防毒|防じん|送気|有机蒸气|防尘|half-face|full-face",
            )
        {
            self.med(
                "S8-INHAL-NO-RESP-TYPE",
                "Sec8: Inhalation H-code but respirator type not specified",
            );
        }
    }

    fn properties(&mut self) {
        let section = self.section("PhysicalChemicalProperties");
        let base = at(section, "BasePhysicalChemicalProperties");
        let others = items(at(section, "OtherPhysicalChemicalProperty"));
        let state = string(at(base, "PhysicalState"));
        if state.is_empty() && string(first(base, &["Colour", "Appearance"])).is_empty() {
            self.high(
                "S9-NO-COLOUR-STATE",
                "Sec9: Both Colour/Appearance and PhysicalState are absent",
            );
        }
        if self.hazardous() && string(at(base, "Odour")).is_empty() {
            self.med(
                "S9-NO-ODOUR",
                "Sec9: Odour not extracted for hazardous product",
            );
        }

        let density = first(section, &["Densities", "Density"]);
        let densities = numbers(density);
        let written = text(density) + &text(at(base, "RelativeDensity"));
        if matches!(written.trim(), "" | "情報なし" | "N/A" | "no data") && densities.is_empty()
        {
            self.med(
                "S9-NO-DENSITY",
                "Sec9: Density/RelativeDensity not extracted",
            );
        }
        if !has_text(at(at(section, "Solubilities"), "WaterSolubility"))
            && !found!(
                text(at(section, "OtherPhysicalChemicalProperty")),
                r"水溶|水分散|water\s*solub|溶解度|solubility",
            )
        {
            self.med("S9-NO-WATER-SOL", "Sec9: Water solubility not extracted");
        }

        let flash = self.flash_and_boiling_point(section);
        self.state_changes(section, &state);
        self.auto_ignition(section, &others, flash);

        if self.h_any(&["H224", "H225", "H226", "H330", "H331", "H332"])
            && !has_text(first(section, &["VapourPressure", "VaporPressure"]))
        {
            self.med(
                "S9-NO-VAPOUR-PRESSURE",
                "Sec9: Volatile/flammable H-code but no vapour pressure extracted",
            );
        }
        let named = others
            .iter()
            .copied()
            .find(|p| string(at(p, "ItemName")).to_lowercase().contains("ph"));
        let ph: Vec<&Value> = named
            .into_iter()
            .chain(Some(first(base, &["pH", "ph"])).filter(|v| !is_empty(v)))
            .collect();
        for value in ph.iter().flat_map(|v| numbers(v)) {
            if !(0.0..=14.0).contains(&value) {
                self.med(
                    "S9-PH-RANGE",
                    format!("Sec9: pH value {value} is outside 0 to 14"),
                );
            }
        }
        if self.h_any(&["H314", "H290"]) && ph.is_empty() {
            self.med(
                "S9-CORROSIVE-NO-PH",
                "Sec9: Corrosive/metal-corrosive H-code (H314/H290) but no pH extracted",
            );
        }
        if let Some(value) = densities.iter().find(|d| !(0.1..=25.0).contains(*d)) {
            self.med(
                "S9-DENSITY-RANGE",
                format!("Sec9: Density value {value} g/cm³ is outside 0.1 to 25"),
            );
        }
    }

    /// Returns the flash point.
    fn flash_and_boiling_point(&mut self, section: &Value) -> Option<f64> {
        let flash_points = at(section, "FlashPoint");
        let flash = numbers(flash_points).first().copied();
        let boiling = numbers(at(section, "BoilingPointRelated")).first().copied();
        let written = text(flash_points);
        if flash.is_none()
            && found!(written, r"[a-z぀-ヿ]")
            && !found!(
                written,
                r"\d|情報なし|not applicable|n/a|なし|no data|",
                r"沸騰するまで引火せず|引火しない|非引火性|不燃|",
                r"None detected|not detected|no flash point detected|not measurable",
            )
        {
            self.high(
                "S9-FLASH-POINT-NOT-NUMERIC",
                format!(
                    "Sec9: Flash point value is not numeric: '{}'",
                    start(&written)
                ),
            );
        }
        if self.h_any(FLAMMABLE_LIQUID) && is_empty(flash_points) {
            self.med(
                "S9-FLAMMABLE-NO-FP",
                format!(
                    "Sec9: {} present but no flash point extracted",
                    self.h_of(FLAMMABLE_LIQUID)
                ),
            );
        }
        if let Some(flash) = flash {
            if !(-220.0..=400.0).contains(&flash) {
                self.med(
                    "S9-FLASH-POINT-RANGE",
                    format!("Sec9: Flash point {flash}°C is outside -220 to 400°C range"),
                );
            }
            if self.h_any(&["H224"]) && flash >= 23.0 {
                self.med(
                    "S9-H224-FP-TOO-HIGH",
                    format!("Sec9: H224 but flash point {flash}°C >= 23°C (GHS requires < 23°C)"),
                );
            }
            if self.h_any(&["H226"])
                && !self.h_any(&["H224", "H225"])
                && !(23.0..60.0).contains(&flash)
            {
                self.med(
                    "S9-H226-FP-RANGE",
                    format!("Sec9: H226 alone but flash point {flash}°C is outside 23-60°C range"),
                );
            }
            if let Some(boiling) = boiling.filter(|boiling| flash >= *boiling) {
                self.med(
                    "S9-FP-GTE-BP",
                    format!(
                        "Sec9: Flash point {flash}°C >= boiling point {boiling}°C (physically \
                         impossible)"
                    ),
                );
            }
        }
        if let Some(boiling) = boiling.filter(|b| !(-200.0..=3000.0).contains(b)) {
            self.med(
                "S9-BP-RANGE",
                format!("Sec9: Boiling point {boiling}°C outside -200 to 3000°C"),
            );
        }
        flash
    }

    fn state_changes(&mut self, section: &Value, state: &str) {
        let given = |key| {
            let value = at(section, key);
            has_text(value) || !numbers(value).is_empty()
        };
        if found!(state, r"liquid|液") && !given("BoilingPointRelated") {
            self.med(
                "S9-LIQUID-NO-BP",
                "Sec9: PhysicalState is liquid but no boiling point extracted",
            );
        }
        if found!(state, r"solid|固体|固形|crystalline|晶") && !given("MeltingPointRelated") {
            self.med(
                "S9-SOLID-NO-MP",
                "Sec9: PhysicalState is solid/crystalline but no melting point extracted",
            );
        }
    }

    fn auto_ignition(&mut self, section: &Value, others: &[&Value], flash: Option<f64>) {
        let field = at(section, "AutoIgnitionTemperature");
        let named = |property: &&&Value| {
            found!(
                string(at(property, "ItemName")),
                r"auto.ignit|autoignit|自然発火|自燃"
            )
        };
        if self.h_any(FLAMMABLE_LIQUID)
            && !has_text(field)
            && !others
                .iter()
                .filter(named)
                .any(|property| has_text(property))
        {
            self.med(
                "S9-FLAMMABLE-NO-AUTOIGN",
                "Sec9: Flammable H-code but no auto-ignition temperature extracted",
            );
        }
        let mut temperatures = numbers(field);
        if temperatures.is_empty() {
            temperatures = others
                .iter()
                .filter(named)
                .flat_map(|p| numbers(p))
                .collect();
        }
        if let Some(flash) = flash
            && let Some(auto) = temperatures.into_iter().find(|t| *t < flash)
        {
            self.med(
                "S9-AUTOIGN-BELOW-FP",
                format!("Sec9: Auto-ignition temperature {auto}°C is below flash point {flash}°C"),
            );
        }
    }

    fn stability(&mut self) {
        let section = self.section("StabilityReactivity");
        let written = text(section);
        if chars(&written) < 30 {
            self.med(
                "S10-EMPTY",
                "Sec10: StabilityReactivity section is empty (< 30 chars)",
            );
            return;
        }
        if !found!(
            written,
            r"avoid|heat|temperature|incompatible|oxidiz|decompos|acid|reaction|processing|",
            r"酸化|禁止|分解|stable|stability|",
            r"安定|稳定|穩定|反応|反应|反應|氧化|不相容|避免|conditions|条件|materials|物質",
        ) {
            self.med(
                "S10-NO-STABILITY-KEYWORDS",
                "Sec10: No stability/reactivity keywords found",
            );
        }
        let reactive = &[
            "H240", "H241", "H242", "H260", "H261", "H270", "H271", "H272", "H290",
        ];
        if self.h_any(reactive)
            && !has_text(at(section, "IncompatibleMaterials"))
            && !found!(
                written,
                r"incompatible|禁水|water|acid|alkali|oxidiz|避ける|禁止|回避|不相容"
            )
        {
            self.med(
                "S10-NO-INCOMPATIBLE",
                format!(
                    "Sec10: Reactive H-codes {} present but no incompatible materials mentioned",
                    self.h_of(reactive)
                ),
            );
        }
        if self.h_any(&[
            "H200", "H201", "H202", "H203", "H204", "H205", "H240", "H241", "H242",
        ]) && !has_text(at(section, "HazardousDecompositionProducts"))
        {
            self.med(
                "S10-NO-DECOMP-PRODUCTS",
                "Sec10: H200-H205/H240-H242 but decomposition products absent",
            );
        }
    }

    fn toxicology(&mut self) {
        let section = self.section("ToxicologicalInformation");
        let written = text(section);
        if chars(&written) < 20 {
            self.high(
                "S11-EMPTY",
                "Sec11: ToxicologicalInformation section is completely empty",
            );
            return;
        }
        // The first entry that has the field counts.
        let entries = items(section);
        let field = |key: &str| {
            let value = entries.iter().find_map(|entry| entry.get(key));
            value.map(text).unwrap_or_default()
        };
        let acute = &[
            "H300", "H301", "H302", "H310", "H311", "H312", "H330", "H331", "H332",
        ];
        if self.h_any(acute) {
            if field("AcuteToxicity").trim().is_empty() {
                self.med(
                    "S11-ACUTE-TOX-MISSING",
                    format!(
                        "Sec11: Acute-tox H-code {} but AcuteToxicity not extracted",
                        self.h_of(acute)
                    ),
                );
            } else if !found!(written, r"LD50|LC50|mg/kg|ml/kg|mg/l|µg|μg|lethal") {
                self.med(
                    "S11-NO-LD50",
                    "Sec11: Acute-tox H-code but no LD50/LC50 value text found",
                );
            }
        }
        for (codes, key, rule, message) in [
            (
                &["H315"][..],
                "SkinCorrosionIrritation",
                "S11-H315-NO-SCI",
                "Sec11: H315 present but SkinCorrosionIrritation not extracted",
            ),
            (
                &["H318", "H319"],
                "EyeDamageOrIrritation",
                "S11-H319-NO-EDI",
                "Sec11: H319/H318 present but EyeDamageOrIrritation not extracted",
            ),
            (
                &["H334"],
                "Sensitization",
                "S11-H334-NO-SENSITIZ",
                "Sec11: H334 present but Sensitization not extracted",
            ),
            (
                &["H350", "H351"],
                "Carcinogenicity",
                "S11-H350-NO-CARC",
                "Sec11: H350/H351 present but Carcinogenicity not extracted",
            ),
            (
                &["H360", "H361"],
                "ReproductiveToxicity",
                "S11-H360-NO-REPTOX",
                "Sec11: H360/H361 present but ReproductiveToxicity not extracted",
            ),
            (
                &["H370", "H371", "H372", "H373"],
                "SpecificTargetOrgan",
                "S11-H370-NO-STOT",
                "Sec11: H370-H373 present but SpecificTargetOrgan not extracted",
            ),
        ] {
            if !self.h_any(codes) {
                continue;
            }
            let value = field(key);
            if value.trim().is_empty() {
                self.med(rule, message);
            } else if key == "Carcinogenicity"
                && !found!(
                    value,
                    r"IARC|NTP|ACGIH|WHO|NIOSH|Group|Class|カテゴリ|分类|分類"
                )
            {
                self.med(
                    "S11-H350-NO-CARC-CLASS",
                    "Sec11: H350/H351 present but no IARC/NTP/ACGIH/WHO classification found",
                );
            }
        }
    }

    fn ecology(&mut self) {
        let written = text(self.section("EcologicalInformation"));
        let aquatic = &["H400", "H401", "H402", "H410", "H411", "H412", "H413"];
        let short = chars(&written) < 20;
        if short && (self.h_any(aquatic) || self.h_any(&["H420"])) {
            self.high(
                "S12-ENV-HCODE-EMPTY",
                "Sec12: Environmental H-code present but section is empty",
            );
            return;
        }
        if self.h_any(aquatic)
            && !found!(
                written,
                r"aquatic|fish|daphnia|algae|LC50|EC50|水生|魚|甲殻|藻類|水产|毒性",
            )
        {
            self.med(
                "S12-NO-AQUATIC-KEYWORDS",
                "Sec12: Environmental H-code but no aquatic toxicity keywords",
            );
        }
        if self.h_any(&["H410", "H411"])
            && !found!(
                written,
                r"biodeg|bioaccum|BCF|PersistenceDeg|",
                r"生分解|生物濃縮|生物蓄積|持続性|生态|降解|蓄积",
            )
        {
            self.med(
                "S12-H410-NO-BIODEG",
                "Sec12: H410/H411 but no biodegradability/bioaccumulation keywords",
            );
        }
        let partition = |s: &str| {
            found!(
                s,
                r"LogP|Kow|BCF|partition coefficient|分配係数|辛醇|log P|オクタノール"
            )
        };
        // JIS Z 7253 allows the partition coefficient in section 9 too.
        let others = at(
            self.section("PhysicalChemicalProperties"),
            "OtherPhysicalChemicalProperty",
        );
        if self.h_any(aquatic)
            && !partition(&written)
            && !items(others)
                .iter()
                .any(|p| partition(&string(at(p, "ItemName"))) && !numbers(p).is_empty())
        {
            self.med(
                "S12-NO-LOGP",
                "Sec12: Environmental H-code but no LogP/Kow/BCF value (checked Sec9 and Sec12)",
            );
        }
        if self.hazardous() && short {
            self.med(
                "S12-HAZARDOUS-EMPTY",
                "Sec12: Hazardous product with empty EcologicalInformation",
            );
        }
        if self.h_any(&["H420"]) && !found!(written, r"ODP|ozone|stratosph|オゾン|臭氧|ODS") {
            self.med(
                "S12-H420-NO-OZONE",
                "Sec12: H420 (ozone depleter) present but no ODP/ozone keywords",
            );
        }
    }

    fn disposal(&mut self) {
        let written = text(self.section("DisposalConsiderations"));
        if written.trim().is_empty() {
            self.med(
                "S13-EMPTY",
                "Sec13: DisposalConsiderations section is empty",
            );
        } else if !found!(
            written,
            r"inciner|landfill|waste|regulation|dissipat|",
            r"廃棄|廢棄|廃液|廢液|焼却|焚烧|焚燒|废物|廢物|処分|処理|處理|",
            r"处置|處置|废弃|丢弃|弃置|规章|法规|消散|气瓶|氣瓶|返.*供[应應]商|法規",
        ) {
            self.med(
                "S13-NO-DISPOSAL-KEYWORDS",
                "Sec13: No disposal method or regulation keywords found",
            );
        }
    }

    fn transport(&mut self) {
        let written = text(self.section("TransportInformation"));
        if chars(&written) <= 10 {
            self.med(
                "S14-MISSING",
                "Sec14: TransportInformation section is missing",
            );
            return;
        }
        let has_number = found!(
            written,
            r"\bUN\s?\d{4}\b|UN\s*No[\.\s]*[)）]?\s*[：:]\s*\d{4}|",
            r"聯合國編號[^0-9]{0,10}\d{4}|联合国编号[^0-9]{0,10}\d{4}|",
            r"联合国危险货物编号[^0-9]{0,10}\d{4}",
        );
        if !has_number {
            let goods = &[
                "H224", "H225", "H226", "H270", "H271", "H272", "H300", "H301", "H302", "H310",
                "H311", "H314", "H330", "H331", "H332",
            ];
            if self.h_any(goods)
                && !found!(
                    written,
                    r"not regulated|非危険物|not dangerous|無資料|規制されていない|規制対象外|",
                    r"危険物に該当しない|not subject|no regulation|非危险|该当なし|该当しない|",
                    r"not classify|not applicable|n/a",
                )
            {
                self.med(
                    "S14-DG-NO-UN",
                    format!(
                        "Sec14: Dangerous goods H-codes {} present but no UN number found",
                        self.h_of(goods)
                    ),
                );
            }
            return;
        }
        if let Some(number) = regex!(r"\bUN[-\s]?\d+\b")
            .find_iter(&written)
            .map(|m| m.as_str())
            .find(|number| !found!(number, r"^UN\s?\d{4}$"))
        {
            self.med(
                "S14-UN-FORMAT",
                format!("Sec14: UN number format not matching UN+4digits: '{number}'"),
            );
        }
        // NFKC has turned Ⅱ into II, so a Roman numeral alone is not recognised.
        if !found!(
            written,
            r"packing group|PG\s?[IVX]+|危険物容器|容器等級|容器包装等級|",
            r"包裝類別|包裝等級|包装类别",
        ) {
            self.med(
                "S14-NO-PACKING-GROUP",
                "Sec14: UN number found but Packing Group not extracted",
            );
        }
        if !found!(
            written,
            r"proper shipping|品名|品番|shipping name|品目名|",
            r"聯合國運輸名稱|运输名称|運輸名稱",
        ) {
            self.med(
                "S14-NO-SHIPPING-NAME",
                "Sec14: UN number found but Proper Shipping Name not extracted",
            );
        }
    }

    fn regulation(&mut self) {
        let written = text(self.section("RegulatoryInformation"));
        if written.trim().is_empty() {
            self.med("S15-EMPTY", "Sec15: RegulatoryInformation section is empty");
            return;
        }
        if !found!(
            written,
            r"law|regulation|安全衛生|化審法|消防法|毒劇法|化管法|GB|REACH|OSHA|RoHS|CLP|",
            r"規制|法令|法律|规定|立法|条例|基準|指令|directive|労働基準|化学物質|",
            r"办法|规范|規範|名录|名錄|管制|IECSC|化学品|危险化学|安全生产|环境管理",
        ) {
            self.med(
                "S15-NO-LAW-KEYWORDS",
                "Sec15: No recognizable law or regulation keywords",
            );
        }
        if self.lang == "ja"
            && !found!(written, r"安衛法|化審法|毒劇法|消防法|化管法|PRTR|安全衛生")
        {
            self.med(
                "S15-JA-NO-JA-LAW",
                "Sec15: Japanese SDS but no Japanese law reference found",
            );
        }
        if self.lang == "zh-cn" && !found!(written, r"GB\s*\d|GBZ|GB/T|国家标准") {
            self.med(
                "S15-ZHCN-NO-GB",
                "Sec15: zh-cn SDS but no GB standard reference found",
            );
        }
        let listed = &["H340", "H341", "H350", "H351", "H400", "H410"];
        if self.lang == "ja"
            && self.h_any(listed)
            && !found!(written, r"(?-i)PRTR|化管法|化学物質管理促進")
        {
            self.med(
                "S15-JA-NO-PRTR",
                format!(
                    "Sec15: Japanese SDS with {} but no PRTR/化管法 reference",
                    self.h_of(listed)
                ),
            );
        }
    }

    fn dates(&mut self) {
        let sheet = self.section("Datasheet");
        let issued = narrow(at(sheet, "IssueDate"));
        let revised: Vec<String> = items(at(sheet, "RevisionDate"))
            .into_iter()
            .map(narrow)
            .filter(|date| !date.is_empty())
            .collect();
        let other = text(self.section("OtherInformation"));
        let dates: Vec<&str> = Some(issued.as_str())
            .filter(|date| !date.is_empty())
            .into_iter()
            .chain(revised.iter().map(String::as_str))
            .chain(
                regex!(r"\d{4}-\d{2}-\d{2}")
                    .find_iter(&other)
                    .map(|m| m.as_str()),
            )
            .collect();
        let is_date = |date: &str| found!(date, r"^[0-9]{4}-[0-9]{2}-[0-9]{2}$");
        if dates.is_empty() {
            self.med(
                "S16-NO-DATE",
                "Sec16: SDS date (IssueDate/RevisionDate) not extracted",
            );
        }
        // The first problem of the first three dates.
        for date in dates.into_iter().take(3) {
            let year = date.get(..4).and_then(|y| y.parse::<i32>().ok());
            let (rule, message) = match year {
                Some(year) if is_date(date) && !(2000..=2030).contains(&year) => (
                    "S16-DATE-YEAR-RANGE",
                    format!("Sec16: Date year {year} outside 2000-2030 range"),
                ),
                Some(year) if is_date(date) && year < 2020 => (
                    "S16-DATE-OLD",
                    format!("Sec16: SDS date {date} is before 2020 (older than 5 years)"),
                ),
                Some(_) if is_date(date) => continue,
                _ => (
                    "S16-DATE-FORMAT",
                    format!("Sec16: Date format is not YYYY-MM-DD: '{date}'"),
                ),
            };
            self.med(rule, message);
            break;
        }
        if is_date(&issued)
            && let Some(date) = revised.iter().find(|d| is_date(d) && **d < issued)
        {
            self.high(
                "S16-REVISION-BEFORE-ISSUE",
                format!(
                    "Sec16: RevisionDate ({date}) precedes IssueDate ({issued}) — likely date swap"
                ),
            );
        }
    }

    fn across_sections(&mut self) {
        let lang = self.lang;
        if found!(text(self.root), r"\[insert|\[記入|PLACEHOLDER|TODO\b|TBD\b") {
            self.high(
                "CX-PLACEHOLDER",
                "Cross: Placeholder text detected ([insert / [記入 / PLACEHOLDER / TODO / TBD)",
            );
        }
        let filled = SECTIONS
            .iter()
            .filter(|key| chars(&text(self.section(key))) > 10)
            .count();
        if filled < 10 {
            self.high(
                "CX-FEW-SECTIONS-HIGH",
                format!("Cross: Fewer than 10 of 16 JIS sections are populated ({filled}/16)"),
            );
        } else if filled < 13 {
            self.med(
                "CX-FEW-SECTIONS-MED",
                format!("Cross: Fewer than 13 of 16 JIS sections are populated ({filled}/16)"),
            );
        }
        if self.h_any(&["H290"])
            && !found!(
                text(self.section("Composition")),
                r"acid|chloride|chloro|fluor|sulfate|hydro|酸|塩化|フッ化|氯|氟|硫",
            )
        {
            self.med(
                "CX-H290-NO-ACID",
                "Cross: H290 (corrosive to metals) but no acid/halide keywords in composition",
            );
        }
        if self.chinese()
            && let Some(key) = ["HazardIdentification", "Composition"]
                .into_iter()
                .find(|key| found!(text(self.section(key)), r"[ぁ-ゖ]"))
        {
            self.high(
                "CX-JA-TEXT-IN-ZH-SDS",
                format!(
                    "Cross: Japanese hiragana found in {key} of {lang} SDS (LLM language \
                     contamination — e.g. '分類できない' in Classification)"
                ),
            );
        }
        self.repeated_text();

        let count = self.components().len();
        let families: BTreeMap<_, usize> =
            self.h.iter().fold(BTreeMap::new(), |mut families, code| {
                *families.entry(&code[1..2]).or_default() += 1;
                families
            });
        if let (true, [(family, codes @ 2..)]) = (
            self.mixture && count > 3,
            &families.into_iter().collect::<Vec<_>>()[..],
        ) {
            let message = format!(
                "Cross: All {codes} H-codes are from one family (H{family}xx) for a mixture with \
                 {count} components — possible partial extraction"
            );
            self.med("CX-SINGLE-HCODE-FAMILY", message);
        }
    }

    /// The same prose in two sections, reported once for each later section.
    fn repeated_text(&mut self) {
        fn prose<'v>(value: &'v Value, out: &mut Vec<&'v str>) {
            match value {
                // Long names and identifiers have few spaces.
                Value::String(s) => {
                    if s.chars().count() >= 100 && s.matches(' ').count() >= 5 {
                        out.push(s.trim());
                    }
                }
                Value::Array(a) => a.iter().for_each(|v| prose(v, out)),
                Value::Object(o) => o.values().for_each(|v| prose(v, out)),
                _ => {}
            }
        }
        let mut seen: HashMap<&str, &str> = HashMap::new();
        for key in SECTIONS {
            let mut texts = Vec::new();
            prose(self.section(key), &mut texts);
            for written in texts {
                match seen.get(written) {
                    Some(earlier) if *earlier != key => {
                        self.med(
                            "CX-DUPLICATE-SECTION-TEXT",
                            format!(
                                "Cross: Identical text (>100 chars) found in {earlier} and {key} \
                                 (copy-paste artefact)"
                            ),
                        );
                        break;
                    }
                    _ => {
                        seen.insert(written, key);
                    }
                }
            }
        }
    }

    fn stale_date(&mut self, this_year: i32) {
        let date = narrow(at(self.section("Datasheet"), "RevisionDate"));
        let year = date.get(..4).and_then(|year| year.parse::<i32>().ok());
        if year.is_some_and(|year| this_year - year > 5) {
            self.med(
                "CROSS-STALE-DATE",
                format!("Revision date {date} is over 5 years old"),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn rules(report: &Report) -> Vec<&str> {
        let mut rules: Vec<_> = report.issues.iter().map(|i| i.rule).collect();
        rules.sort_unstable();
        rules
    }

    /// The expected rules are the output of the original `quality_check.py`;
    /// together the documents trigger every rule it has.
    #[test]
    fn findings_are_those_of_the_original_script() {
        let cases: Vec<Value> =
            serde_json::from_str(include_str!("../../tests/fixtures/quality_checks.json")).unwrap();
        for (n, case) in cases.iter().enumerate() {
            let report = check(&case["document"], case["lang"].as_str().unwrap(), 2027);
            assert_eq!(json!(rules(&report)), case["rules"], "case {n}");
        }
    }

    #[test]
    fn counts_and_orders_by_severity() {
        let report = check(&json!({}), "ja", 2027);

        assert_eq!(report.crit, 2);
        assert_eq!(report.issues[0].rule, "S1-NO-PRODUCT-NAME");
        assert_eq!(report.crit + report.high + report.med, report.issues.len());
        assert!(report.issues.is_sorted_by_key(|issue| issue.level));
    }

    #[test]
    fn full_width_cas_numbers_and_dates_are_read() {
        let component = |cas: &str| json!({"SubstanceIdentifiers": {"SubstanceIdentity": {"CASno": {"FullText": [cas]}}}});
        let document = json!({
            "Composition": {"CompositionAndConcentration": [component("６４－１７－５"), component("64-17-5")]},
            "Datasheet": {"IssueDate": "２０２４-01-02", "RevisionDate": ["2025-01-01"]},
        });
        let report = check(&document, "ja", 2027);
        let rules = rules(&report);

        assert!(rules.contains(&"S3-DUPLICATE-CAS"));
        assert!(
            !rules
                .iter()
                .any(|rule| rule.starts_with("S16-") || rule.starts_with("S3-CAS"))
        );
    }
}
