//! Keeps all engines in balance.
//!
//! The models come out at very different loudness, and differently again at every speed. So each engine
//! is run once at a grid of speeds and loads, measured, and given the gain that brings it to the same
//! curve as all the others. The grid is small and goes into the disk cache with the sounds.

use super::engines::{self, EngineId};
use super::{Controls, EngineControls};
use crate::dsp::{db, lerp, loudness, secs};

const SPEEDS: usize = 7;
const LOADS: usize = 3;

/// Loudness (dB) every engine is brought to: standing still without load, what full speed adds and
/// what full load adds. A real engine spans far more; in a game the player must hear it at idle and
/// still hear everything else at full throttle.
const AT_REST: f32 = -31.0;
const SPEED_ADDS: f32 = 7.0;
const LOAD_ADDS: f32 = 5.5;
/// The gain stays within this many dB of 0, so a silent spot in a model is not blown up into noise.
const MOST: f32 = 34.0;
/// Quieter than this an engine stands still. It keeps the gain of the next higher speed there: an
/// electric motor that rolls to a stop must fade out, not be turned up on its last few turns.
const STANDSTILL: f32 = -70.0;

/// Gains over speed and load, in linear units.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LevelGrid([[f32; LOADS]; SPEEDS]);

impl LevelGrid {
    pub const FLAT: Self = Self([[1.0; LOADS]; SPEEDS]);

    /// Gain at a speed and load, both 0..1.
    pub fn gain(&self, rev: f32, load: f32) -> f32 {
        let (i, a) = split(rev, SPEEDS);
        let (j, b) = split(load, LOADS);
        let row = |i: usize| lerp(self.0[i][j], self.0[i][j + 1], b);
        lerp(row(i), row(i + 1), a)
    }
}

fn split(x: f32, steps: usize) -> (usize, f32) {
    let at = x.clamp(0.0, 1.0) * (steps - 1) as f32;
    let i = (at as usize).min(steps - 2);
    (i, at - i as f32)
}

/// What the engine at this speed and load should come out at.
pub fn wanted(id: EngineId, rev: f32, load: f32) -> f32 {
    AT_REST + SPEED_ADDS * rev.powf(0.8) + LOAD_ADDS * load + id.trim()
}

/// Runs one engine at one operating point and returns its loudness.
fn measure(id: EngineId, rev: f32, load: f32) -> f32 {
    let mut engine = engines::build(id, LevelGrid::FLAT, 7);
    engine.control(&Controls::Engine(EngineControls {
        rpm: rev,
        load,
        speed: rev * 60.0,
        ..Default::default()
    }));
    let (warm_up, listen) = (secs(0.35), secs(0.6));
    let mut mid = vec![0.0; warm_up + listen];
    let mut side = [0.0; 64];
    for chunk in mid.chunks_mut(64) {
        let n = chunk.len();
        engine.render(chunk, &mut side[..n]);
    }
    loudness::steady(&mid[warm_up..])
}

/// The grids of all engines.
#[derive(Clone, Debug)]
pub struct Levels(Vec<LevelGrid>);

impl Levels {
    /// No correction, for measuring and for tests that only care that something plays.
    pub fn flat() -> Self {
        Self(vec![LevelGrid::FLAT; EngineId::ALL.len()])
    }

    pub fn of(&self, id: EngineId) -> LevelGrid {
        self.0.get(id as usize).copied().unwrap_or(LevelGrid::FLAT)
    }

    /// Measures one engine. All of them take a few seconds of processor time, so spread them out.
    pub fn tune(id: EngineId) -> LevelGrid {
        let mut grid = LevelGrid::FLAT;
        // From fast to slow: a motor that stands still takes over the correction of the next speed.
        let mut above = [1.0; LOADS];
        for (i, row) in grid.0.iter_mut().enumerate().rev() {
            let rev = i as f32 / (SPEEDS - 1) as f32;
            for (j, (gain, above)) in row.iter_mut().zip(&mut above).enumerate() {
                let load = j as f32 / (LOADS - 1) as f32;
                let heard = measure(id, rev, load);
                if heard > STANDSTILL {
                    *above = db((wanted(id, rev, load) - heard).clamp(-MOST, MOST));
                }
                *gain = *above;
            }
        }
        grid
    }

    pub fn from_grids(grids: Vec<LevelGrid>) -> Self {
        Self(grids)
    }
}

impl LevelGrid {
    /// Bytes for the disk cache.
    pub fn to_bytes(self) -> Vec<u8> {
        self.0
            .iter()
            .flatten()
            .flat_map(|g| g.to_le_bytes())
            .collect()
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (numbers, rest) = bytes.as_chunks::<4>();
        if numbers.len() != SPEEDS * LOADS || !rest.is_empty() {
            return None;
        }
        let mut grid = Self::FLAT;
        for (gain, number) in grid.0.iter_mut().flatten().zip(numbers) {
            *gain = f32::from_le_bytes(*number);
        }
        Some(grid)
    }
}
