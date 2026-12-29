//! Japan, carriage by air: the list of goods permitted for carriage (別表第一)
//! of the notice 航空機による爆発物等の輸送基準等を定める告示, under the Civil
//! Aeronautics Act rules.
//!
//! It returns what the list says for a UN number or a name, including the
//! packing instruction and quantity limit for passenger and cargo aircraft. It
//! does not decide whether a shipment is lawful.
mod request;
mod table;

pub use request::*;
pub use table::*;

/// What no result of this module covers.
pub const LIMITATION: &str = "Japanese air list only (別表第一 of the version applying from \
    2027-01-01, machine-extracted, not the official text); special provisions, the other \
    tables and the remarks of the notice are not applied; IATA regulations are not checked";
