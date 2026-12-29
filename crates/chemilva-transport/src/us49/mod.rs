//! United States hazardous materials rules for highway carriage, from 49 CFR:
//! the Hazardous Materials Table (172.101), packing groups (173.121, .133,
//! .137), precedence of hazards (173.2a) and highway segregation (177.848).
//!
//! These are US rules. They do not decide what the IMDG Code, the IATA
//! regulations, ADR or Japanese law require, although UN numbers and classes
//! often agree.
mod packing;
mod precedence;
mod request;
mod segregation;
mod table;

pub use packing::*;
pub use precedence::*;
pub use request::*;
pub use segregation::*;
pub use table::*;

/// What no result of this module covers.
pub const LIMITATION: &str = "US highway rules only (49 CFR, not the official legal edition); \
    IMDG, IATA, ADR and Japanese rules are not checked; special provisions, approvals and \
    exceptions are not applied";
