//! Randomise: a paint job somebody could have meant.

use super::colors::{FINISHES, PALETTE, contrast};
use bevy::prelude::*;
use core_sim::loadout::{Decal, DecalArt, DecalFace, PaintJob, StripePattern};
use core_sim::prelude::Shell;

/// Two colours next to each other must differ at least this much.
const APART: f32 = 0.24;
/// The usual colour of a number plate.
const PLATE: [u8; 3] = [245, 243, 236];

/// Small repeatable random numbers.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 16
    }

    pub fn below(&mut self, count: usize) -> usize {
        (self.next() % count.max(1) as u64) as usize
    }

    fn between(&mut self, low: u8, high: u8) -> u8 {
        low + self.below(usize::from(high - low) + 1) as u8
    }

    /// Around a middle, no further away than `by`.
    fn near(&mut self, middle: u8, by: u8) -> u8 {
        self.between(middle.saturating_sub(by), middle.saturating_add(by))
    }

    fn pick<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }

    /// A pot that stands out from all of `beside`.
    fn color(&mut self, beside: &[[u8; 3]]) -> [u8; 3] {
        let far: Vec<[u8; 3]> = PALETTE
            .iter()
            .map(|p| p.0)
            .filter(|c| beside.iter().all(|b| contrast(*c, *b) > APART))
            .collect();
        if far.is_empty() {
            PLATE
        } else {
            self.pick(&far)
        }
    }
}

/// A new paint job. Everything about it is random, but it always looks deliberate: colours that
/// stand apart, a finish that exists, stickers in places where people put them.
pub fn paint_job(seed: u64, shell: Shell) -> PaintJob {
    let mut dice = Dice::new(seed);
    let base = dice.color(&[]);
    let accent = dice.color(&[base]);
    let mut paint = PaintJob {
        base,
        accent,
        stripes: dice.pick(&StripePattern::ALL),
        number: dice.between(1, 99),
        decals: [Decal::default(); 4],
        ..default()
    };
    // Barn finds are rare.
    let finish = if dice.below(9) == 0 { 4 } else { dice.below(4) };
    FINISHES[finish].apply(&mut paint);
    let bright = dice.color(&[base, accent]);
    let mut slot = 0;
    let mut stick = |decal: Decal| {
        if let Some(place) = paint.decals.get_mut(slot) {
            *place = decal;
            slot += 1;
        }
    };
    let (u, v, size) = Decal::side_spot(shell);
    // Art 0 is nothing and 1 the number.
    let motif = DecalArt::ALL[2 + dice.below(DecalArt::ALL.len() - 2)];
    if dice.below(3) > 0 {
        stick(Decal {
            art: DecalArt::Roundel,
            face: DecalFace::Sides,
            u: dice.near(u, size / 6),
            v: dice.near(v, size / 10),
            size: dice.near(size, size / 7),
            turn: 0,
            color: if contrast(PLATE, base) > APART {
                dice.pick(&[PLATE, bright])
            } else {
                bright
            },
        });
    } else {
        stick(Decal {
            art: motif,
            face: DecalFace::Sides,
            u: dice.near(u, size / 4),
            v: dice.near(v, size / 8),
            size: dice.near(size, size / 4),
            turn: dice.pick(&[0, 0, 10, 246]),
            color: bright,
        });
    }
    if dice.below(2) == 0 {
        // On the bonnet if a picture fits there, or else on the deck at the back.
        let bonnet = PaintJob::factory(shell)
            .decals
            .into_iter()
            .find(|d| d.art != DecalArt::None && d.face == DecalFace::Top);
        let (v, size) = match bonnet {
            Some(spot) => (spot.v, dice.near(spot.size, spot.size / 8)),
            None => (dice.between(52, 80), dice.between(120, 190)),
        };
        stick(Decal {
            art: motif,
            face: DecalFace::Top,
            u: 128,
            v,
            size,
            turn: 0,
            color: bright,
        });
    }
    if dice.below(3) == 0 {
        stick(Decal {
            art: dice.pick(&[DecalArt::Star, DecalArt::Bolt, DecalArt::Crown]),
            face: DecalFace::Rear,
            u: 128,
            v: 110,
            size: 90,
            turn: 0,
            color: bright,
        });
    }
    paint
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn random_paint_is_readable_and_never_the_same() {
        let mut seen = HashSet::new();
        for seed in 0..500 {
            let shell = Shell::ALL[seed as usize % Shell::ALL.len()];
            let paint = paint_job(seed, shell);
            assert!(contrast(paint.base, paint.accent) > APART * 0.99, "{seed}");
            assert!((1..=99).contains(&paint.number));
            for decal in paint.decals.iter().filter(|d| d.art != DecalArt::None) {
                let under = contrast(decal.color, paint.base);
                assert!(under > 0.04, "{seed}: {decal:?} on {:?}", paint.base);
            }
            seen.insert(paint);
        }
        assert!(seen.len() > 490, "{}", seen.len());
    }

    #[test]
    fn every_pattern_and_finish_turns_up() {
        let jobs: Vec<PaintJob> = (0..400)
            .map(|seed| paint_job(seed, Shell::Zipline))
            .collect();
        for pattern in StripePattern::ALL {
            assert!(jobs.iter().any(|j| j.stripes == pattern), "{pattern:?}");
        }
        assert!(jobs.iter().any(|j| j.weathering > 200));
        assert!(jobs.iter().any(|j| j.flake > 200));
    }
}
