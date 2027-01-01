//! Offline checks for carrying dangerous goods.
//!
//! [`jp_road`] covers road carriage in Japan under the Fire Service Act (消防法):
//! the multiple of the designated quantity (指定数量), hazard grade (危険等級),
//! container markings, coverings and which goods may not share a vehicle. It
//! does not decide whether a shipment is lawful, and data that are missing are
//! reported as undetermined, never as "not regulated".
//!
//! [`us49`] looks up UN numbers in the US Hazardous Materials Table and applies
//! its packing group, precedence and segregation provisions for highway, vessel
//! and aircraft carriage.
//!
//! [`jp_ship`] looks up the list of dangerous goods for carriage by sea in
//! Japan, and [`jp_air`] the list for carriage by air. The IMDG Code and the
//! IATA regulations are not covered. Each list is one edition of its notice:
//! give the date of carriage as `as_of`, and a date the bundled edition does not
//! cover is an error.
#![forbid(unsafe_code)]

mod edition;
pub mod jp_air;
pub mod jp_road;
pub mod jp_ship;
mod rows;
pub mod us49;

pub use chemilva_core::{Date, Error};
pub use edition::Edition;
