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
//! The only rule set is [`RuleBook::Clp`]: Regulation (EC) No 1272/2008,
//! Annex I, consolidated text of 2025-09-01. The Japanese JIS Z 7252 limits
//! differ in places (e.g. category 2 carcinogens, reproductive toxicity and
//! skin sensitisation) and are not implemented yet.
#![forbid(unsafe_code)]

mod engine;
mod model;
mod tables;

pub use chemilva_core::{Error, Percent};
pub use engine::{classify, classify_json};
pub use model::*;
