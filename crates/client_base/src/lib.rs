//! What every part of the client shares: the command line, the screens, the player's settings, the keys, and the few
//! types by which the parts talk to each other. It draws nothing and plays nothing.

pub mod bench;
pub mod cli;
pub mod flow;
pub mod input;
pub mod math;
pub mod music;
pub mod parts;
pub mod prefs;
pub mod state;
