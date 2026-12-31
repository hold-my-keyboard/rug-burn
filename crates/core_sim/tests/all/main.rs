//! Drives, fights and whole matches without a window.
//!
//! One program for all of them: linking the engine takes longer than most tests do.

mod balance;
mod combat;
mod combat_rules;
mod contract;
#[path = "support/driver.rs"]
mod driver;
mod driving;
#[path = "support/duel.rs"]
mod duel;
mod flight;
mod hazards;
mod loaders;
mod matches;
mod planted;
mod support;
mod track;
