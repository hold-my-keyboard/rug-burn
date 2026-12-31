//! The bedroom: its furniture, its roads, its cloth and what falls in it.
//!
//! One program for all of them: linking the engine takes longer than most tests do.

mod cloth;
mod common;
#[path = "common/cloth.rs"]
mod cuts;
mod drops;
mod level;
mod links;
mod pockets;
mod props;
mod scenes;
