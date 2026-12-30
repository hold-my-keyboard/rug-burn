//! All sounds, ready to play: recorded where there is a recording, made in code where there is none.
//! Everything is read or made on a background thread at the start.

use super::library::Recordings;
use asset_gen::cache;
use bevy::prelude::*;
use rayon::prelude::*;
use sound_files::{Library, Timeline};
use sound_gen::RECIPES;
use sound_gen::bank::{Sfx, Tune};
use sound_gen::live::{Controls, EngineId, Instrument, Kit, LevelGrid, Levels, Patch};
use sound_gen::mix::Sample;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

struct Content {
    kit: Kit,
    /// By the number of the sound.
    takes: Vec<Vec<Arc<Sample>>>,
    recordings: Recordings,
}

/// A piece of music, ready to play.
#[derive(Clone)]
pub struct Track {
    pub sample: Arc<Sample>,
    /// Seconds of one bar.
    pub bar: f32,
    /// Optional Faber `.timeline.json` sidecar for timeline-synced choreography.
    pub timeline: Option<Arc<Timeline>>,
}

/// Every tune can have a second one for the same purpose.
const SONGS: usize = 2 * Tune::ALL.len();

struct Shelf {
    content: OnceLock<Content>,
    done: AtomicUsize,
    /// Music by the number of the tune, the second ones after all first ones. Asked for once, made on
    /// a thread of its own.
    tunes: [OnceLock<Track>; SONGS],
    ordered: [std::sync::atomic::AtomicBool; SONGS],
}

/// Every sound of the game. Until it is ready, asking for one gives nothing.
#[derive(Resource, Clone)]
pub struct Bank(Arc<Shelf>);

impl Bank {
    /// Nothing in it yet.
    pub fn empty() -> Self {
        Self(Arc::new(Shelf {
            content: OnceLock::new(),
            done: AtomicUsize::new(0),
            tunes: [const { OnceLock::new() }; SONGS],
            ordered: [const { std::sync::atomic::AtomicBool::new(false) }; SONGS],
        }))
    }

    /// Starts reading and making the sounds on the other cores.
    pub fn open() -> Self {
        let bank = Self::empty();
        let worker = bank.clone();
        if !in_background("sound bank", move || worker.fill()) {
            bank.fill();
        }
        bank
    }

    /// Parts ready and parts in all, for the loading screen.
    pub fn progress(&self) -> (usize, usize) {
        let total = Sfx::ALL.len() + 1;
        if self.0.content.get().is_some() {
            return (total, total);
        }
        (self.0.done.load(Ordering::Relaxed).min(total - 1), total)
    }

    /// Waits until every sound is there.
    pub fn wait(&self) {
        while self.0.content.get().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    pub fn takes(&self, sfx: Sfx) -> &[Arc<Sample>] {
        self.0
            .content
            .get()
            .and_then(|c| c.takes.get(sfx as usize))
            .map_or(&[], Vec::as_slice)
    }

    /// Everything the commentator can say on an occasion.
    pub fn lines(&self, occasion: &str) -> &[Arc<Sample>] {
        self.0
            .content
            .get()
            .and_then(|c| c.recordings.lines.get(occasion))
            .map_or(&[], Vec::as_slice)
    }

    /// Whether an endless sound was recorded.
    pub fn has_loop(&self, name: &str) -> bool {
        let content = self.0.content.get();
        content.is_some_and(|c| c.kit.records.has(name))
    }

    /// Builds the instrument for a continuous sound.
    pub fn build(&self, patch: Patch, controls: &Controls, seed: u32) -> Box<dyn Instrument> {
        match self.0.content.get() {
            Some(content) => patch.build(controls, &content.kit, seed),
            None => patch.build(controls, &Kit::bare(), seed),
        }
    }

    /// Whether there is a second song for this purpose.
    pub fn has_second(&self, tune: Tune) -> bool {
        let content = self.0.content.get();
        content.is_some_and(|c| c.recordings.has_second(tune))
    }

    /// A piece of music, the first or the second one of its kind. The first question for it starts the
    /// work; ask again until it is there.
    pub fn tune(&self, tune: Tune, side: usize) -> Option<Track> {
        let shelf = &self.0;
        let place = tune as usize + side * Tune::ALL.len();
        let ready = shelf.tunes.get(place)?.get().cloned();
        if ready.is_none()
            && shelf.content.get().is_some()
            && !shelf.ordered[place].swap(true, Ordering::Relaxed)
        {
            let bank = self.clone();
            in_background("music", move || bank.make_tune(tune, side));
        }
        ready
    }

    #[cfg(test)]
    pub(super) fn seed_tune(&self, tune: Tune, side: usize, track: Track) {
        let _ = self.0.tunes[tune as usize + side * Tune::ALL.len()].set(track);
    }

    fn make_tune(&self, tune: Tune, side: usize) {
        let Some(content) = self.0.content.get() else {
            return;
        };
        let (sample, bars, timeline) = match content.recordings.tune(tune, side) {
            Some((sample, bars)) => (sample, bars, content.recordings.timeline(tune, side)),
            None => {
                let key = format!("tune {RECIPES:x} {tune:?}");
                (cached(&key, || tune.sample()), tune.bars(), None)
            }
        };
        let track = Track {
            bar: sample.seconds() / bars.max(1) as f32,
            sample: Arc::new(sample),
            timeline,
        };
        let _ = self.0.tunes[tune as usize + side * Tune::ALL.len()].set(track);
    }

    fn fill(&self) {
        let started = std::time::Instant::now();
        let files = Library::open(asset_gen::assets_dir()).unwrap_or_else(|why| {
            info!("no recorded sounds, all of them are made in code: {why}");
            Library::default()
        });
        let songs = Library::songs(asset_gen::assets_dir()).unwrap_or_else(|why| {
            warn!("the songs of the game are missing, their tunes are made in code: {why}");
            Library::default()
        });
        let mut recordings = Recordings::read(files, songs);
        let takes: Vec<Vec<Arc<Sample>>> = Sfx::ALL
            .par_iter()
            .map(|sfx| match recordings.shots.get(sfx) {
                Some(recorded) if !recorded.is_empty() => recorded.clone(),
                _ => (0..sfx.card().takes)
                    .into_par_iter()
                    .map(|take| Arc::new(cached_take(*sfx, take)))
                    .collect(),
            })
            .inspect(|_| {
                self.0.done.fetch_add(1, Ordering::Relaxed);
            })
            .collect();
        let grids: Vec<LevelGrid> = EngineId::ALL
            .par_iter()
            .map(|id| {
                let key = format!("sound level {RECIPES:x} {id:?}");
                cache::load(&key)
                    .and_then(|bytes| LevelGrid::from_bytes(&bytes))
                    .unwrap_or_else(|| {
                        let grid = Levels::tune(*id);
                        cache::store(&key, &grid.to_bytes());
                        grid
                    })
            })
            .collect();
        let kit = Kit {
            levels: Levels::from_grids(grids),
            records: std::mem::take(&mut recordings.loops),
        };
        recordings.shots.clear();
        info!(
            "sounds ready after {:.1} s: {} recordings, {} of them endless",
            started.elapsed().as_secs_f32(),
            recordings.len(),
            kit.records.len(),
        );
        let _ = self.0.content.set(Content {
            kit,
            takes,
            recordings,
        });
    }
}

/// Runs work on a thread of its own. Gives `false` if there is none to be had.
fn in_background(name: &str, work: impl FnOnce() + Send + 'static) -> bool {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(work)
        .inspect_err(|error| error!("no thread for the {name}: {error}"))
        .is_ok()
}

fn cached_take(sfx: Sfx, take: u32) -> Sample {
    let key = format!("sound {RECIPES:x} {} {take}", sfx.card().name);
    cached(&key, || sfx.sample(take))
}

/// From the disk, or made now and kept.
fn cached(key: &str, make: impl FnOnce() -> Sample) -> Sample {
    if let Some(sample) = cache::load(key).and_then(|bytes| from_bytes(&bytes)) {
        return sample;
    }
    let sample = make();
    cache::store(key, &to_bytes(&sample));
    sample
}

fn to_bytes(sample: &Sample) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(9 + sample.data.len() * 2);
    bytes.push(u8::from(sample.stereo));
    bytes.extend_from_slice(&sample.rate.to_le_bytes());
    bytes.extend_from_slice(&sample.gain.to_le_bytes());
    bytes.extend(sample.data.iter().flat_map(|x| x.to_le_bytes()));
    bytes
}

fn from_bytes(bytes: &[u8]) -> Option<Sample> {
    let (stereo, rest) = bytes.split_first()?;
    let (rate, rest) = rest.split_first_chunk::<4>()?;
    let (gain, rest) = rest.split_first_chunk::<4>()?;
    let (pairs, _) = rest.as_chunks::<2>();
    Some(Sample {
        data: pairs.iter().map(|b| i16::from_le_bytes(*b)).collect(),
        stereo: *stereo == 1,
        rate: f32::from_le_bytes(*rate),
        gain: f32::from_le_bytes(*gain),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_survives_the_cache() {
        let sample = Sfx::UiClick.sample(0);
        assert_eq!(from_bytes(&to_bytes(&sample)), Some(sample));
    }

    #[test]
    fn bank_falls_back_to_synthetic_garage_tunes_without_recordings() {
        let bank = Bank::empty();
        let _ = bank.0.content.set(Content {
            kit: Kit::bare(),
            takes: Vec::new(),
            recordings: Recordings::default(),
        });
        for tune in [
            Tune::GarageBuggy,
            Tune::GarageMuscle,
            Tune::GarageCrawler,
            Tune::GarageBigRig,
            Tune::GarageTank,
            Tune::GarageLoader,
        ] {
            bank.make_tune(tune, 0);
            let track = bank.tune(tune, 0).expect("fallback track");
            assert!(track.timeline.is_none());
            assert!(track.sample.seconds() > 1.0);
            assert!(track.bar > 0.1);
        }
    }
}
