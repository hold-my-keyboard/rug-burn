//! What the game thread tells the mixer, and what the mixer tells back.

use crate::live::{Controls, Instrument};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};

/// A sound ready to play, stored as 16-bit numbers: half the memory, and still 60 dB better than
/// anybody hears in a bedroom full of engines.
#[derive(Clone, Debug, PartialEq)]
pub struct Sample {
    /// One channel, or left and right in turn.
    pub data: Vec<i16>,
    pub stereo: bool,
    /// Sample rate the data was made at.
    pub rate: f32,
    /// Factor from the stored numbers to what is played.
    pub gain: f32,
}

impl Sample {
    /// Stores a sound so that it plays back as it is.
    pub fn pack(data: &[f32], stereo: bool, rate: f32) -> Self {
        let peak = data.iter().fold(1e-9f32, |m, x| m.max(x.abs()));
        let scale = f32::from(i16::MAX) / peak;
        Self {
            data: data.iter().map(|x| (x * scale).round() as i16).collect(),
            stereo,
            rate,
            gain: 1.0 / scale,
        }
    }

    /// Turns a sound that was measured at `loudness` dB into one at 0 dB, so that tables can say how
    /// loud things are.
    pub fn at_loudness(mut self, loudness: f32) -> Self {
        self.gain *= 10f32.powf(-loudness / 20.0);
        self
    }

    pub fn frames(&self) -> usize {
        self.data.len() / if self.stereo { 2 } else { 1 }
    }

    pub fn seconds(&self) -> f32 {
        self.frames() as f32 / self.rate
    }

    /// Power times seconds, for finding out what fills a mix.
    pub fn energy(&self) -> f32 {
        let sum: f32 = self.data.iter().map(|x| f32::from(*x).powi(2)).sum();
        sum * self.gain * self.gain / self.data.len().max(1) as f32 * self.seconds()
    }
}

/// Where a voice gets its sound from.
pub enum Source {
    Sample(Arc<Sample>),
    /// Played live; sounds until it is stopped.
    Live(Box<dyn Instrument>),
}

/// Mixing groups: each has its own volume, and loud ones push others down (see `duck`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    /// The player's own motor and tyres: never cut to make room.
    Own,
    /// What the player does and what is done to them: weapons, hits, boosts.
    Mine,
    /// Everybody else's engines and tyres.
    Cars,
    /// Everybody else's weapons and hits, explosions, props.
    Sfx,
    /// Room, birds, clock.
    Ambience,
    Music,
    /// Menu and garage sounds.
    Ui,
    /// Match stings.
    Announcer,
}

impl Group {
    pub const COUNT: usize = 8;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Own,
        Self::Mine,
        Self::Cars,
        Self::Sfx,
        Self::Ambience,
        Self::Music,
        Self::Ui,
        Self::Announcer,
    ];

    /// Part of the bedroom, and so muffled while the game is paused.
    pub fn in_the_room(self) -> bool {
        !matches!(self, Self::Music | Self::Ui | Self::Announcer)
    }
}

/// Names a playing voice. Chosen by the game thread, so it can be used before the voice exists.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct VoiceId(pub u32);

/// The knobs of a voice. The mixer glides to new values, so they can be set every frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceParams {
    /// Linear loudness.
    pub gain: f32,
    /// -1 left, 1 right.
    pub pan: f32,
    /// Playback speed ratio, 1 = as made. This is pitch, and with it Doppler.
    pub rate: f32,
    /// Low-pass cutoff in Hz: air, walls and furniture. [`OPEN`] or more switches it off.
    pub cutoff: f32,
    /// Linear amount sent to the room reverb.
    pub send: f32,
    /// How much of the difference between left and right is kept: 0 = a point, 1 = as wide as made.
    pub width: f32,
}

impl Default for VoiceParams {
    fn default() -> Self {
        Self {
            gain: 1.0,
            pan: 0.0,
            rate: 1.0,
            cutoff: OPEN,
            send: 0.0,
            width: 1.0,
        }
    }
}

/// Cutoff value that switches the voice filter off.
pub const OPEN: f32 = 18_000.0;

/// Where in the sample a voice starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Start {
    Beginning,
    /// This many seconds into the sample.
    At(f32),
    /// At the point another voice has reached: layers of the same piece of music.
    With(VoiceId),
}

/// What a voice is when a lot blows up at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Blast {
    /// No explosion: never made softer.
    No,
    /// An explosion or a wreck. Only a few of them are at full loudness at the same time.
    Bang,
    /// The bass under a bang. It is as soft as the bang that was started before it.
    Bass,
}

pub struct PlayCmd {
    pub id: VoiceId,
    pub source: Source,
    pub group: Group,
    pub params: VoiceParams,
    pub looped: bool,
    pub start: Start,
    /// Not in the room: plain left and right, no head in between.
    pub flat: bool,
    /// Seconds to fade in, to hide the start of loops.
    pub fade_in: f32,
    /// Seconds of silence before it starts.
    pub delay: f32,
    /// Higher survives when the mixer runs out of voices.
    pub priority: u8,
    pub blast: Blast,
}

/// Shape of the room reverb. Changes glide.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReverbParams {
    /// Level of the reverb in the mix.
    pub wet: f32,
    /// Seconds for the tail to fall by 60 dB.
    pub decay: f32,
    /// 0 bright, 1 dull: how fast the highs die.
    pub damping: f32,
    /// 0 a small box, 1 the whole bedroom.
    pub size: f32,
    /// Seconds until the first wall answers.
    pub pre_delay: f32,
}

impl ReverbParams {
    pub const DRY: Self = Self {
        wet: 0.0,
        decay: 0.3,
        damping: 0.5,
        size: 0.5,
        pre_delay: 0.0,
    };
}

pub enum Command {
    Play(PlayCmd),
    /// New knob values, reached over `ramp` seconds.
    Set {
        id: VoiceId,
        params: VoiceParams,
        ramp: f32,
    },
    /// New knob values for a live instrument.
    Control {
        id: VoiceId,
        controls: Controls,
    },
    Stop {
        id: VoiceId,
        fade: f32,
    },
    /// Volume of a whole group.
    Group {
        group: Group,
        gain: f32,
        ramp: f32,
    },
    /// Volume of everything, and a low-pass over the bedroom for the pause screen.
    Master {
        gain: f32,
        cutoff: f32,
        ramp: f32,
    },
    Reverb(ReverbParams),
}

/// A voice finished or was cut and its slot is free again.
pub struct Ended {
    pub id: VoiceId,
    /// Comes home to be freed: the audio thread must not wait for the memory allocator.
    pub instrument: Option<Box<dyn Instrument>>,
}

/// Numbers the audio thread publishes for tests, telemetry and the voice budget.
#[derive(Debug, Default)]
pub struct Stats {
    pub active_voices: AtomicU32,
    /// Highest output sample of the last quarter second, in thousandths.
    pub peak_milli: AtomicU32,
    /// Deepest limiter reduction of the last quarter second, in hundredths of a decibel.
    pub reduction_centi_db: AtomicU32,
    /// Time spent mixing as a share of the time available, in thousandths.
    pub load_milli: AtomicU32,
    /// Commands the game thread had to throw away because the queue was full.
    pub dropped: AtomicU32,
    /// Voices the mixer had to cut to make room.
    pub stolen: AtomicU32,
    pub frames: AtomicU64,
}

impl Stats {
    pub fn peak(&self) -> f32 {
        self.peak_milli.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn voices(&self) -> u32 {
        self.active_voices.load(Ordering::Relaxed)
    }

    pub fn load(&self) -> f32 {
        self.load_milli.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn reduction_db(&self) -> f32 {
        self.reduction_centi_db.load(Ordering::Relaxed) as f32 / 100.0
    }
}

const COMMAND_QUEUE: usize = 2048;
const EVENT_QUEUE: usize = 1024;

/// The game thread's end.
pub struct MixerHandle {
    tx: SyncSender<Command>,
    events: Mutex<Receiver<Ended>>,
    pub stats: Arc<Stats>,
}

/// The audio thread's end.
pub struct MixerFeed {
    rx: Receiver<Command>,
    events: SyncSender<Ended>,
    pub(super) stats: Arc<Stats>,
}

/// Makes the two ends of the command channel.
pub fn channel() -> (MixerHandle, MixerFeed) {
    let (tx, rx) = sync_channel(COMMAND_QUEUE);
    let (event_tx, event_rx) = sync_channel(EVENT_QUEUE);
    let stats = Arc::new(Stats::default());
    (
        MixerHandle {
            tx,
            events: Mutex::new(event_rx),
            stats: stats.clone(),
        },
        MixerFeed {
            rx,
            events: event_tx,
            stats,
        },
    )
}

impl MixerHandle {
    /// Queues a command. Never blocks: if the queue is full the command is dropped and counted.
    /// Returns whether it was taken.
    pub fn send(&self, command: Command) -> bool {
        match self.tx.try_send(command) {
            Ok(()) => true,
            Err(TrySendError::Full(_)) => {
                self.stats.dropped.fetch_add(1, Ordering::Relaxed);
                false
            }
            // No sound card: nobody is listening.
            Err(TrySendError::Disconnected(_)) => false,
        }
    }

    /// Voices that have ended since the last call.
    pub fn drain_ended(&self, mut each: impl FnMut(VoiceId)) {
        let Ok(events) = self.events.lock() else {
            return;
        };
        while let Ok(ended) = events.try_recv() {
            each(ended.id);
        }
    }
}

impl MixerFeed {
    pub(super) fn next_command(&self) -> Option<Command> {
        self.rx.try_recv().ok()
    }

    pub(super) fn emit(&self, ended: Ended) {
        let _ = self.events.try_send(ended);
    }
}
