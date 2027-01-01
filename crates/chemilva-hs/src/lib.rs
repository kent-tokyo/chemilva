//! Offline HS code tables for chemicals, with their sources.
//!
//! It looks up and searches published descriptions. It does not classify goods.
#![forbid(unsafe_code)]

mod agreement;
mod code;
mod estimate;
#[cfg(feature = "structure")]
mod inorganic;
mod input;
mod model;
#[cfg(feature = "structure")]
mod named;
mod precedent;
mod preparation;
#[cfg(feature = "sds")]
mod sds;
#[cfg(feature = "structure")]
mod structure;
mod substances;
mod suggestion;
mod table;
mod text;

pub use agreement::{LevelAgreement, Question, Source as EvidenceSource, Verdict};
pub use chemilva_core::{Date, Error, Source};
pub use code::{Code, Level};
pub use estimate::Estimator;
pub use input::{Composition, IntendedUse, Product};
pub use model::*;
pub use precedent::Precedent;
pub use preparation::PreparationFunction;
pub use substances::{Substance, Substances};
pub use suggestion::{Candidate, Evidence, EvidenceKind, National, Status, Subheading, Suggestion};
pub use table::Table;

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;
