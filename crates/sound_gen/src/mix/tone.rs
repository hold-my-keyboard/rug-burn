//! Who sits where on the desk: how loud every group is, and what it leaves to the others.
//!
//! Motors, blasts and guitars all want the range between 200 and 3,000 Hz. What one of them gives up
//! there, the others need not shout over. The numbers were chosen by comparing whole fights through
//! different desks, see `docs/notes/audio.md`.

use super::proto::Group;
use super::{BLOCK, Stereo};
use crate::dsp::db;
use crate::dsp::live::Svf;

/// One move of the equalizer.
#[derive(Clone, Copy, Debug)]
enum Move {
    /// Nothing below so many Hz.
    From(f32),
    /// Around so many Hz, dB, and how narrow.
    At(f32, f32, f32),
    /// Everything above so many Hz, dB.
    Above(f32, f32),
}
use Move::{Above, At, From};

/// The most moves of one group.
const MOVES: usize = 4;

struct Place {
    level: f32,
    moves: &'static [Move],
}

/// Loudness in dB and tone of a group.
const fn place(group: Group) -> Place {
    let (level, moves): (f32, &'static [Move]) = match group {
        // A motor honks around 950 Hz. Its body lies at 150.
        Group::Own => (
            1.0,
            &[
                From(85.0),
                At(150.0, 2.5, 0.9),
                At(330.0, -2.0, 1.0),
                At(950.0, -4.0, 0.8),
            ],
        ),
        Group::Mine => (
            4.25,
            &[
                At(140.0, 1.5, 0.9),
                At(270.0, -3.5, 0.8),
                At(3300.0, 2.5, 0.8),
            ],
        ),
        // Eleven of them at once: no bass, or it is one long rumble.
        Group::Cars => (
            9.5,
            &[From(170.0), At(390.0, -4.0, 0.8), At(2800.0, -2.0, 0.8)],
        ),
        Group::Sfx => (
            0.75,
            &[
                At(65.0, 2.0, 0.8),
                At(260.0, -4.5, 0.8),
                At(3200.0, -1.0, 0.8),
            ],
        ),
        // The top of the cymbals is what tires the ear in the tenth match.
        Group::Music => (4.5, &[At(300.0, -1.5, 0.8), Above(7500.0, -2.5)]),
        // Wrenches and clicks come with every key that is pressed. Without the sharp end they do not wear out.
        Group::Ui => (0.0, &[Above(5000.0, -4.0)]),
        Group::Ambience | Group::Announcer => (0.0, &[]),
    };
    Place { level, moves }
}

#[derive(Clone, Copy, Default)]
struct Band {
    filter: Svf,
    gain: f32,
}

/// The equalizers of all groups.
pub struct Desk {
    levels: [f32; Group::COUNT],
    bands: [[[Band; MOVES]; 2]; Group::COUNT],
    moves: [&'static [Move]; Group::COUNT],
}

impl Desk {
    pub fn new(rate: f32) -> Self {
        let mut desk = Self {
            levels: [1.0; Group::COUNT],
            bands: [[[Band::default(); MOVES]; 2]; Group::COUNT],
            moves: [&[]; Group::COUNT],
        };
        // Filters think in samples of 48,000 Hz.
        let hz = |hz: f32| hz * 48_000.0 / rate;
        for group in Group::ALL {
            let place = place(group);
            let seat = group as usize;
            desk.levels[seat] = db(place.level);
            desk.moves[seat] = place.moves;
            for (i, step) in place.moves.iter().enumerate() {
                let band = match *step {
                    From(low) => Band {
                        filter: Svf::new(hz(low), std::f32::consts::FRAC_1_SQRT_2),
                        gain: 1.0,
                    },
                    // Wider for a lift than for a cut, so that one undoes the other.
                    At(centre, level, narrow) => Band {
                        filter: Svf::new(hz(centre), narrow * db(0.5 * level)),
                        gain: db(level),
                    },
                    Above(corner, level) => Band {
                        filter: Svf::new(
                            hz(corner) * db(0.25 * level),
                            std::f32::consts::FRAC_1_SQRT_2,
                        ),
                        gain: db(0.5 * level),
                    },
                };
                desk.bands[seat][0][i] = band;
                desk.bands[seat][1][i] = band;
            }
        }
        desk
    }

    /// How much louder a group is on this desk, as a factor.
    pub fn level(&self, group: usize) -> f32 {
        self.levels[group]
    }

    /// Shapes a block of `n` samples of one group.
    pub fn shape(&mut self, group: usize, bus: &mut Stereo, n: usize) {
        debug_assert!(n <= BLOCK);
        for (side, bands) in bus.iter_mut().zip(&mut self.bands[group]) {
            for (step, band) in self.moves[group].iter().zip(bands) {
                let gain = band.gain;
                let filter = &mut band.filter;
                match step {
                    From(_) => side[..n].iter_mut().for_each(|x| *x = filter.high(*x)),
                    At(..) => side[..n]
                        .iter_mut()
                        .for_each(|x| *x = filter.bell(*x, gain)),
                    Above(..) => side[..n].iter_mut().for_each(|x| {
                        let (low, band, _) = filter.split(*x);
                        let all = gain * gain;
                        *x = all * *x + gain * (1.0 - gain) * band + (1.0 - all) * low;
                    }),
                }
                filter.settle();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Loudness in dB of a tone after the desk, against before.
    fn change(group: Group, hz: f32) -> f32 {
        let mut desk = Desk::new(48_000.0);
        let (mut before, mut after) = (0.0, 0.0);
        for block in 0..600 {
            let mut bus: Stereo = [[0.0; BLOCK]; 2];
            for (i, x) in bus[0].iter_mut().enumerate() {
                let turns = (block * BLOCK + i) as f32 * hz / 48_000.0;
                *x = (turns.fract() * std::f32::consts::TAU).sin();
            }
            let dry = bus;
            desk.shape(group as usize, &mut bus, BLOCK);
            if block >= 300 {
                before += dry[0].iter().map(|x| x * x).sum::<f32>();
                after += bus[0].iter().map(|x| x * x).sum::<f32>();
            }
            assert!(bus[1].iter().all(|x| *x == 0.0));
        }
        10.0 * (after / before).log10()
    }

    #[test]
    fn every_move_does_what_it_says() {
        for group in Group::ALL {
            for step in place(group).moves {
                match *step {
                    From(low) => {
                        assert!(change(group, 0.25 * low) < -20.0, "{group:?} {step:?}");
                    }
                    // Its neighbours reach a little into it.
                    At(centre, level, _) => {
                        let got = change(group, centre);
                        assert!((got - level).abs() < 1.6, "{group:?} {step:?} {got}");
                    }
                    Above(corner, level) => {
                        let got = change(group, (2.6 * corner).min(18_000.0));
                        assert!((got - level).abs() < 1.0, "{group:?} {step:?} {got}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_announcer_is_left_alone() {
        for hz in [150.0, 1000.0, 6000.0] {
            assert!(change(Group::Announcer, hz).abs() < 0.01);
        }
    }
}
