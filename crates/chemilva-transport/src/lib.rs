//! Offline checks for carrying dangerous goods.
//!
//! [`jp_road`] covers road carriage in Japan under the Fire Service Act (消防法):
//! the multiple of the designated quantity (指定数量), hazard grade (危険等級),
//! container markings, coverings and which goods may not share a vehicle. It
//! does not decide whether a shipment is lawful, and data that are missing are
//! reported as undetermined, never as "not regulated".
//!
//! International rules (UN numbers, sea and air) are not covered here.
#![forbid(unsafe_code)]

pub mod jp_road;

pub use chemilva_core::Error;
