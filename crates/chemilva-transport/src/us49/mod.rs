//! United States hazardous materials rules for highway carriage, from 49 CFR:
//! the Hazardous Materials Table (172.101), packing groups (173.121, .133,
//! .137), precedence of hazards (173.2a) and segregation for highway (177.848),
//! vessel (176.83) and aircraft (175.78) carriage.
//!
//! These are US rules. They do not decide what the IMDG Code, the IATA
//! regulations, ADR or Japanese law require, although UN numbers and classes
//! often agree.
mod aircraft;
mod packing;
mod precedence;
mod request;
mod segregation;
mod table;
mod vessel;

pub use aircraft::*;
pub use packing::*;
pub use precedence::*;
pub use request::*;
pub use segregation::*;
pub use table::*;
pub use vessel::*;

/// What no result of this module covers.
pub const LIMITATION: &str = "US rules only (49 CFR, not the official legal edition); \
    IMDG, IATA, ADR and Japanese rules are not checked; special provisions, approvals and \
    exceptions are not applied";
