use chemilva_core::Percent;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Closed concentration interval in percent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Interval {
    pub min: Percent,
    pub max: Percent,
}

/// CLP limits are written for w/w (solids, liquids) and v/v (gases); a mole
/// basis cannot be used with them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    MassPercent,
    VolumePercent,
    MolePercent,
}

/// Physical state of the mixture, needed where a limit differs for gases.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PhysicalState {
    SolidOrLiquid,
    Gas,
}

/// Exposure route of an acute toxicity estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Route {
    /// mg/kg body weight
    Oral,
    /// mg/kg body weight
    Dermal,
    /// ppmV
    Gas,
    /// mg/l
    Vapour,
    /// mg/l
    DustMist,
}

/// A published concentration limit for one category of one ingredient.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecificLimit {
    /// The category this limit leads to, as published (`1A`, `1B`, `1`, `2`).
    pub category: String,
    /// Concentration at or above which the ingredient gives that category.
    pub min: Percent,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Component {
    pub id: String,
    pub concentration: Interval,
    pub basis: Basis,
    /// Published classification of this ingredient per endpoint, as written by
    /// the source (any language `chemilva-ghs` reads). The key is an endpoint
    /// name or key. An endpoint that is absent is *unknown*, not "not hazardous".
    #[serde(default)]
    pub classifications: BTreeMap<String, String>,
    /// Measured or derived acute toxicity estimates. Without one, the
    /// conversion value of the published category is used.
    #[serde(default)]
    pub ate: BTreeMap<Route, f64>,
    /// Multiplying factor for an Acute 1 ingredient (from its L(E)C50).
    #[serde(default)]
    pub m_acute: Option<u32>,
    /// Multiplying factor for a Chronic 1 ingredient (from its NOEC and
    /// degradability).
    #[serde(default)]
    pub m_chronic: Option<u32>,
    /// Specific concentration limits published for this ingredient (CLP Annex VI
    /// column "Specific Conc. Limits"), per endpoint name or key. Where one is
    /// given, it replaces the generic limit of that category for this ingredient
    /// (Annex I 1.1.2.3). An endpoint that is not listed uses the generic limits.
    #[serde(default)]
    pub specific_limits: BTreeMap<String, Vec<SpecificLimit>>,
    /// True where the additivity approach cannot be used for this ingredient
    /// (e.g. strong acids and bases, CLP 3.2.3.3.4); the 1 % / 3 % limits apply.
    #[serde(default)]
    pub additivity_not_applicable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mixture {
    pub id: String,
    /// Caller assertion that the components account for the whole mixture.
    pub complete: bool,
    #[serde(default)]
    pub state: Option<PhysicalState>,
    /// mm²/s at 40 °C, for aspiration hazard.
    #[serde(default)]
    pub kinematic_viscosity_40c: Option<f64>,
    pub components: Vec<Component>,
}

/// Rule sets. More can be added; none is selected implicitly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum RuleBook {
    /// Regulation (EC) No 1272/2008, Annex I, consolidated text of 2025-09-01.
    Clp,
    /// JIS Z 7252:2019 (GHS Rev.6 as adopted in Japan), with the generic
    /// concentration limits of NITE-Gmiccs logic Ver.3.1 where JIS and CLP agree.
    Jis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Reason {
    /// The concentration intervals reach different results at their ends.
    Straddles,
    /// An ingredient large enough to change the result has no usable
    /// classification, or part of the composition is unaccounted for.
    UnknownComponents,
    /// An input needed by the rule is missing (see `detail`).
    MissingInput,
    /// A basis or value the rule cannot use.
    UnsupportedInput,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Verdict {
    /// The most severe category the rule reaches (`1A` before `1B` before `2`).
    Classified { category: String },
    /// All needed ingredient data are present and no category is reached.
    NotClassified,
    /// The rules cannot decide with what was supplied. Never read as safe.
    Undetermined {
        reason: Reason,
        detail: String,
        /// For `straddles`: the mildest and the most severe result found
        /// anywhere in the stated ranges (not the results at the minimum and
        /// maximum concentrations; the names are kept for compatibility).
        at_lower: Option<String>,
        at_upper: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Contribution {
    pub component_id: String,
    /// The published category token that counted.
    pub category: String,
    pub concentration: Interval,
    /// Multiplying factor applied, when the rule has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub factor: Option<u32>,
}

/// How a concentration range was searched (acute toxicity only: its result is
/// not monotone in the concentrations, so the ranges are searched, not just
/// their ends).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Search {
    /// Components whose concentration is a range (more than 14 are refused).
    pub ranged_components: usize,
    /// Compositions evaluated: the corners of the feasible region and the
    /// points where the formula changes (unknown share exactly 10 %).
    pub points_evaluated: usize,
    /// True when more ranged components were given than can be searched; no
    /// result is given then.
    pub limit_reached: bool,
    /// True when the 100 % limit on the sum of the concentrations restricted
    /// the search (compositions that add up to more than 100 % are not
    /// evaluated, and a complete mixture adds up to exactly 100 %).
    pub total_limited: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    /// Stable endpoint key as `chemilva_ghs::endpoint_key` returns it; acute
    /// toxicity is reported per route (`acute_toxicity_oral`, ...).
    pub endpoint: String,
    pub verdict: Verdict,
    /// The provision applied.
    pub rule: String,
    /// The limits used, as written in the provision.
    pub cutoffs: Vec<String>,
    pub contributions: Vec<Contribution>,
    pub limitations: BTreeSet<String>,
    /// Present when concentration ranges were searched.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<Search>,
    /// What would settle a `straddles` verdict; only given by
    /// [`classify_explained`](crate::classify_explained).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<Resolution>,
}

/// One sub-range of an ingredient's stated range and the result it gives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    pub min: Percent,
    pub max: Percent,
    /// The category the endpoint reaches when the ingredient lies in
    /// `min..=max`; `None` is "not classified". The other ranges stay as stated.
    pub category: Option<String>,
}

/// An ingredient whose concentration alone settles a held result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pivot {
    pub component_id: String,
    /// The range as stated.
    pub stated: Interval,
    /// The stated range cut into pieces that each decide the endpoint. Where two
    /// neighbours differ, the result changes at the start of the second.
    pub parts: Vec<Part>,
}

/// How far the search for what would settle a held result got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum ResolutionStatus {
    /// One ingredient's concentration alone settles it (`pivotal`).
    OneIngredient,
    /// Two or three ingredients together settle it (`sets`).
    SeveralIngredients,
    /// Only some sub-ranges of one ingredient settle it (`partial`).
    Partly,
    /// Something other than a range is missing (for example a classification).
    MissingData,
    /// No set of up to three ingredients settles it.
    MoreThanThree,
    /// The search ended at its limit before it could tell.
    SearchLimit,
}

/// A sub-range in which an ingredient does not settle the result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Open {
    pub min: Percent,
    pub max: Percent,
    /// `None` when the search ended at its limit before looking here.
    pub reason: Option<Reason>,
    /// Ingredients without a usable classification, for `unknown_components`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<String>,
}

/// An ingredient that settles the result in part of its range only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Partial {
    pub component_id: String,
    pub stated: Interval,
    pub parts: Vec<Part>,
    pub open: Vec<Open>,
}

/// Two or three ingredients that settle the result together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Group {
    pub component_ids: Vec<String>,
    /// False when every sampled value decided it but not all values were shown to.
    pub proven: bool,
}

/// Why a result straddles and what would settle it (computed by classifying
/// again with ranges narrowed; no rule is repeated).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Resolution {
    pub status: ResolutionStatus,
    pub ranged_components: usize,
    /// Ingredients whose own concentration settles the result over every value
    /// of their range that can exist, the others staying within their ranges.
    pub pivotal: Vec<Pivot>,
    /// Ingredients that settle it in some of their range only.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub partial: Vec<Partial>,
    /// Smallest groups (two or three) that settle it together.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sets: Vec<Group>,
    /// True when some part of the search ended at its evaluation limit.
    pub limit_reached: bool,
    pub advice: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    pub mixture_id: String,
    pub rule_book: RuleBook,
    pub outcomes: Vec<Outcome>,
    /// Physical hazards: they follow from tests on the mixture, not from
    /// ingredient categories.
    pub requires_testing: Vec<String>,
    /// Hazard classes this engine does not evaluate.
    pub not_evaluated: Vec<String>,
    pub limitations: BTreeSet<String>,
}
