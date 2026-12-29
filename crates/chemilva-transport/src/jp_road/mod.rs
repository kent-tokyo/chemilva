//! Road carriage of 消防法 dangerous goods (運搬) in Japan.
//!
//! Sea, air, tank trucks (移送) and storage are not covered.
mod class4;
mod engine;
mod model;
mod quantity;
mod tables;

pub use class4::*;
pub use engine::{SOURCES, check, check_json};
pub use model::*;
pub use quantity::Amount;
