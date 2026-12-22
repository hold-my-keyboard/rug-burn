//! The recordings that exist, by name, and everything else an instrument needs to be built.

use super::Levels;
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
pub struct Records(HashMap<String, Vec<Record>>);

impl Records {
    pub fn add(&mut self, name: &str, record: Record) {
        self.0.entry(name.to_owned()).or_default().push(record);
    }

    /// One take of a recording; which one depends on the seed, so two cars do not sound the same.
    pub fn pick(&self, name: &str, seed: u32) -> Option<&Record> {
        let takes = self.0.get(name)?;
        takes.get(seed as usize % takes.len().max(1))
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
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
