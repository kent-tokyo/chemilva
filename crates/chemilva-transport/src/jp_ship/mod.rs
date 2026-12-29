//! Japan, carriage by sea: the list of dangerous goods (別表第一) of the notice
//! 船舶による危険物の運送基準等を定める告示, under the Ship Safety Act rules.
//!
//! It returns what the list says for a UN number or a name. It does not decide
//! whether a shipment is lawful, and segregation codes and special provisions
//! are returned as codes, not applied.
mod request;
mod table;

pub use request::*;
pub use table::*;

/// What no result of this module covers.
pub const LIMITATION: &str = "Japanese sea list only (別表第一 as amended on 2025-01-01, \
    machine-extracted, not the official text); the amendment in force from 2027-01-01 is not \
    reflected; segregation, stowage and special provisions are not applied";
