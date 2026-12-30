//! The recorded sounds of `assets/audio`, in the form the rest of the game plays them.
//!
//! Every file is brought to 0 dB with the same meter as the synthesised sounds, so the loudness of a
//! sound is what its table says, no matter where it comes from.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use rayon::prelude::*;
use sound_files::{Group, Library, Sound, Timeline, Wave};
use sound_gen::bank::{Sfx, Tune};
use sound_gen::dsp::{filter, loudness};
use sound_gen::live::{EngineId, Record, Records};
use sound_gen::mix::Sample;
use std::sync::Arc;

/// Deep bass in Hz, and the largest share of a sound's energy that may lie below it: the garden is half
/// wind, and every floor rumbles.
const DEEP: (f32, f32) = (75.0, 0.18);
/// The same for blows and bangs. Their punch is made on purpose, only what no loudspeaker plays goes.
const DEEPEST: (f32, f32) = (45.0, 0.25);
/// Meant to be nothing but bass. The same goes for the group of the engines.
const ALL_BASS: [&str; 3] = ["explosion/sub", "explosion/large", "weapon/cannon_tail"];

/// Bangs that the engines play themselves, while they are pushed by the car.
const POPS: &str = "engine/pops";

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
    /// The songs that come with the game. A recording of the same name in `files` wins.
    songs: Library,
}

/// How a file is measured: a hit by its loudest moment, everything that goes on by its average.
#[derive(Clone, Copy, PartialEq)]
enum Measure {
    Hit,
    Steady,
}

impl Recordings {
    /// Reads and decodes everything on all cores, except the music.
    pub fn read(files: Library, songs: Library) -> Self {
        let decoded: Vec<(&Sound, Vec<Option<Arc<Sample>>>)> = files
            .iter()
            .par_bridge()
            .filter(|sound| sound.group != Group::Music || !sound.looped)
            .map(|sound| (sound, takes(&files, sound)))
            .collect();
        let mut all = Self::default();
        for (sound, samples) in decoded {
            let named = |sfx: &&Sfx| sfx.card().name == sound.name;
            if sound.group == Group::Voice {
                let lines = samples.into_iter().flatten().collect();
                all.lines.insert(sound.name.clone(), lines);
            } else if let Some(sfx) = Sfx::ALL.iter().find(named) {
                let shots = samples.into_iter().flatten().collect();
                all.shots.insert(*sfx, shots);
            } else if sound.looped || sound.name == POPS || is_tape(sound) {
                for (sample, take) in samples.into_iter().zip(&sound.takes) {
                    let Some(sample) = sample else { continue };
                    if !is_tape(sound) {
                        let hz = take.hz;
                        all.loops.add(&sound.name, Record { sample, hz });
                    } else if !all.loops.add_climb(&sound.name, sample, &take.notes) {
                        warn!("{} is no motor", take.file);
                    }
                }
            } else {
                debug!("nobody plays {}", sound.name);
            }
        }
        for (sfx, moment) in [(Sfx::EngineStart, "start"), (Sfx::EngineStop, "stop")] {
            all.shots.insert(sfx, one_per_engine(&files, moment));
        }
        all.files = files;
        all.songs = songs;
        all
    }

    pub fn has_second(&self, tune: Tune) -> bool {
        self.files.get(&second(tune)).is_some()
    }

    /// Decodes a piece of music, if there is one, and says how many bars it has.
    pub fn tune(&self, tune: Tune, side: usize) -> Option<(Sample, u32)> {
        let (files, sound) = self.song(tune, side)?;
        let bars = sound.takes.first()?.bars;
        Some((read(files, sound, 0, Measure::Steady)?, bars))
    }

    /// Reads the `.timeline.json` sidecar next to a piece of music, if one exists and is valid.
    pub fn timeline(&self, tune: Tune, side: usize) -> Option<Arc<Timeline>> {
        let (files, sound) = self.song(tune, side)?;
        let take = sound.takes.first()?;
        match files.timeline(take)? {
            Ok(timeline) => Some(Arc::new(timeline)),
            Err(problem) => {
                warn!("{problem}");
                None
            }
        }
    }

    /// The recording of a piece of music and the library it is in.
    fn song(&self, tune: Tune, side: usize) -> Option<(&Library, &Sound)> {
        let find = |files, name: &str| Library::get(files, name).map(|sound| (files, sound));
        (side > 0)
            .then(|| find(&self.files, &second(tune)))
            .flatten()
            .or_else(|| find(&self.files, tune.name()))
            .or_else(|| find(&self.songs, tune.name()))
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }
}

/// Name of the other song for the same purpose.
fn second(tune: Tune) -> String {
    format!("{}_b", tune.name())
}

/// A motor that climbs, with the notes it has on the way.
fn is_tape(sound: &Sound) -> bool {
    sound.takes.iter().any(|take| !take.notes.is_empty())
}

/// All takes of a sound; `None` for one that cannot be read.
fn takes(files: &Library, sound: &Sound) -> Vec<Option<Arc<Sample>>> {
    let measure = if sound.looped || sound.group == Group::Voice || is_tape(sound) {
        Measure::Steady
    } else {
        Measure::Hit
    };
    (0..sound.takes.len())
        .map(|take| read(files, sound, take, measure).map(Arc::new))
        .collect()
}

fn read(files: &Library, sound: &Sound, take: usize, measure: Measure) -> Option<Sample> {
    match files.decode(sound.takes.get(take)?) {
        Ok(mut wave) => {
            let low = matches!(sound.group, Group::Engine | Group::Music);
            if wave.channels == 1 && !low && !ALL_BASS.contains(&sound.name.as_str()) {
                let blow = matches!(sound.group, Group::Impact | Group::Weapon | Group::Game);
                let (hz, share) = if blow { DEEPEST } else { DEEP };
                filter::tame_bass(&mut wave.samples, hz, share, sound.looped);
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
    fn the_title_song_comes_with_the_game_and_gives_way_to_a_recording() {
        let songs = || Library::songs(asset_gen::assets_dir()).unwrap();
        let bare = Recordings::read(Library::default(), songs());
        let (sample, bars) = bare.tune(Tune::Menu, 0).expect("a title song");
        assert_eq!(bars, 96);
        assert!((sample.seconds() - 240.0).abs() < 0.001);
        assert!(bare.tune(Tune::Garage, 0).is_none());
        // Whoever has recordings of their own hears those.
        let own = Recordings::read(songs(), songs());
        let (files, _) = own.song(Tune::Menu, 0).unwrap();
        assert!(std::ptr::eq(files, &own.files));
    }

    #[test]
    fn missing_garage_songs_fall_back_cleanly() {
        let bare = Recordings::read(Library::default(), Library::default());
        for tune in [
            Tune::GarageBuggy,
            Tune::GarageMuscle,
            Tune::GarageCrawler,
            Tune::GarageBigRig,
            Tune::GarageTank,
            Tune::GarageLoader,
        ] {
            assert!(
                bare.tune(tune, 0).is_none(),
                "{tune:?} should not have a recording"
            );
            assert!(
                bare.timeline(tune, 0).is_none(),
                "{tune:?} should not have a timeline"
            );
        }
    }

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
