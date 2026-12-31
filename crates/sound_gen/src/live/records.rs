//! The endless recordings that exist, by name: what instruments are built from.

use super::climb::Climb;
use crate::mix::Sample;
use std::collections::HashMap;
use std::sync::Arc;

/// Endless recordings by name, like `roll/carpet`. A name that is not there stays silent.
#[derive(Clone, Debug, Default)]
pub struct Records {
    /// Brought to 0 dB, so that tables say how loud things are.
    records: HashMap<String, Vec<Arc<Sample>>>,
    climbs: HashMap<String, Vec<Arc<Climb>>>,
}

impl Records {
    pub fn add(&mut self, name: &str, sample: Arc<Sample>) {
        let takes = self.records.entry(name.to_owned()).or_default();
        takes.push(sample);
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
    pub fn takes(&self, name: &str) -> impl Iterator<Item = &Arc<Sample>> {
        self.records.get(name).into_iter().flatten()
    }

    /// One take of a recording; which one depends on the seed, so two cars do not sound the same.
    pub fn pick(&self, name: &str, seed: u32) -> Option<&Arc<Sample>> {
        let takes = self.records.get(name)?;
        takes.get(seed as usize % takes.len().max(1))
    }

    pub fn has(&self, name: &str) -> bool {
        self.records.contains_key(name) || self.climbs.contains_key(name)
    }

    pub fn len(&self) -> usize {
        self.records.len() + self.climbs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// A tone in place of every recording, for tests: they have no files.
#[cfg(test)]
impl Records {
    pub fn of_tones() -> Self {
        let mut all = Self::default();
        for name in super::recordings() {
            if name.ends_with("/tape") {
                let notes = [(0.0, 40.0), (2.0, 320.0), (4.0, 40.0)];
                assert!(all.add_climb(&name, tone(110.0, 4.0), &notes));
            } else {
                // Rubber that slides rushes and sings far above everything that hums.
                let hz = if name.starts_with("skid/") {
                    900.0
                } else {
                    185.0
                };
                all.add(&name, tone(hz, 1.0));
            }
        }
        all
    }
}

/// A tone at 0 dB that ends where it starts.
#[cfg(test)]
fn tone(hz: f32, seconds: f32) -> Arc<Sample> {
    use crate::dsp::{SR, live::sine, loudness, secs};
    let turns = (hz * seconds).round() / seconds;
    let buf: Vec<f32> = (0..secs(seconds))
        .map(|i| 0.3 * sine((turns * i as f32 / SR).fract()))
        .collect();
    Arc::new(Sample::pack(&buf, false, SR).at_loudness(loudness::steady(&buf)))
}
