//! Twisted yarn: what the rug, the knitwear and the seams are made of.

use super::noise::{gradient, hash, unit};
use std::f32::consts::TAU;

/// How a yarn is spun.
#[derive(Clone, Copy, Debug)]
pub struct Yarn {
    /// Strands twisted around each other.
    pub plies: u32,
    /// Length of one full turn in centimetres.
    pub pitch: f32,
}

/// What lies on top at one place of a yarn.
#[derive(Clone, Copy, Debug)]
pub struct Ply {
    /// Height above the centre line, in units of the yarn's radius.
    pub height: f32,
    /// Which ply.
    pub index: u32,
    /// Position across that ply, -1 to 1.
    pub across: f32,
}

impl Yarn {
    /// The topmost ply at distance `s` along the yarn and `c` (-1 to 1) across it, or `None` where the
    /// twist leaves a notch in the outline.
    #[inline]
    pub fn at(&self, id: u32, s: f32, c: f32) -> Option<Ply> {
        // Plies as rods that touch each other and fill the outline.
        let count = self.plies as f32;
        let (orbit, size) = match self.plies {
            2 => (0.47, 0.56),
            3 => (0.5, 0.52),
            _ => (0.62, 0.42),
        };
        let phase = (s / self.pitch + unit(hash(id ^ 0x5bd1))) * TAU;
        let mut best: Option<Ply> = None;
        for index in 0..self.plies {
            let (sin, cos) = (phase + index as f32 * TAU / count).sin_cos();
            let across = (c - orbit * cos) / size;
            if across.abs() >= 1.0 {
                continue;
            }
            let height = orbit * sin + size * (1.0 - across * across).sqrt();
            if best.is_none_or(|b| height > b.height) {
                best = Some(Ply {
                    height,
                    index,
                    across,
                });
            }
        }
        best
    }

    /// Fine fibres on the surface of a ply, about -1 to 1. They run almost straight along the yarn,
    /// because it is spun one way and plied the other way.
    #[inline]
    pub fn fibres(&self, id: u32, s: f32, ply: &Ply, width: f32) -> f32 {
        let seed = hash(id.wrapping_mul(31) ^ ply.index);
        let angle = ply.across.asin();
        let twisted = angle * 3.2 + s / self.pitch * 1.4;
        0.65 * gradient(twisted * 2.2, s / (6.0 * width), 1 << 16, 1 << 16, seed)
            + 0.5 * gradient(twisted * 5.0, s / (3.5 * width), 1 << 16, 1 << 16, seed ^ 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_twist_moves_the_plies_across() {
        let yarn = Yarn {
            plies: 2,
            pitch: 1.0,
        };
        let tops: Vec<f32> = (0..20)
            .map(|i| {
                let s = i as f32 / 20.0;
                // Where across the yarn is it highest?
                (-9..=9)
                    .map(|c| c as f32 / 10.0)
                    .max_by(|a, b| {
                        let h = |c: f32| yarn.at(0, s, c).map_or(-9.0, |p| p.height);
                        h(*a).total_cmp(&h(*b))
                    })
                    .unwrap()
            })
            .collect();
        let (lo, hi) = tops
            .iter()
            .fold((9.0f32, -9.0f32), |(l, h), t| (l.min(*t), h.max(*t)));
        assert!(lo < -0.3 && hi > 0.3, "{lo} {hi}");
    }
}
