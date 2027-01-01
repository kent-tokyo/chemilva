//! Rule-based GHS hazard classification of a mixture from the published
//! categories and concentrations of its ingredients.
//!
//! This applies the *calculation* rules of the classification regulation (the
//! additivity formula for acute toxicity, summation of corrosive/irritant and
//! aquatic ingredients, generic concentration limits). It does not use test
//! data on the mixture itself, expert judgement or bridging principles, which
//! take precedence in a real classification, and it does not decide legal
//! compliance. Anything it cannot decide is reported as
//! [`Verdict::Undetermined`], never as "not hazardous". Physical hazards need
//! tests and are only listed.
//!
//! Rule sets: [`RuleBook::Clp`] (Regulation (EC) No 1272/2008, Annex I,
//! consolidated text of 2025-09-01) and [`RuleBook::Jis`] (JIS Z 7252:2019, the
//! numbers cross-checked against the NITE-Gmiccs classification logic Ver.3.1).
//! They share the calculation engine; the JIS book adds acute-toxicity
//! category 5 conversion values and aquatic Acute 2 and 3 summation.
#![forbid(unsafe_code)]

mod engine;
mod model;
mod resolve;
mod tables;

pub use chemilva_core::{Error, Percent};
pub use engine::{classify, classify_explained, classify_explained_json, classify_json};
pub use model::*;
