//! The recordings that exist, by name, and everything else an instrument needs to be built.

use super::Levels;
use super::climb::Climb;
use crate::mix::Sample;
use std::collections::HashMap;
use std::sync::Arc;

/// One recording, ready to play. Brought to 0 dB, so that tables say how loud things are.
#[derive(Clone, Debug)]
pub struct Record {
    pub sample: Arc<Sample>,
    /// Engine loops: the note that rises with the speed of the motor, in Hz.
    pub hz: Option<f32>,
}

/// Endless recordings by name, like `engine/longhaul/idle`. A name that is not there is played by a
/// synthesiser instead.
#[derive(Clone, Debug, Default)]
pub struct Records {
    records: HashMap<String, Vec<Record>>,
    climbs: HashMap<String, Vec<Arc<Climb>>>,
}

impl Records {
    pub fn add(&mut self, name: &str, record: Record) {
        let takes = self.records.entry(name.to_owned()).or_default();
        takes.push(record);
    }

    /// Adds a motor that changes its note: `notes` are (second, Hz). Returns whether it is any use.
    pub fn add_climb(&mut self, name: &str, sample: Arc<Sample>, notes: &[(f32, f32)]) -> bool {
        let climb = Climb::new(sample, notes).map(Arc::new);
        let usable = climb.is_some();
        self.climbs
            .entry(name.to_owned())
            .or_default()
            .extend(climb);
        usable
    }

    pub fn climbs(&self, name: &str) -> &[Arc<Climb>] {
        self.climbs.get(name).map_or(&[], Vec::as_slice)
    }

    /// All takes of a recording.
    pub fn takes(&self, name: &str) -> impl Iterator<Item = &Record> {
        self.records.get(name).into_iter().flatten()
    }

    /// One take of a recording; which one depends on the seed, so two cars do not sound the same.
    pub fn pick(&self, name: &str, seed: u32) -> Option<&Record> {
        let takes = self.records.get(name)?;
        takes.get(seed as usize % takes.len().max(1))
    }

    pub fn has(&self, name: &str) -> bool {
        self.records.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.records.len() + self.climbs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// What instruments are built from.
#[derive(Clone, Debug)]
pub struct Kit {
    pub levels: Levels,
    pub records: Records,
}

impl Kit {
    /// Synthesisers only, and not even balanced: for tests and until everything is loaded.
    pub fn bare() -> Self {
        Self {
            levels: Levels::flat(),
            records: Records::default(),
        }
    }
}
