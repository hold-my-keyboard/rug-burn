//! Every number that decides how fighting feels, in one place.
//!
//! The balance harness (`examples/balance`) measures what these numbers do. Change them here, not in
//! the systems. Distances are units (1 = 1 cm of the bedroom), times seconds, `heat` is a share of
//! the overheat limit.

mod items;
mod rules;
mod weapons;

pub use items::*;
pub use rules::*;
pub use weapons::*;
