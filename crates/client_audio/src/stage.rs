//! Decides which sounds are heard.
//!
//! Everybody who makes noise tells the [`Stage`] about it every frame: [`Stage::hold`] for sounds
//! that go on (engines, tyres, a burning torch) and [`Stage::play`] for things that happen. At the
//! end of the frame the stage works out what each of them sounds like from where the player is,
//! picks the ones that matter, and tells the mixer. Nobody else talks to the mixer.
//!
//! A held sound that is not asked for again fades out by itself, so there is nothing to clean up
//! when a car is wrecked or a match ends.

mod asked;
mod places;

use super::bank::Bank;
use super::ears::{Ears, Heard, Place};
pub use asked::{CarSound, Hold, LoopKey, RoomSound, Shot};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use places::{Candidate, KEEP, TOO_FAR, seated, worth_a_voice};
use sound_gen::bank::Sfx;
use sound_gen::dsp::{Rng, db, smoothstep, to_db};
use sound_gen::live::{Controls, Patch};
use sound_gen::mix::{
    Blast, Command, Group, MixerHandle, PlayCmd, Source, Start, Stats, VoiceId, VoiceParams,
};

/// Most one-shots at once. Together with the continuous sounds, the music and the commentator this
/// makes about 48 voices.
const MOST_SHOTS: usize = 18;
/// Seconds a value takes to arrive in the mixer. Longer than a frame, so motion is smooth.
const RAMP: f32 = 0.030;
/// One-shots of the same kind this close together in one frame are one sound.
const MERGE_RADIUS: f32 = 14.0;

struct Held {
    voice: VoiceId,
    patch: Patch,
    group: Group,
    /// Furniture in the way, smoothed.
    blocked: f32,
    blocked_goal: f32,
    /// Frame of the last look for furniture.
    looked: u32,
    asked: u32,
    /// When it began.
    since: f32,
    /// Seconds it takes to end.
    release: f32,
    sent: Option<(VoiceParams, Controls)>,
}

struct Playing {
    voice: VoiceId,
    sfx: Sfx,
    started: f32,
    /// When it was meant to begin: a wrench on two nuts is asked for in one frame.
    due: f32,
    ends: f32,
    point: Option<Vec3>,
    /// Loudness at the ears in dB plus its importance.
    score: f32,
}

/// How much furniture is between the ears and a point, 0..1.
pub type Look<'a> = &'a mut dyn FnMut(Vec3) -> f32;

#[derive(Resource)]
pub struct Stage {
    mixer: MixerHandle,
    next: u32,
    frame: u32,
    now: f32,
    rng: Rng,
    asked: Vec<Hold>,
    held: HashMap<LoopKey, Held>,
    /// Furniture in the way of sounds that do not play, and until when that counts.
    shaded: HashMap<LoopKey, (f32, f32)>,
    shots: Vec<Shot>,
    playing: Vec<Playing>,
    last_take: HashMap<Sfx, usize>,
    /// Kept while recording.
    pub tally: Option<Tally>,
}

/// What was played so far, for judging a recording.
#[derive(Clone, Default)]
pub struct Tally {
    /// How often each one-shot was heard and with how much energy.
    pub shots: HashMap<Sfx, (u32, f32)>,
    /// How often each continuous sound was started. Many starts mean that something flickers.
    pub loops: HashMap<Patch, u32>,
}

/// Seconds for which a sound that goes on is news, and after which the ear has got used to it.
const NEWS: (f32, f32) = (1.2, 4.5);
/// Seconds for which the furniture in front of a sound that does not play is remembered. Without
/// that, a car behind the wardrobe would come back in every frame, be found too quiet and go again.
const SHADE: f32 = 1.5;

impl Stage {
    pub fn new(mixer: MixerHandle) -> Self {
        Self {
            mixer,
            next: 0,
            frame: 0,
            now: 0.0,
            rng: Rng::named("stage", 0),
            asked: Vec::new(),
            held: HashMap::default(),
            shaded: HashMap::default(),
            shots: Vec::new(),
            playing: Vec::new(),
            last_take: HashMap::default(),
            tally: None,
        }
    }

    /// Asks for a continuous sound in this frame.
    pub fn hold(&mut self, hold: Hold) {
        self.asked.push(hold);
    }

    /// Something happened.
    pub fn play(&mut self, shot: Shot) {
        self.shots.push(shot);
    }

    /// Anything the mixer understands: volumes, the room, music.
    pub fn tell(&self, command: Command) {
        self.mixer.send(command);
    }

    /// A name for a voice the caller looks after itself.
    pub fn new_voice(&mut self) -> VoiceId {
        self.next = self.next.wrapping_add(1);
        VoiceId(self.next)
    }

    /// What the mixer reports about itself.
    pub fn stats(&self) -> &Stats {
        &self.mixer.stats
    }

    /// Continuous sounds and one-shots playing now.
    pub fn count(&self) -> (usize, usize) {
        (self.held.len(), self.playing.len())
    }

    /// Ends the frame: everything asked for since the last call is weighed and sent to the mixer.
    pub fn settle(&mut self, ears: &Ears, bank: &Bank, dt: f32, look: Look) {
        self.frame = self.frame.wrapping_add(1);
        self.now += dt;
        let mut gone = Vec::new();
        self.mixer.drain_ended(|id| gone.push(id));
        self.held.retain(|_, held| !gone.contains(&held.voice));
        let now = self.now;
        self.playing
            .retain(|p| !gone.contains(&p.voice) && p.ends > now);
        self.settle_loops(ears, bank, dt, look);
        self.settle_shots(ears, bank, look);
    }

    fn settle_loops(&mut self, ears: &Ears, bank: &Bank, dt: f32, look: Look) {
        let asked = std::mem::take(&mut self.asked);
        let now = self.now;
        self.shaded.retain(|_, (_, until)| *until > now);
        let mut heard: Vec<Candidate> = Vec::with_capacity(asked.len());
        for hold in &asked {
            let playing = self.held.get(&hold.key).map(|held| held.blocked);
            // What already plays stays, unless something is clearly more important.
            let keep = if playing.is_some() { KEEP } else { 0.0 };
            let mut h = ears.hear(hold.place, hold.reach, playing.unwrap_or(0.0));
            if playing.is_none() && worth_a_voice(hold, to_db(h.gain)) {
                // Near enough, if nothing stands in the way.
                let blocked = self.shade(hold, look);
                h = ears.hear(hold.place, hold.reach, blocked);
            }
            let near = to_db(h.gain) + keep;
            if worth_a_voice(hold, near) {
                let score = near + hold.level + 6.0 * f32::from(hold.priority);
                heard.push((*hold, h, score));
            }
        }
        let heard = seated(heard);

        // Look for furniture where it was not checked for longest.
        let mut stale: Vec<(u32, LoopKey, Vec3)> = heard
            .iter()
            .filter_map(|(hold, _, _)| {
                let held = self.held.get(&hold.key)?;
                Some((self.frame - held.looked, hold.key, hold.place.point()?))
            })
            .collect();
        stale.sort_by_key(|(age, ..)| std::cmp::Reverse(*age));
        for (_, key, point) in stale.into_iter().take(2) {
            let blocked = look(point);
            if let Some(held) = self.held.get_mut(&key) {
                held.blocked_goal = blocked;
                held.looked = self.frame;
            }
        }

        for (hold, h, _) in heard {
            let age = self
                .held
                .get(&hold.key)
                .map_or(0.0, |held| now - held.since);
            let level = hold.level - hold.settles * smoothstep(NEWS.0, NEWS.1, age);
            let params = VoiceParams {
                gain: h.gain * db(level),
                pan: h.pan,
                rate: h.rate,
                cutoff: h.cutoff,
                send: h.send,
                width: h.gain.min(1.0),
            };
            let same = self
                .held
                .get(&hold.key)
                .is_some_and(|held| held.patch == hold.patch && held.group == hold.group);
            if !same {
                let blocked = if let Some(old) = self.held.remove(&hold.key) {
                    self.mixer.send(Command::Stop {
                        id: old.voice,
                        fade: 0.10,
                    });
                    old.blocked
                } else {
                    self.shaded.get(&hold.key).map_or(0.0, |s| s.0)
                };
                let voice = self.new_voice();
                let seed = voice.0.wrapping_mul(0x9e37_79b9) | 1;
                let sent = self.mixer.send(Command::Play(PlayCmd {
                    id: voice,
                    source: Source::Live(bank.build(hold.patch, &hold.controls, seed)),
                    group: hold.group,
                    params,
                    looped: true,
                    start: Start::Beginning,
                    flat: hold.place == Place::Flat,
                    fade_in: hold.fade,
                    delay: 0.0,
                    priority: 10 + hold.priority,
                    blast: Blast::No,
                }));
                if sent {
                    if let Some(tally) = &mut self.tally {
                        *tally.loops.entry(hold.patch).or_default() += 1;
                    }
                    let loud = to_db(params.gain);
                    debug!("{now:.2} + {:?} {:?} {loud:.0} dB", hold.key, hold.patch);
                    self.held.insert(
                        hold.key,
                        Held {
                            voice,
                            patch: hold.patch,
                            group: hold.group,
                            blocked,
                            blocked_goal: blocked,
                            looked: self.frame,
                            asked: self.frame,
                            since: now,
                            release: hold.release,
                            sent: Some((params, hold.controls)),
                        },
                    );
                }
                continue;
            }
            let Some(held) = self.held.get_mut(&hold.key) else {
                continue;
            };
            held.asked = self.frame;
            held.blocked += (held.blocked_goal - held.blocked) * (1.0 - (-dt / 0.12).exp());
            let (old_params, old_controls) = held.sent.unwrap_or((params, hold.controls));
            if old_params != params || held.sent.is_none() {
                self.mixer.send(Command::Set {
                    id: held.voice,
                    params,
                    ramp: RAMP.max(dt * 1.5),
                });
            }
            if old_controls != hold.controls || held.sent.is_none() {
                self.mixer.send(Command::Control {
                    id: held.voice,
                    controls: hold.controls,
                });
            }
            held.sent = Some((params, hold.controls));
        }

        let (frame, mixer, shaded) = (self.frame, &self.mixer, &mut self.shaded);
        self.held.retain(|key, held| {
            let wanted = held.asked == frame;
            if !wanted {
                debug!("{now:.2} - {key:?} {:?}", held.patch);
                shaded.insert(*key, (held.blocked, now + SHADE));
                mixer.send(Command::Stop {
                    id: held.voice,
                    fade: held.release,
                });
            }
            wanted
        });
    }

    /// How much furniture is in front of a sound that does not play yet, 0..1.
    fn shade(&mut self, hold: &Hold, look: Look) -> f32 {
        let Some(point) = hold.place.point() else {
            return 0.0;
        };
        let until = self.now + SHADE;
        let shade = self.shaded.entry(hold.key);
        shade.or_insert_with(|| (look(point), until)).0
    }

    fn settle_shots(&mut self, ears: &Ears, bank: &Bank, look: Look) {
        let mut shots = std::mem::take(&mut self.shots);
        merge(&mut shots);
        let mut heard: Vec<(Shot, Heard, f32)> = Vec::with_capacity(shots.len());
        for shot in &shots {
            let card = shot.sfx.card();
            let h = ears.hear(shot.place, card.reach, 0.0);
            let near = to_db(h.gain) + shot.level.min(0.0);
            if near > TOO_FAR {
                let score =
                    to_db(h.gain) + shot.level + card.level + 6.0 * f32::from(card.priority);
                heard.push((*shot, h, score));
            }
        }
        heard.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (rank, (shot, mut h, score)) in heard.into_iter().enumerate() {
            let card = shot.sfx.card();
            let point = shot.place.point();
            let due = self.now + shot.delay;
            if self.is_echo(shot.sfx, due, score, point) {
                continue;
            }
            let sample = match shot.take {
                Some(take) => bank.takes(shot.sfx).get(take).cloned(),
                None => self.pick(bank, shot.sfx),
            };
            let Some(sample) = sample.filter(|s| s.frames() > 0) else {
                continue;
            };
            if !self.room_for(score) {
                continue;
            }
            if let (Some(point), true) = (point, rank < 3 && !card.ui()) {
                h = ears.hear(shot.place, card.reach, look(point));
            }
            let pitch = shot.pitch * (1.0 + card.wander * self.rng.signed());
            let rate = (pitch * h.rate).clamp(0.25, 3.0);
            let voice = self.new_voice();
            let delay = shot.delay + h.delay;
            let sent = self.mixer.send(Command::Play(PlayCmd {
                id: voice,
                source: Source::Sample(sample.clone()),
                group: if shot.mine && card.group == Group::Sfx {
                    Group::Mine
                } else {
                    card.group
                },
                params: VoiceParams {
                    gain: h.gain * db(shot.level + card.level),
                    pan: h.pan,
                    rate,
                    cutoff: h.cutoff,
                    send: h.send * card.wet,
                    width: 1.0,
                },
                looped: false,
                start: Start::Beginning,
                flat: shot.place == Place::Flat,
                fade_in: 0.0,
                delay,
                priority: card.priority,
                blast: shot.sfx.blast(),
            }));
            if sent {
                let loud = to_db(h.gain) + shot.level + card.level;
                let whose = if shot.mine { "mine" } else { "" };
                debug!("{:.2} ! {} {loud:.0} dB {whose}", self.now, card.name);
                if let Some(tally) = &mut self.tally {
                    let (count, energy) = tally.shots.entry(shot.sfx).or_default();
                    *count += 1;
                    *energy += (h.gain * db(shot.level + card.level)).powi(2) * sample.energy();
                }
                self.playing.push(Playing {
                    voice,
                    sfx: shot.sfx,
                    started: self.now,
                    due,
                    ends: self.now + delay + sample.seconds() / rate + 0.1,
                    point,
                    score,
                });
            }
        }
    }

    /// The same sound begins at almost the same moment in the same place, and is not much softer.
    fn is_echo(&self, sfx: Sfx, due: f32, score: f32, point: Option<Vec3>) -> bool {
        self.playing.iter().any(|p| {
            p.sfx == sfx
                && (due - p.due).abs() < sfx.card().gap
                && p.score + 6.0 > score
                && match (p.point, point) {
                    (Some(a), Some(b)) => a.distance(b) < 2.0 * MERGE_RADIUS,
                    _ => true,
                }
        })
    }

    /// Makes room for a sound of this importance, or says no.
    fn room_for(&mut self, score: f32) -> bool {
        if self.playing.len() < MOST_SHOTS {
            return true;
        }
        let now = self.now;
        // A sound that has been going on for a while has said what it had to say.
        let worth = |p: &Playing| p.score - 14.0 * (now - p.started) / (p.ends - p.started);
        let weakest = (0..self.playing.len())
            .min_by(|a, b| worth(&self.playing[*a]).total_cmp(&worth(&self.playing[*b])));
        match weakest {
            Some(i) if worth(&self.playing[i]) < score => {
                let old = self.playing.swap_remove(i);
                self.mixer.send(Command::Stop {
                    id: old.voice,
                    fade: 0.03,
                });
                true
            }
            _ => false,
        }
    }

    /// A recording of the sound, never the same twice in a row.
    fn pick(&mut self, bank: &Bank, sfx: Sfx) -> Option<std::sync::Arc<sound_gen::mix::Sample>> {
        let takes = bank.takes(sfx);
        let count = takes.len();
        if count == 0 {
            return None;
        }
        let last = self.last_take.get(&sfx).copied().unwrap_or(usize::MAX);
        let mut take = self.rng.index(count);
        if take == last {
            take = (take + 1) % count;
        }
        self.last_take.insert(sfx, take);
        takes.get(take).cloned()
    }
}

/// Ten pellets that land on one car in one frame are one louder hit.
fn merge(shots: &mut Vec<Shot>) {
    let mut merged: Vec<Shot> = Vec::with_capacity(shots.len());
    for shot in shots.drain(..) {
        let twin = merged.iter_mut().find(|m| {
            m.sfx == shot.sfx
                && m.take == shot.take
                && m.mine == shot.mine
                && (m.delay - shot.delay).abs() < 0.02
                && match (m.place.point(), shot.place.point()) {
                    (Some(a), Some(b)) => a.distance(b) < MERGE_RADIUS,
                    (None, None) => m.place == shot.place,
                    _ => false,
                }
        });
        match twin {
            Some(twin) => {
                let louder = twin.level.max(shot.level);
                twin.level = (louder + 1.5).min(louder.max(6.0));
            }
            None => merged.push(shot),
        }
    }
    *shots = merged;
}

#[cfg(test)]
mod tests;
