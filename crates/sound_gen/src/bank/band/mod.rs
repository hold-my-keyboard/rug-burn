//! The toy band: music made in code, for as long as there is no recorded music.
//!
//! A [`Score`] is an endless strip of stereo tape. Notes that ring past its end ring on at its start,
//! so the loop has no seam. The three match tunes have the same length and tempo and can be faded
//! into each other at any moment.

mod chase;
mod garage;
mod menu;
mod players;

use crate::dsp::buf::Buf;
use crate::dsp::rng::Rng;
use crate::dsp::{SR, loudness, midi_hz, secs};
use crate::mix::Sample;
use players::{bass, ukulele};

/// A piece of music that goes on until it is stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tune {
    Menu,
    Garage,
    GarageBuggy,
    GarageMuscle,
    GarageCrawler,
    GarageBigRig,
    GarageTank,
    GarageLoader,
    /// Every way to play has a song of its own, in two halves that run in step. The calm one is the
    /// bare groove, for a match in which little happens...
    WreckCalm,
    /// ...and the hot one the whole band, in the middle of a fight.
    WreckHot,
    TeamsCalm,
    TeamsHot,
    KingCalm,
    KingHot,
    RaceCalm,
    RaceHot,
    /// The last minute and sudden death, whatever is played.
    LastMinute,
}

impl Tune {
    pub const ALL: [Self; 17] = [
        Self::Menu,
        Self::Garage,
        Self::GarageBuggy,
        Self::GarageMuscle,
        Self::GarageCrawler,
        Self::GarageBigRig,
        Self::GarageTank,
        Self::GarageLoader,
        Self::WreckCalm,
        Self::WreckHot,
        Self::TeamsCalm,
        Self::TeamsHot,
        Self::KingCalm,
        Self::KingHot,
        Self::RaceCalm,
        Self::RaceHot,
        Self::LastMinute,
    ];

    /// Name of the recording that is played instead when it exists.
    pub fn name(self) -> &'static str {
        match self {
            Self::Menu => "music/menu",
            Self::Garage => "music/garage",
            Self::GarageBuggy => "music/garage_buggy",
            Self::GarageMuscle => "music/garage_muscle",
            Self::GarageCrawler => "music/garage_crawler",
            Self::GarageBigRig => "music/garage_big_rig",
            Self::GarageTank => "music/garage_tank",
            Self::GarageLoader => "music/garage_loader",
            Self::WreckCalm => "music/deathmatch_calm",
            Self::WreckHot => "music/deathmatch_hot",
            Self::TeamsCalm => "music/teams_calm",
            Self::TeamsHot => "music/teams_hot",
            Self::KingCalm => "music/king_calm",
            Self::KingHot => "music/king_hot",
            Self::RaceCalm => "music/race_calm",
            Self::RaceHot => "music/race_hot",
            Self::LastMinute => "music/last_minute",
        }
    }

    /// Average loudness in dB. In a fight the band plays as loud as the player's own motor. Blasts
    /// and the commentator push it aside for as long as they last.
    pub fn level(self) -> f32 {
        match self {
            Self::Menu => -17.0,
            Self::Garage
            | Self::GarageBuggy
            | Self::GarageMuscle
            | Self::GarageCrawler
            | Self::GarageBigRig
            | Self::GarageTank
            | Self::GarageLoader => -20.0,
            Self::WreckCalm | Self::TeamsCalm | Self::KingCalm | Self::RaceCalm => -18.5,
            Self::WreckHot | Self::TeamsHot | Self::KingHot | Self::RaceHot => -16.5,
            Self::LastMinute => -15.5,
        }
    }

    /// The band plays it once through, ready to loop at 0 dB. It knows one tune for all matches.
    pub fn sample(self) -> Sample {
        let tape = match self {
            Self::Menu => menu::tape(),
            Self::Garage
            | Self::GarageBuggy
            | Self::GarageMuscle
            | Self::GarageCrawler
            | Self::GarageBigRig
            | Self::GarageTank
            | Self::GarageLoader => garage::tape(),
            Self::WreckCalm | Self::TeamsCalm | Self::KingCalm | Self::RaceCalm => chase::tape(0),
            Self::WreckHot | Self::TeamsHot | Self::KingHot | Self::RaceHot => chase::tape(1),
            Self::LastMinute => chase::tape(2),
        };
        let mono: Buf = tape.chunks(2).map(|f| 0.5 * (f[0] + f[1])).collect();
        Sample::pack(&tape, true, SR).at_loudness(loudness::steady(&mono))
    }

    /// How many bars [`Tune::sample`] has.
    pub fn bars(self) -> u32 {
        match self {
            Self::Menu => 16,
            _ => 8,
        }
    }
}

/// Notes as (MIDI number, eighths). 0 is a rest.
type Line = &'static [(u8, u8)];

struct Score {
    tape: Vec<[f32; 2]>,
    /// Samples per eighth.
    eighth: f32,
    /// How late every second eighth comes, as a share of an eighth.
    swing: f32,
    rng: Rng,
}

impl Score {
    fn new(name: &str, bpm: f32, swing: f32, bars: usize) -> Self {
        let eighth = SR * 30.0 / bpm;
        let frames = (eighth * (bars * 8) as f32).round() as usize;
        Self {
            tape: vec![[0.0; 2]; frames],
            eighth,
            swing,
            rng: Rng::named(name, 0),
        }
    }

    /// Puts a sound on the tape. `at` counts eighths, `side` goes from -1 (left) to 1.
    fn put(&mut self, at: f32, sound: &[f32], gain: f32, side: f32) {
        let late = if (at as usize) % 2 == 1 {
            self.swing
        } else {
            0.0
        };
        // Nobody in this band hits the beat exactly.
        let loose = 0.004 * SR * self.rng.signed();
        let start = ((at + late) * self.eighth + loose).max(0.0) as usize;
        let (left, right) = (gain * (1.0 - side).min(1.0), gain * (1.0 + side).min(1.0));
        let frames = self.tape.len();
        for (i, x) in sound.iter().enumerate() {
            let frame = &mut self.tape[(start + i) % frames];
            frame[0] += left * x;
            frame[1] += right * x;
        }
    }

    /// Plays a line of notes on one instrument, starting at a bar.
    fn line(
        &mut self,
        bar: usize,
        notes: Line,
        up: i32,
        gain: f32,
        side: f32,
        play: fn(&mut Rng, f32, f32) -> Buf,
    ) {
        let mut at = (bar * 8) as f32;
        for (note, length) in notes {
            if *note > 0 {
                let hz = midi_hz((i32::from(*note) + up) as f32);
                let seconds = f32::from(*length) * self.eighth / SR;
                let sound = play(&mut self.rng, hz, seconds);
                let accent = if (at as usize).is_multiple_of(4) {
                    1.0
                } else {
                    0.8
                };
                self.put(at, &sound, gain * accent, side);
            }
            at += f32::from(*length);
        }
    }

    /// The small room the band sits in, then the finished tape, left and right in turn.
    fn finish(self) -> Vec<f32> {
        const ECHOES: [(f32, f32, usize); 6] = [
            (0.0113, 0.20, 0),
            (0.0171, 0.18, 1),
            (0.0293, 0.13, 1),
            (0.0371, 0.12, 0),
            (0.0592, 0.07, 0),
            (0.0717, 0.06, 1),
        ];
        let frames = self.tape.len();
        let mut out = self.tape.clone();
        for (delay, gain, swap) in ECHOES {
            let delay = secs(delay);
            for (i, frame) in self.tape.iter().enumerate() {
                let to = &mut out[(i + delay) % frames];
                to[0] += gain * frame[swap];
                to[1] += gain * frame[1 - swap];
            }
        }
        out.into_flattened()
    }
}

/// Oom on one and three, a strum on two and four. `chords` has the bass note and the notes of the
/// strum for every bar.
fn oompah(score: &mut Score, chords: &[(u8, [u8; 3])], gain: f32) {
    for (bar, (root, strum)) in chords.iter().enumerate() {
        let at = (bar * 8) as f32;
        let long = 2.0 * score.eighth / SR;
        for (beat, note) in [(0.0, *root), (4.0, root + 7)] {
            let low = bass(&mut score.rng, midi_hz(f32::from(note)), long);
            score.put(at + beat, &low, gain, -0.05);
        }
        for beat in [2.0, 6.0] {
            for (k, note) in strum.iter().enumerate() {
                let string = ukulele(&mut score.rng, midi_hz(f32::from(*note)), 0.10);
                score.put(at + beat + 0.05 * k as f32, &string, 0.42 * gain, 0.35);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn match_tunes_fit_on_top_of_each_other() {
        let frames = |tune: Tune| tune.sample().frames();
        assert_eq!(frames(Tune::WreckCalm), frames(Tune::WreckHot));
        assert_eq!(frames(Tune::WreckCalm), frames(Tune::LastMinute));
    }

    #[test]
    fn lines_fill_their_bars() {
        for (tune, bpm) in [
            (Tune::Menu, 112.0),
            (Tune::Garage, 92.0),
            (Tune::RaceHot, 132.0),
        ] {
            let expected = tune.bars() as f32 * 240.0 / bpm;
            assert!(
                (tune.sample().seconds() - expected).abs() < 0.01,
                "{tune:?}"
            );
        }
    }

    #[test]
    fn a_tune_has_no_seam() {
        // The other ways to play share the tune of the first one.
        use Tune::{Garage, LastMinute, Menu, WreckCalm, WreckHot};
        for tune in [Menu, Garage, WreckCalm, WreckHot, LastMinute] {
            let sample = tune.sample();
            let left: Vec<f32> = sample.data.chunks(2).map(|f| f32::from(f[0])).collect();
            let steps: Vec<f32> = left.windows(2).map(|w| (w[1] - w[0]).abs()).collect();
            let largest = steps.iter().fold(0.0f32, |m, x| m.max(*x));
            let seam = (left[0] - left[left.len() - 1]).abs();
            assert!(seam <= largest, "{tune:?}: {seam} against {largest}");
            assert!(sample.data.iter().any(|x| x.abs() > 20_000));
        }
    }

    #[test]
    fn garage_class_tunes_have_distinct_names_and_synthetic_fallback() {
        let garage_tunes = [
            Tune::GarageBuggy,
            Tune::GarageMuscle,
            Tune::GarageCrawler,
            Tune::GarageBigRig,
            Tune::GarageTank,
            Tune::GarageLoader,
        ];
        let mut names = std::collections::HashSet::new();
        for tune in Tune::ALL {
            assert!(
                names.insert(tune.name()),
                "duplicate tune name {}",
                tune.name()
            );
        }
        let base_frames = Tune::Garage.sample().frames();
        for tune in garage_tunes {
            assert_eq!(tune.level(), -20.0);
            assert_eq!(tune.bars(), 8);
            assert_eq!(tune.sample().frames(), base_frames);
        }
    }
}
