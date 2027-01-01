//! How far the independent kinds of evidence agree, level by level, and what to
//! ask to narrow the answer. It changes neither the candidates nor the status.
use crate::{Code, EvidenceKind, Level, Suggestion};
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    /// The CAS number and the name are looked up in the same list, so they
    /// count once.
    SubstanceList,
    TariffDescription,
    Structure,
}

const SOURCES: [Source; 3] = [
    Source::SubstanceList,
    Source::TariffDescription,
    Source::Structure,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    /// Two or more independent sources, none against, and no competing
    /// candidate at this level. Still not a ruling.
    Agreed,
    /// One source only, or something points elsewhere.
    Review,
    /// No source speaks at this level.
    Insufficient,
}

#[derive(Debug, Clone, Serialize)]
pub struct LevelAgreement {
    pub level: Level,
    /// The first candidate's code at this level.
    pub code: Option<Code>,
    pub supporting: Vec<Source>,
    pub opposing: Vec<Source>,
    pub silent: Vec<Source>,
    pub verdict: Verdict,
}

#[derive(Debug, Clone, Serialize)]
pub struct Question {
    /// The [`Product`](crate::Product) field the answer fills.
    pub field: String,
    pub question_en: &'static str,
    pub question_ja: &'static str,
    /// Accepted values, when the field has a fixed set.
    pub options: Vec<String>,
    pub why: &'static str,
}

fn source(kind: EvidenceKind) -> Option<Source> {
    match kind {
        EvidenceKind::CasNumber | EvidenceKind::SubstanceName => Some(Source::SubstanceList),
        EvidenceKind::TariffDescription => Some(Source::TariffDescription),
        EvidenceKind::Structure => Some(Source::Structure),
        EvidenceKind::ChapterNote => None,
    }
}

fn prefix(code: &Code, len: usize) -> Option<&str> {
    code.as_str().get(..len)
}

/// `structure` is the code read from the SMILES, also when it contradicted the
/// named line and so supports no candidate.
pub(crate) fn levels(result: &Suggestion, structure: Option<&str>) -> Vec<LevelAgreement> {
    let Some(first) = result.candidates.first() else {
        return Vec::new();
    };
    let mut said: Vec<(Source, Code)> = result
        .candidates
        .iter()
        .flat_map(|c| {
            c.evidence
                .iter()
                .filter_map(|e| Some((source(e.kind)?, c.code.clone())))
        })
        .collect();
    if let Some(code) = structure.and_then(|c| c.parse().ok()) {
        said.push((Source::Structure, code));
    }
    let mut out = Vec::new();
    for (level, len) in [
        (Level::Chapter, 2),
        (Level::Heading, 4),
        (Level::Subheading, 6),
    ] {
        let code = prefix(&first.code, len);
        let (mut supporting, mut opposing, mut silent) = (Vec::new(), Vec::new(), Vec::new());
        for wanted in SOURCES {
            let codes: Vec<&str> = said
                .iter()
                .filter(|(s, _)| *s == wanted)
                .filter_map(|(_, c)| prefix(c, len))
                .collect();
            match code {
                Some(code) if codes.contains(&code) => supporting.push(wanted),
                _ if codes.is_empty() => silent.push(wanted),
                _ => opposing.push(wanted),
            }
        }
        let competing = result
            .candidates
            .iter()
            .any(|c| prefix(&c.code, len) != code);
        let verdict = match (code, supporting.len()) {
            (None, _) => Verdict::Insufficient,
            // A note put the code there, without a source that names it.
            (Some(_), 0) if opposing.is_empty() => Verdict::Review,
            (Some(_), 2..) if opposing.is_empty() && !competing => Verdict::Agreed,
            _ => Verdict::Review,
        };
        out.push(LevelAgreement {
            level,
            code: code.and_then(|c| c.parse().ok()),
            supporting,
            opposing,
            silent,
            verdict,
        });
    }
    // No source speaks about national lines: one line follows the six digits.
    let lines = &first.national;
    let six = out.last().map_or(Verdict::Insufficient, |l| l.verdict);
    out.push(LevelAgreement {
        level: Level::Statistical,
        code: (lines.len() == 1).then(|| lines[0].code.clone()),
        supporting: Vec::new(),
        opposing: Vec::new(),
        silent: SOURCES.to_vec(),
        verdict: if lines.len() == 1 {
            six
        } else {
            Verdict::Insufficient
        },
    });
    out
}

pub(crate) fn questions(result: &Suggestion) -> Vec<Question> {
    result
        .missing_information
        .iter()
        .filter_map(|field| question(field, result))
        .collect()
}

fn question(field: &str, result: &Suggestion) -> Option<Question> {
    let yes_no = || vec!["true".to_string(), "false".to_string()];
    let (question_en, question_ja, options, why): (_, _, Vec<String>, _) = match field {
        "cas" => (
            "What is the CAS registry number of the substance?",
            "物質のCAS登録番号は何ですか。",
            Vec::new(),
            "It identifies the substance in the list.",
        ),
        "name" => (
            "What is the chemical name of the substance?",
            "物質の化学名は何ですか。",
            Vec::new(),
            "Tariff lines are looked up by name.",
        ),
        "smiles" => (
            "What is the structure of the substance, as SMILES?",
            "物質の構造をSMILESで示してください。",
            Vec::new(),
            "Chapter 28 and 29 headings follow from the structure.",
        ),
        "composition" => (
            "Is it one chemically defined substance, a solution or a preparation?",
            "単一の化学物質ですか、溶液ですか、調製品ですか。",
            [
                "substance",
                "isomer_mixture",
                "aqueous_solution",
                "stabilized",
                "solution_in_solvent",
                "preparation",
            ]
            .map(String::from)
            .into(),
            "Chapters 28 and 29 take separate chemically defined substances.",
        ),
        "composition.for_safety_or_transport_only" => (
            "Is the solvent used only because safety or transport requires it?",
            "溶媒は、安全または輸送上の理由だけで使っていますか。",
            yes_no(),
            "Another reason makes the goods a preparation.",
        ),
        "composition.suited_to_specific_use" => (
            "Does the solvent make the product suited to a particular use?",
            "溶媒により、特定の用途に適した製品になっていますか。",
            yes_no(),
            "Such a product is a preparation.",
        ),
        "preparation_function" => (
            "What is the preparation for?",
            "この調製品の用途は何ですか。",
            Vec::new(),
            "Chapter 38 headings are chosen by function.",
        ),
        "subheading" => (
            "Which of the subheadings describes the goods?",
            "どの号の記述が当てはまりますか。",
            result
                .candidates
                .iter()
                .flat_map(|c| c.subheadings.iter().map(|s| s.code.to_string()))
                .collect(),
            "The heading is split further.",
        ),
        "chapter_31_listed_goods" => (
            "Is it among the goods listed in the notes to chapter 31?",
            "第31類の注に掲げる物品に当たりますか。",
            yes_no(),
            "Headings 31.02 to 31.05 take only those goods.",
        ),
        _ => return None,
    };
    Some(Question {
        field: field.into(),
        question_en,
        question_ja,
        options,
        why,
    })
}
