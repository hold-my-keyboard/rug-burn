//! The recorded sounds of `assets/audio`, in the form the rest of the game plays them.
//!
//! Every file is brought to 0 dB with the same meter as the synthesised sounds, so the loudness of a
//! sound is what its table says, no matter where it comes from.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use rayon::prelude::*;
use sound_files::{Group, Library, Sound, Wave};
use sound_gen::bank::{Sfx, Tune};
use sound_gen::dsp::{filter, loudness};
use sound_gen::live::{EngineId, Record, Records};
use sound_gen::mix::Sample;
use std::sync::Arc;

/// Deep bass in Hz, and the largest share of a sound's energy that may lie below it. The recorded blasts
/// have far more, and the garden is half wind; the big ones have a sub-bass sound of their own.
const DEEP: (f32, f32) = (75.0, 0.18);
/// Meant to be nothing but bass. The same goes for the group of the engines.
const ALL_BASS: [&str; 3] = ["explosion/sub", "explosion/large", "weapon/cannon_tail"];

/// Everything that was recorded, except the music.
#[derive(Default)]
pub struct Recordings {
    /// Versions of the short sounds.
    pub shots: HashMap<Sfx, Vec<Arc<Sample>>>,
    pub loops: Records,
    /// What the commentator can say, by the name of the occasion.
    pub lines: HashMap<String, Vec<Arc<Sample>>>,
    /// Music is long, so it is read when it is needed.
    files: Library,
}

/// How a file is measured: a hit by its loudest moment, everything that goes on by its average.
#[derive(Clone, Copy, PartialEq)]
enum Measure {
    Hit,
    Steady,
}

impl Recordings {
    /// Reads and decodes everything on all cores.
    pub fn read(files: Library) -> Self {
        let decoded: Vec<(&Sound, Vec<Arc<Sample>>)> = files
            .iter()
            .par_bridge()
            .filter(|sound| sound.group != Group::Music || !sound.looped)
            .map(|sound| (sound, takes(&files, sound)))
            .collect();
        let mut all = Self::default();
        for (sound, samples) in decoded {
            if sound.group == Group::Voice {
                all.lines.insert(sound.name.clone(), samples);
            } else if sound.looped {
                for (sample, take) in samples.into_iter().zip(&sound.takes) {
                    let hz = take.hz;
                    all.loops.add(&sound.name, Record { sample, hz });
                }
            } else if let Some(sfx) = Sfx::ALL.iter().find(|s| s.card().name == sound.name) {
                all.shots.insert(*sfx, samples);
            } else {
                debug!("nobody plays {}", sound.name);
            }
        }
        for (sfx, moment) in [(Sfx::EngineStart, "start"), (Sfx::EngineStop, "stop")] {
            all.shots.insert(sfx, one_per_engine(&files, moment));
        }
        all.files = files;
        all
    }

    /// Decodes a piece of music, if there is one.
    pub fn tune(&self, tune: Tune) -> Option<Sample> {
        let sound = self.files.get(tune.name())?;
        read(&self.files, sound, 0, Measure::Steady)
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }
}

fn takes(files: &Library, sound: &Sound) -> Vec<Arc<Sample>> {
    let measure = if sound.looped || sound.group == Group::Voice {
        Measure::Steady
    } else {
        Measure::Hit
    };
    (0..sound.takes.len())
        .filter_map(|take| read(files, sound, take, measure).map(Arc::new))
        .collect()
}

fn read(files: &Library, sound: &Sound, take: usize, measure: Measure) -> Option<Sample> {
    match files.decode(sound.takes.get(take)?) {
        Ok(mut wave) => {
            let low = matches!(sound.group, Group::Engine | Group::Music);
            if wave.channels == 1 && !low && !ALL_BASS.contains(&sound.name.as_str()) {
                filter::tame_bass(&mut wave.samples, DEEP.0, DEEP.1, sound.looped);
            }
            Some(to_sample(&wave, measure))
        }
        Err(problem) => {
            // The synthesised sound takes its place.
            warn!("{problem}");
            None
        }
    }
}

fn to_sample(wave: &Wave, measure: Measure) -> Sample {
    let mono = wave.mono();
    let loud = match measure {
        Measure::Hit => loudness::loudest(&mono, loudness::FAST),
        Measure::Steady => loudness::steady(&mono),
    };
    Sample::pack(&wave.samples, wave.channels == 2, wave.rate as f32).at_loudness(loud)
}

/// Starting and stopping sound different for every engine: one take each, in the order of
/// [`EngineId::ALL`], silence where there is none.
fn one_per_engine(files: &Library, moment: &str) -> Vec<Arc<Sample>> {
    let take = |id: &EngineId| {
        let sound = files.get(&format!("engine/{}/{moment}", id.recording()?))?;
        read(files, sound, 0, Measure::Hit)
    };
    let takes: Vec<_> = EngineId::ALL.iter().map(take).collect();
    if takes.iter().all(Option::is_none) {
        return Vec::new();
    }
    takes
        .into_iter()
        .map(|t| Arc::new(t.unwrap_or_else(|| Sample::pack(&[], false, 48_000.0))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_and_a_loop_come_out_at_the_loudness_of_the_tables() {
        let tone: Vec<f32> = (0..48_000).map(|i| 0.1 * (i as f32 * 0.13).sin()).collect();
        let wave = Wave {
            rate: 48_000,
            channels: 1,
            samples: tone,
        };
        for measure in [Measure::Hit, Measure::Steady] {
            let sample = to_sample(&wave, measure);
            let played: Vec<f32> = sample
                .data
                .iter()
                .map(|x| f32::from(*x) * sample.gain)
                .collect();
            assert!(loudness::steady(&played).abs() < 0.5);
        }
    }
}
