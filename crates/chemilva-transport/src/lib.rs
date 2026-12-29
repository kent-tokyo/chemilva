//! Offline checks for carrying dangerous goods.
//!
//! [`jp_road`] covers road carriage in Japan under the Fire Service Act (消防法):
//! the multiple of the designated quantity (指定数量), hazard grade (危険等級),
//! container markings, coverings and which goods may not share a vehicle. It
//! does not decide whether a shipment is lawful, and data that are missing are
//! reported as undetermined, never as "not regulated".
//!
//! [`us49`] looks up UN numbers in the US Hazardous Materials Table and applies
//! its packing group, precedence and highway segregation provisions. Sea and air
//! rules are not covered.
#![forbid(unsafe_code)]

pub mod jp_road;
pub mod us49;

pub use chemilva_core::Error;
