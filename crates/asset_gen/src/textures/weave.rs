//! Woven cloth, thread by thread: warp threads along V and weft threads along U that pass over and
//! under each other.

use super::noise::{gradient, hash2, mix, smooth, split, unit, wrap};
use super::recipe::Ctx;

/// The threads of one direction.
#[derive(Clone, Copy, Debug)]
pub struct Thread {
    /// Distance between neighbours in centimetres.
    pub pitch: f32,
    /// Half thickness as a share of the pitch: 0.5 is packed tightly.
    pub thick: f32,
    /// How much single threads differ in thickness and place, 0 to 1.
    pub uneven: f32,
}

/// Which threads lie on top where.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pattern {
    /// Over one, under one.
    Plain,
    /// Warp over three, under one, one further with every row: the diagonal lines of denim.
    Twill,
}

impl Pattern {
    /// After how many threads it repeats.
    const fn repeat(self) -> u32 {
        match self {
            Self::Plain => 2,
            Self::Twill => 4,
        }
    }

    /// Whether the warp thread `i` lies over the weft thread `j`.
    fn warp_on_top(self, i: i32, j: i32) -> bool {
        match self {
            Self::Plain => (i + j).rem_euclid(2) == 0,
            Self::Twill => (i + j).rem_euclid(4) != 0,
        }
    }
}

/// A piece of cloth that tiles.
#[derive(Clone, Copy, Debug)]
pub struct Weave {
    pub pattern: Pattern,
    counts: [u32; 2],
    /// Pitch, half thickness (both in centimetres) and unevenness of warp and weft.
    pitch: [f32; 2],
    radius: [f32; 2],
    uneven: [f32; 2],
    /// Turns of the twisted yarn over the whole tile.
    turns: [u32; 2],
    seed: u32,
}

/// The thread on top at one point.
#[derive(Clone, Copy, Debug)]
pub struct Strand {
    /// Height of its surface in centimetres above the middle of the cloth.
    pub height: f32,
    pub warp: bool,
    /// A number for this thread that stays the same along it.
    pub id: u32,
    /// Position across the thread, -1 to 1.
    pub across: f32,
    /// Twisted fibres on its surface, about -1 to 1.
    pub fibre: f32,
    /// 0 to 1: how far the thread has come up at this point.
    pub up: f32,
    /// Thicker and thinner places along the thread, about -1 to 1.
    pub slub: f32,
}

impl Weave {
    pub fn new(ctx: &Ctx, pattern: Pattern, warp: Thread, weft: Thread) -> Self {
        let count = |t: Thread| {
            // A whole number of repeats of the pattern fits on the tile.
            let r = pattern.repeat();
            ((ctx.tile / t.pitch / r as f32).round() as u32).max(1) * r
        };
        let counts = [count(warp), count(weft)];
        let pitch = counts.map(|c| ctx.tile / c as f32);
        let radius = [warp.thick * pitch[0], weft.thick * pitch[1]];
        Self {
            pattern,
            counts,
            pitch,
            radius,
            turns: radius.map(|r| (ctx.tile / (2.6 * r)).round().max(1.0) as u32),
            uneven: [warp.uneven, weft.uneven],
            seed: ctx.salt(),
        }
    }

    /// One direction of threads at a point. `x` runs across them, `y` along them; `k` 0 is the warp.
    fn thread(&self, k: usize, x: f32, y: f32) -> Option<Strand> {
        let (n, crossings) = (self.counts[k], self.counts[1 - k]);
        let (i, within) = split(x / self.pitch[k]);
        let line = wrap(i, n);
        let id = hash2(line, k as i32, self.seed);
        // Position along the thread, counted in threads of the other direction.
        let t = y / self.pitch[1 - k];
        // Every thread has thick and thin places and wanders a little.
        let long = (crossings / 14).max(1);
        let slub = gradient(
            t * long as f32 / crossings as f32,
            line as f32 + 0.5,
            long,
            n,
            self.seed ^ 0x51 ^ k as u32,
        );
        let own = unit(id) - 0.5;
        let thick = 1.0 + self.uneven[k] * (0.7 * slub + 0.35 * own);
        let wander = self.uneven[k] * 0.22 * (unit(id.rotate_left(9)) - 0.5 + 0.8 * slub);
        let radius = self.radius[k] * thick;
        let offset = (within - 0.5 - wander) * self.pitch[k];
        let across = offset / radius;
        if across.abs() >= 1.0 {
            return None;
        }
        // Up where it lies on top, down where it passes below, a bend in between.
        let (j, bend) = split(t - 0.5);
        let on_top = |j: i32| {
            let warp_up = if k == 0 {
                self.pattern.warp_on_top(i, j)
            } else {
                self.pattern.warp_on_top(j, i)
            };
            f32::from(u8::from(warp_up == (k == 0)))
        };
        let up = mix(on_top(j), on_top(j + 1), smooth(0.12, 0.88, bend));
        let crimp = 0.42 * (self.radius[0] + self.radius[1]);
        let height = (up * 2.0 - 1.0) * crimp + radius * (1.0 - across * across).sqrt();
        // The yarn is twisted, so its fibres cross it at a slant.
        let turns = self.turns[k];
        let tile = self.pitch[k] * n as f32;
        let slant = y * turns as f32 / tile + across.asin() * if k == 0 { 1.1 } else { -1.1 };
        let fibre = 0.7 * gradient(slant, 8.5 + across * 0.8, turns, 64, id)
            + 0.4 * gradient(slant * 3.0, 8.5 + across * 1.6, 3 * turns, 64, id ^ 1);
        Some(Strand {
            height,
            warp: k == 0,
            id,
            across,
            fibre,
            up,
            slub,
        })
    }

    /// What is on top at a point, or `None` in the small holes between the threads.
    pub fn at(&self, u: f32, v: f32) -> Option<Strand> {
        match (self.thread(0, u, v), self.thread(1, v, u)) {
            (Some(a), Some(b)) => Some(if a.height >= b.height { a } else { b }),
            (a, b) => a.or(b),
        }
    }

    /// Distances after which the cloth repeats: from thread to thread, and from pattern to pattern.
    /// They go into [`Maps::threads`](super::maps::Maps::threads).
    pub fn periods(&self) -> Vec<f32> {
        let thread = 0.5 * (self.pitch[0] + self.pitch[1]);
        vec![thread, thread * self.pattern.repeat() as f32]
    }

    /// Height of the holes: the lowest place of the cloth.
    pub fn floor(&self) -> f32 {
        -0.6 * (self.radius[0] + self.radius[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceKind;

    fn cloth(pattern: Pattern) -> (Ctx, Weave) {
        let ctx = Ctx::new(SurfaceKind::Denim, 256, 0);
        let thread = Thread {
            pitch: 0.05,
            thick: 0.48,
            uneven: 0.2,
        };
        (ctx, Weave::new(&ctx, pattern, thread, thread))
    }

    #[test]
    fn plain_weave_shows_both_threads_equally_and_twill_mostly_the_warp() {
        for (pattern, low, high) in [(Pattern::Plain, 0.42, 0.58), (Pattern::Twill, 0.65, 0.9)] {
            let (ctx, w) = cloth(pattern);
            let warp = (0..10_000)
                .filter_map(|i| w.at((i % 100) as f32 * 0.0137, (i / 100) as f32 * 0.0173))
                .filter(|s| s.warp)
                .count() as f32
                / 10_000.0;
            assert!(warp > low && warp < high, "{pattern:?} {warp}");
            assert_eq!(w.counts[0] % pattern.repeat(), 0);
            assert!(ctx.tile > 0.0);
        }
    }

    #[test]
    fn cloth_tiles() {
        let (ctx, w) = cloth(Pattern::Twill);
        for i in 0..500 {
            let (u, v) = (i as f32 * 0.0137 + 0.003, i as f32 * 0.0211 + 0.004);
            let h = |u, v| w.at(u, v).map_or(w.floor(), |s| s.height);
            assert!((h(u, v) - h(u + ctx.tile, v)).abs() < 2e-3, "{u} {v}");
            assert!((h(u, v) - h(u, v + ctx.tile)).abs() < 2e-3, "{u} {v}");
        }
    }
}
