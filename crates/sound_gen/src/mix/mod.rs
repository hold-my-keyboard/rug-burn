//! The real-time mixer: a pool of voices, group buses, the room and a limiter.
//!
//! It runs inside the audio thread (as one effect of `bevy_kira_audio`, see `audio::output`), and
//! offline in tests, in `examples/lab.rs` and when a match is recorded to a file; all of them call the
//! same [`Mixer::render`]. The game thread never touches it: it sends [`Command`]s and gets back which
//! voices ended.

mod duck;
mod glue;
mod limiter;
mod proto;
mod reverb;
mod tone;
mod voice;

pub use limiter::CEILING;
pub use proto::{
    Blast, Command, Ended, Group, MixerFeed, MixerHandle, OPEN, PlayCmd, ReverbParams, Sample,
    Source, Start, Stats, VoiceId, VoiceParams, channel,
};

use crate::dsp::db;
use crate::dsp::live::Svf;
use duck::Ducker;
use glue::Glue;
use limiter::Limiter;
use reverb::Reverb;
use std::sync::atomic::Ordering;
use tone::Desk;
use voice::{Smooth, Target, Voice};

/// Samples mixed between two control updates.
pub const BLOCK: usize = 64;
/// Size of the voice pool. The game asks for about 48 at most; the rest is room for fades.
pub const MAX_VOICES: usize = 64;
/// Highest bass note: anything lower only moves the loudspeaker.
const FLOOR_HZ: f32 = 24.0;
/// Everything is turned down by this before the limiter, so that a lively fight with several cars
/// stays free and only explosions reach the ceiling.
const HEADROOM: f32 = 0.5;
/// So many blasts are at full loudness at the same time. The next ones get quieter by these steps, in
/// dB, and all further ones by the last: ten explosions in a second are a battle, not a wall of noise.
const FULL_BLASTS: usize = 3;
const SOFTER: [f32; 3] = [-4.0, -6.0, -8.0];
/// A blast this much quieter than a new one, as a factor, is somewhere else in the room and does not
/// count as its company.
const SAME_FIGHT: f32 = 0.5;

type Stereo = [[f32; BLOCK]; 2];

/// Hears every group by itself, left and right, before one drowns out the other, and with the number
/// [`Group::COUNT`] the echo of the room.
pub type Tap = Box<dyn FnMut(usize, &[f32], &[f32]) + Send>;

pub struct Mixer {
    rate: f32,
    voices: Vec<Voice>,
    volumes: [Smooth; Group::COUNT],
    master: Smooth,
    world_cutoff: Smooth,
    muffle: [Svf; 2],
    floor: [Svf; 2],
    ducker: Ducker,
    reverb: Reverb,
    desk: Option<Desk>,
    glue: Option<Glue>,
    limiter: Limiter,
    feed: Option<MixerFeed>,
    tap: Option<Tap>,
    /// Voices that ended in this call, waiting to be reported.
    ended: Vec<Ended>,
    age: u64,
    /// How much softer than asked for the last bang is, as a factor.
    last_bang: f32,
    softened: u32,
    stolen: u32,
    meter_frames: u32,
    buses: Box<[Stereo; Group::COUNT]>,
    send: [f32; BLOCK],
    /// Energy of every group after ducking, and how many samples that is.
    energy: [f64; Group::COUNT],
    counted: u64,
}

impl Mixer {
    /// A mixer for an output at `rate` Hz. With a `feed`, commands are read from it at every call of
    /// [`Mixer::render`]; without one, call [`Mixer::apply`] yourself.
    pub fn new(rate: f32, feed: Option<MixerFeed>) -> Self {
        Self {
            rate,
            voices: (0..MAX_VOICES).map(|_| Voice::default()).collect(),
            volumes: [Smooth::new(1.0); Group::COUNT],
            master: Smooth::new(1.0),
            world_cutoff: Smooth::new(OPEN),
            muffle: [Svf::default(); 2],
            floor: [Svf::new(FLOOR_HZ * 48_000.0 / rate, 0.7); 2],
            ducker: Ducker::new(),
            reverb: Reverb::new(rate),
            desk: None,
            glue: None,
            limiter: Limiter::new(rate),
            feed,
            tap: None,
            ended: Vec::with_capacity(MAX_VOICES * 2),
            age: 0,
            last_bang: 1.0,
            softened: 0,
            stolen: 0,
            meter_frames: 0,
            buses: Box::new([[[0.0; BLOCK]; 2]; Group::COUNT]),
            send: [0.0; BLOCK],
            energy: [0.0; Group::COUNT],
            counted: 0,
        }
    }

    /// The finished desk, as the game is heard: everybody has a place, see [`tone`], and everything is
    /// held together, see [`glue`].
    pub fn finished(mut self) -> Self {
        self.desk = Some(Desk::new(self.rate));
        self.glue = Some(Glue::new(self.rate));
        self
    }

    /// Lets somebody listen to the groups one by one, for judging a mix.
    pub fn tapped(mut self, tap: Tap) -> Self {
        self.tap = Some(tap);
        self
    }

    /// Average level of every group in the output since the last call, in dB.
    pub fn take_levels(&mut self) -> [f32; Group::COUNT] {
        let counted = self.counted.max(1) as f64;
        let levels = self
            .energy
            .map(|e| 10.0 * (e / counted).max(1e-12).log10() as f32);
        self.energy = [0.0; Group::COUNT];
        self.counted = 0;
        levels
    }

    /// The sound card changed its rate: voices carry on, the room is rebuilt.
    pub fn set_rate(&mut self, rate: f32) {
        if (rate - self.rate).abs() > 0.5 {
            let room = self.reverb.target();
            self.rate = rate;
            self.reverb = Reverb::new(rate);
            self.reverb.set(room);
            self.desk = self.desk.is_some().then(|| Desk::new(rate));
            self.glue = self.glue.is_some().then(|| Glue::new(rate));
            self.limiter = Limiter::new(rate);
            self.floor = [Svf::new(FLOOR_HZ * 48_000.0 / rate, 0.7); 2];
        }
    }

    pub fn active_voices(&self) -> usize {
        self.voices.iter().filter(|v| v.active).count()
    }

    /// Voices cut off to make room since the start.
    pub fn stolen(&self) -> u32 {
        self.stolen
    }

    /// Blasts that were made softer since the start, because others went off at the same time.
    pub fn softened(&self) -> u32 {
        self.softened
    }

    pub fn apply(&mut self, command: Command) {
        let rate = self.rate;
        match command {
            Command::Play(cmd) => self.play(cmd),
            Command::Set { id, params, ramp } => {
                if let Some(v) = self.find(id) {
                    v.set(params, ramp * rate);
                }
            }
            Command::Control { id, controls } => {
                if let Some(v) = self.find(id) {
                    v.control(&controls);
                }
            }
            Command::Stop { id, fade } => {
                if let Some(v) = self.find(id) {
                    v.stop(fade * rate);
                }
            }
            Command::Group { group, gain, ramp } => {
                self.volumes[group as usize].set(gain, ramp * rate);
            }
            Command::Master { gain, cutoff, ramp } => {
                self.master.set(gain, ramp * rate);
                self.world_cutoff.set(cutoff, ramp * rate);
            }
            Command::Reverb(params) => self.reverb.set(params),
        }
    }

    fn find(&mut self, id: VoiceId) -> Option<&mut Voice> {
        self.voices.iter_mut().find(|v| v.active && v.id == id)
    }

    fn play(&mut self, cmd: PlayCmd) {
        let other = match cmd.start {
            Start::With(id) => self
                .voices
                .iter()
                .find(|v| v.active && v.id == id)
                .and_then(Voice::position),
            Start::Beginning | Start::At(_) => None,
        };
        let slot = self
            .voices
            .iter()
            .position(|v| !v.active)
            .or_else(|| self.make_room(cmd.priority));
        let Some(slot) = slot else {
            // Everything playing matters more than this: it is the one that goes unheard.
            let instrument = match cmd.source {
                Source::Live(instrument) => Some(instrument),
                Source::Sample(_) => None,
            };
            self.ended.push(Ended {
                id: cmd.id,
                instrument,
            });
            return;
        };
        self.age += 1;
        let crowd = match cmd.blast {
            Blast::No => 1.0,
            Blast::Bang => {
                self.last_bang = self.crowd(cmd.params.gain);
                self.softened += u32::from(self.last_bang < 1.0);
                self.last_bang
            }
            Blast::Bass => self.last_bang,
        };
        self.voices[slot].start(cmd, self.rate, self.age, other, crowd);
    }

    /// The factor for a new bang of this loudness, with those that go off right now.
    fn crowd(&self, gain: f32) -> f32 {
        let company = |v: &&Voice| v.bang() > SAME_FIGHT * gain;
        let others = self.voices.iter().filter(company).count();
        match others.checked_sub(FULL_BLASTS) {
            Some(more) => db(SOFTER[more.min(SOFTER.len() - 1)]),
            None => 1.0,
        }
    }

    /// Cuts the voice that is missed least: one that fades out already, then the lowest priority,
    /// then the quietest, then the oldest.
    fn make_room(&mut self, priority: u8) -> Option<usize> {
        let rank = |v: &Voice| {
            if v.stopping() { 0 } else { 1 + v.priority }
        };
        let (slot, _) = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, v)| rank(v) <= 1 + priority && v.group != Group::Own as usize)
            .min_by(|(_, a), (_, b)| {
                rank(a)
                    .cmp(&rank(b))
                    .then(a.loudness().total_cmp(&b.loudness()))
                    .then(a.age.cmp(&b.age))
            })?;
        let ended = self.voices[slot].finish();
        self.ended.push(ended);
        self.stolen += 1;
        Some(slot)
    }

    /// Mixes the next `out.len()` stereo frames and adds them to `out`.
    pub fn render(&mut self, out: &mut [[f32; 2]]) {
        while let Some(command) = self.feed.as_ref().and_then(MixerFeed::next_command) {
            self.apply(command);
        }
        for chunk in out.chunks_mut(BLOCK) {
            self.block(chunk);
        }
        self.publish(out.len());
    }

    fn block(&mut self, out: &mut [[f32; 2]]) {
        let n = out.len();
        self.send[..n].fill(0.0);
        for bus in self.buses.iter_mut() {
            bus[0][..n].fill(0.0);
            bus[1][..n].fill(0.0);
        }
        for voice in self.voices.iter_mut().filter(|v| v.active) {
            let [left, right] = &mut self.buses[voice.group];
            let alive = voice.render(
                self.rate,
                &mut Target {
                    left: &mut left[..n],
                    right: &mut right[..n],
                    send: &mut self.send[..n],
                },
            );
            if !alive {
                self.ended.push(voice.finish());
            }
        }

        // Group volumes and tone, then who drowns out whom.
        let mut levels = [0.0f32; Group::COUNT];
        for (group, ((bus, volume), level)) in self
            .buses
            .iter_mut()
            .zip(&mut self.volumes)
            .zip(&mut levels)
            .enumerate()
        {
            let (from, to) = volume.advance(n);
            let seat = self.desk.as_ref().map_or(1.0, |desk| desk.level(group));
            let (from, to) = (from * seat, to * seat);
            for side in bus.iter_mut() {
                for (i, x) in side[..n].iter_mut().enumerate() {
                    *x *= from + (to - from) * i as f32 / n as f32;
                }
            }
            if let Some(desk) = &mut self.desk {
                desk.shape(group, bus, n);
            }
            let energy: f32 = bus.iter().flat_map(|side| &side[..n]).map(|x| x * x).sum();
            *level = (energy / (2 * n) as f32).sqrt();
        }
        let (before, after) = self.ducker.follow(&levels, n, self.rate);

        // The reverb belongs to the room, so it goes through the room's muffling too.
        let mut world: Stereo = [[0.0; BLOCK]; 2];
        let mut front: Stereo = [[0.0; BLOCK]; 2];
        let [wl, wr] = &mut world;
        self.reverb
            .process(&self.send[..n], &mut wl[..n], &mut wr[..n]);
        let room = self.volumes[Group::Sfx as usize].value();
        for x in wl[..n].iter_mut().chain(&mut wr[..n]) {
            *x *= room;
        }
        if let Some(tap) = &mut self.tap {
            for (part, [left, right]) in self.buses.iter().enumerate() {
                tap(part, &left[..n], &right[..n]);
            }
            tap(Group::COUNT, &wl[..n], &wr[..n]);
        }
        for (group, bus) in Group::ALL.into_iter().zip(self.buses.iter()) {
            let (from, to) = (before[group as usize], after[group as usize]);
            let into = if group.in_the_room() {
                &mut world
            } else {
                &mut front
            };
            let mut energy = 0.0;
            for (sum, side) in into.iter_mut().zip(bus) {
                for (i, (s, x)) in sum[..n].iter_mut().zip(side).enumerate() {
                    let y = x * (from + (to - from) * i as f32 / n as f32);
                    energy += y * y;
                    *s += y;
                }
            }
            self.energy[group as usize] += f64::from(0.5 * energy * HEADROOM * HEADROOM);
        }
        self.counted += n as u64;
        let (_, cutoff) = self.world_cutoff.advance(n);
        if cutoff < OPEN * 0.98 {
            for (filter, side) in self.muffle.iter_mut().zip(&mut world) {
                filter.tune(cutoff * 48_000.0 / self.rate, 0.7);
                for x in &mut side[..n] {
                    *x = filter.low(*x);
                }
            }
        }

        let (g0, g1) = self.master.advance(n);
        let mut mix: Stereo = [[0.0; BLOCK]; 2];
        for (((mix, floor), world), front) in
            mix.iter_mut().zip(&mut self.floor).zip(&world).zip(&front)
        {
            for (i, x) in mix[..n].iter_mut().enumerate() {
                let gain = HEADROOM * (g0 + (g1 - g0) * i as f32 / n as f32);
                *x = floor.high((world[i] + front[i]) * gain);
            }
        }
        let [left, right] = &mut mix;
        if let Some(glue) = &mut self.glue {
            glue.process(&mut left[..n], &mut right[..n]);
        }
        for ((frame, l), r) in out.iter_mut().zip(left).zip(right) {
            self.limiter.process(l, r);
            frame[0] += *l;
            frame[1] += *r;
        }
        for filter in self.floor.iter_mut().chain(&mut self.muffle) {
            filter.settle();
        }
    }

    fn publish(&mut self, frames: usize) {
        for ended in self.ended.drain(..) {
            if let Some(feed) = &self.feed {
                feed.emit(ended);
            }
        }
        self.meter_frames += frames as u32;
        let Some(feed) = &self.feed else { return };
        let stats = &feed.stats;
        if self.meter_frames as f32 >= self.rate * 0.25 {
            self.meter_frames = 0;
            let (peak, deepest) = self.limiter.take_meter();
            stats
                .peak_milli
                .store((peak * 1000.0) as u32, Ordering::Relaxed);
            stats.reduction_centi_db.store(
                (-2000.0 * deepest.max(1e-4).log10()) as u32,
                Ordering::Relaxed,
            );
            stats.stolen.store(self.stolen, Ordering::Relaxed);
        }
        stats
            .active_voices
            .store(self.active_voices() as u32, Ordering::Relaxed);
        stats.frames.fetch_add(frames as u64, Ordering::Relaxed);
    }

    /// For the output adapter: how much of the available time the last call took.
    pub fn set_load(&self, load: f32) {
        if let Some(feed) = &self.feed {
            feed.stats
                .load_milli
                .store((load * 1000.0) as u32, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
mod tests;
