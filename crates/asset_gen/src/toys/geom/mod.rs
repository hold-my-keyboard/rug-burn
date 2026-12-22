//! The geometry kit every toy generator builds on: random numbers, flat shapes and their
//! triangulation, cross-sections, sweeps, turned and extruded bodies, and a mesh checker.

pub mod bend;
pub mod blob;
pub mod cage;
pub mod carve;
pub mod check;
pub mod glyph;
pub mod paint;
pub mod poly;
pub mod profile;
pub mod rng;
pub mod shapes;
pub mod sweep;

pub use blob::Blob;
pub use check::{Places, Report, analyze, smooth_normals, volume_and_center};
pub use glyph::{Face, Shape2, text};
pub use profile::{Profile, rounded_corners};
pub use rng::Rng;
pub use sweep::{Frame, cap, revolve, revolve_arc, sweep, sweep_ring, sweep_varying};
