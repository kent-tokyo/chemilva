//! The JSON answer of [`extract_json`](super::extract_json), written without
//! first building it as a tree, which cost more than reading the sheet. Its
//! members are in alphabetical order, as a tree writes them, so each struct here
//! declares its fields in that order; a test compares the two.

use super::*;

#[derive(Serialize)]
pub(super) struct Answer<'a> {
    components: Vec<Component<'a>>,
    draft: &'a serde_json::Value,
    language: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    positions: Option<&'a serde_json::Value>,
    product_name: Option<LineOut<'a>>,
    reasons: &'a [&'static str],
    recognised: Vec<LineOut<'a>>,
    section: Option<Span>,
    status: ExtractionStatus,
    unread: Vec<LineOut<'a>>,
}

#[derive(Serialize)]
struct Component<'a> {
    cas: Cas<'a>,
    concentration: Amount<'a>,
    identity: Option<IdentityOut<'a>>,
    name: &'a str,
    reasons: &'a [&'static str],
    sources: Vec<LineOut<'a>>,
}

#[derive(Serialize)]
struct Cas<'a> {
    state: CasState,
    value: Option<&'a str>,
}

#[derive(Serialize)]
struct Amount<'a> {
    bounds: Option<BoundsOut<'a>>,
    state: ConcentrationState,
    written: &'a str,
}

#[derive(Serialize)]
struct BoundsOut<'a> {
    max: Option<&'a str>,
    max_inclusive: bool,
    min: Option<&'a str>,
    min_inclusive: bool,
    unit: AmountUnit,
}

#[derive(Serialize)]
struct IdentityOut<'a> {
    findings: &'a [String],
    status: IdentityStatus,
}

#[derive(Serialize)]
struct LineOut<'a> {
    index: usize,
    location: &'a str,
    text: &'a str,
}

fn line(l: &SourceLine) -> LineOut<'_> {
    LineOut {
        index: l.index,
        location: &l.location,
        text: &l.text,
    }
}

fn component(c: &Extracted) -> Component<'_> {
    let Extracted {
        name,
        cas,
        concentration,
        identity,
        sources,
        reasons,
    } = c;
    Component {
        cas: Cas {
            state: cas.state,
            value: cas.value.as_deref(),
        },
        concentration: Amount {
            bounds: concentration.bounds.as_ref().map(|b| BoundsOut {
                max: b.max.as_deref(),
                max_inclusive: b.max_inclusive,
                min: b.min.as_deref(),
                min_inclusive: b.min_inclusive,
                unit: b.unit,
            }),
            state: concentration.state,
            written: &concentration.written,
        },
        identity: identity.as_ref().map(|i| IdentityOut {
            findings: &i.findings,
            status: i.status,
        }),
        name,
        reasons,
        sources: sources.iter().map(line).collect(),
    }
}

impl<'a> Answer<'a> {
    pub(super) fn new(
        found: &'a Extraction,
        positions: Option<&'a serde_json::Value>,
        draft: &'a serde_json::Value,
    ) -> Self {
        // Every field is named, so that a new one is not left out unnoticed.
        let Extraction {
            status,
            language,
            product_name,
            section,
            components,
            recognised,
            unread,
            reasons,
        } = found;
        Self {
            components: components.iter().map(component).collect(),
            draft,
            language: *language,
            positions,
            product_name: product_name.as_ref().map(line),
            reasons,
            recognised: recognised.iter().map(line).collect(),
            section: *section,
            status: *status,
            unread: unread.iter().map(line).collect(),
        }
    }
}
