//! All sounds, ready to play. Every one of them is a recording; they are read on a background thread at the start.

use super::library::Recordings;
use bevy::prelude::*;
use sound_files::{Library, Timeline};
use sound_gen::bank::{Sfx, Tune};
use sound_gen::live::{Controls, Instrument, Patch, Records};
use sound_gen::mix::Sample;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};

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
    recordings: OnceLock<Recordings>,
    /// Files read, and how many there are once the lists are open.
    done: AtomicUsize,
    total: AtomicUsize,
    /// Music by the number of the tune, the second ones after all first ones. Asked for once, read on
    /// a thread of its own.
    tunes: [OnceLock<Track>; SONGS],
    ordered: [AtomicBool; SONGS],
}

/// Every sound of the game. Until it is ready, asking for one gives nothing.
#[derive(Resource, Clone)]
pub struct Bank(Arc<Shelf>);

impl Bank {
    /// Nothing in it yet.
    pub fn empty() -> Self {
        Self(Arc::new(Shelf {
            recordings: OnceLock::new(),
            done: AtomicUsize::new(0),
            total: AtomicUsize::new(0),
            tunes: [const { OnceLock::new() }; SONGS],
            ordered: [const { AtomicBool::new(false) }; SONGS],
        }))
    }

    /// Starts reading the sounds on the other cores.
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
        let total = self.0.total.load(Ordering::Relaxed) + 1;
        if self.0.recordings.get().is_some() {
            return (total, total);
        }
        (self.0.done.load(Ordering::Relaxed).min(total - 1), total)
    }

    /// Waits until every sound is there.
    pub fn wait(&self) {
        while self.0.recordings.get().is_none() {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    pub fn takes(&self, sfx: Sfx) -> &[Arc<Sample>] {
        let recordings = self.0.recordings.get();
        recordings.map_or(&[], |r| r.takes(sfx))
    }

    /// Everything the commentator can say on an occasion.
    pub fn lines(&self, occasion: &str) -> &[Arc<Sample>] {
        let recordings = self.0.recordings.get();
        recordings
            .and_then(|r| r.lines.get(occasion))
            .map_or(&[], Vec::as_slice)
    }

    /// Builds the instrument for a continuous sound.
    pub fn build(&self, patch: Patch, controls: &Controls, seed: u32) -> Box<dyn Instrument> {
        match self.0.recordings.get() {
            Some(recordings) => patch.build(controls, &recordings.loops, seed),
            None => patch.build(controls, &Records::default(), seed),
        }
    }

    /// Whether there is a second song for this purpose.
    pub fn has_second(&self, tune: Tune) -> bool {
        let recordings = self.0.recordings.get();
        recordings.is_some_and(|r| r.has_second(tune))
    }

    /// Whether there will never be a song for this purpose, however long one waits.
    pub fn lacks(&self, tune: Tune) -> bool {
        let recordings = self.0.recordings.get();
        recordings.is_some_and(|r| !r.has_song(tune))
    }

    /// A piece of music, the first or the second one of its kind. The first question for it starts the
    /// work; ask again until it is there.
    pub fn tune(&self, tune: Tune, side: usize) -> Option<Track> {
        let shelf = &self.0;
        let place = tune as usize + side * Tune::ALL.len();
        let ready = shelf.tunes.get(place)?.get().cloned();
        if ready.is_none()
            && shelf.recordings.get().is_some()
            && !shelf.ordered[place].swap(true, Ordering::Relaxed)
        {
            let bank = self.clone();
            in_background("music", move || bank.read_tune(tune, side));
        }
        ready
    }

    #[cfg(test)]
    pub(super) fn seed_tune(&self, tune: Tune, side: usize, track: Track) {
        let _ = self.0.tunes[tune as usize + side * Tune::ALL.len()].set(track);
    }

    #[cfg(test)]
    pub(super) fn of(recordings: Recordings) -> Self {
        let bank = Self::empty();
        let _ = bank.0.recordings.set(recordings);
        bank
    }

    fn read_tune(&self, tune: Tune, side: usize) {
        let Some(recordings) = self.0.recordings.get() else {
            return;
        };
        let Some((sample, bars)) = recordings.tune(tune, side) else {
            return;
        };
        let track = Track {
            bar: sample.seconds() / bars.max(1) as f32,
            sample: Arc::new(sample),
            timeline: recordings.timeline(tune, side),
        };
        let _ = self.0.tunes[tune as usize + side * Tune::ALL.len()].set(track);
    }

    fn fill(&self) {
        let started = std::time::Instant::now();
        let open = |what: &str, list: Result<Library, _>| {
            list.unwrap_or_else(|why| {
                error!("no {what} in this game: {why}");
                Library::default()
            })
        };
        let files = open("sounds", Library::open(asset_gen::assets_dir()));
        let songs = open("songs", Library::songs(asset_gen::assets_dir()));
        let total = files.len() + songs.len();
        self.0.total.store(total, Ordering::Relaxed);
        let recordings = Recordings::read(files, songs, || {
            self.0.done.fetch_add(1, Ordering::Relaxed);
        });
        let missing = recordings.missing();
        if !missing.is_empty() {
            warn!(
                "nobody recorded these, they are silent: {}",
                missing.join(", ")
            );
        }
        info!(
            "sounds ready after {:.1} s: {} recordings, {} of them endless",
            started.elapsed().as_secs_f32(),
            recordings.len(),
            recordings.loops.len(),
        );
        let _ = self.0.recordings.set(recordings);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_that_nobody_recorded_is_missed_and_not_waited_for() {
        let bank = Bank::of(Recordings::default());
        for tune in Tune::ALL {
            assert!(bank.lacks(tune));
            bank.read_tune(tune, 0);
            assert!(bank.tune(tune, 0).is_none());
        }
        assert!(!Bank::empty().lacks(Tune::Menu), "still being read");
    }
}
