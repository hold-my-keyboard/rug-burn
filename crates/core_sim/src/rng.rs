//! The one source of randomness in the simulation.
//!
//! Gameplay code never uses a thread-local generator: the same seed must replay the same match.

use bevy::prelude::*;
use rand::{Rng, RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

/// Seeded generator for gameplay rolls (spread, pickup choice, bot personalities).
#[derive(Resource, Clone, Debug)]
pub struct SimRng(pub ChaCha8Rng);

impl SimRng {
    /// The same seed gives the same rolls on every computer.
    pub fn seeded(seed: u64) -> Self {
        Self(ChaCha8Rng::seed_from_u64(seed))
    }

    /// Uniform in `[0, 1)`.
    pub fn unit(&mut self) -> f32 {
        self.0.random::<f32>()
    }

    /// Uniform in `[lo, hi)`.
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform index below `len`. `len` must not be zero.
    pub fn index(&mut self, len: usize) -> usize {
        (self.0.next_u32() as usize) % len
    }

    /// Uniform point in the unit disc.
    pub fn disc(&mut self) -> Vec2 {
        let angle = self.range(0.0, std::f32::consts::TAU);
        Vec2::from_angle(angle) * self.unit().sqrt()
    }
}

impl Default for SimRng {
    fn default() -> Self {
        Self::seeded(64)
    }
}
