//! Wood as it grows: logs with rings around a wandering pith, cut lengthwise.
//!
//! The grain runs along `y`. A sheet of wood is a flat cut through one or more logs lying side by side
//! at some depth under the cut. Above a pith the cut runs along the rings and shows the arches of
//! flat-sawn boards; between two of them it crosses the rings and shows straight lines and, in oak, the
//! bright flecks of the wood rays. Everything repeats in both directions, so a board cut out of a sheet
//! at any place looks like a board.

use super::color::{mul, scale, warm};
use super::noise::{Rng, cells, gradient, hash2, mix, mix3, rnd2, sat, smooth, split, unit, wrap};
use std::f32::consts::TAU;

/// What makes oak oak and pine pine. Sizes in centimetres, colours linear.
#[derive(Clone, Copy, Debug)]
pub struct Species {
    /// Mean width of a year ring.
    pub ring: f32,
    pub light: [f32; 3],
    pub dark: [f32; 3],
    pub profile: Profile,
    /// How different the dark part of a ring is from the light one.
    pub contrast: f32,
    /// Width and length of the open pores, share of cells with one in early and in late wood.
    pub pore: [f32; 2],
    pub pore_share: [f32; 2],
    pub pore_color: [f32; 3],
    /// Fine dark dashes where the wood rays end on a flat-sawn face.
    pub rays: f32,
    /// Bright flecks where the cut runs along the wood rays.
    pub fleck: f32,
    /// Slow darker streaks along the grain.
    pub streaks: f32,
    /// How ragged the edges of the rings are, in rings.
    pub feather: f32,
}

/// Where in the ring the wood is dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    /// Big pores in spring, dense and even in summer: oak, ash.
    RingPorous,
    /// Slowly darker over the year, then a sharp step back: walnut.
    Gradual,
    /// Pale spring wood with a hard dark line of summer wood: pine, spruce.
    Softwood,
}

impl Profile {
    /// Darkness at a position in the ring, 0 to 1, for a cut with ring lines `soft` rings blurred.
    fn dark(self, f: f32, soft: f32) -> f32 {
        let end = 1.0 - smooth(1.0 - 0.05 - soft, 1.0, f);
        match self {
            Self::RingPorous => 0.85 * (1.0 - smooth(0.08, 0.5, f)) + 0.22 * smooth(0.55, 1.0, f),
            Self::Gradual => (0.1 + 0.9 * smooth(0.15, 0.97, f)) * end,
            Self::Softwood => smooth(0.4, 0.93, f).powi(2) * end,
        }
    }
}

/// A branch that grew through the board.
#[derive(Clone, Copy, Debug)]
pub struct Knot {
    pub at: [f32; 2],
    pub radius: f32,
}

/// The middle of a log.
#[derive(Clone, Copy, Debug)]
pub struct Pith {
    /// Position across the grain.
    pub at: f32,
    /// How far it lies under the cut.
    pub depth: f32,
    /// How much deeper it lies per centimetre along the grain. Makes the arches point one way. Only for
    /// boards that end before the pattern repeats.
    pub taper: f32,
    /// How far it rises and falls once per repeat, and where. Makes arches in sheets that repeat.
    pub sway: f32,
    pub phase: f32,
}

/// A cut through wood, as wide and long as it takes to repeat.
#[derive(Clone, Debug)]
pub struct Sheet {
    pub seed: u32,
    /// The pattern repeats after this many centimetres across and along the grain.
    pub repeat: [f32; 2],
    pub piths: Vec<Pith>,
    /// Lighter or darker than the others, and warmer or cooler.
    pub tone: f32,
    pub warmth: f32,
    pub knots: Vec<Knot>,
}

/// What the cut shows at one point.
#[derive(Clone, Copy, Debug)]
pub struct Grain {
    pub color: [f32; 3],
    /// 0 to 1 inside an open pore.
    pub pore: f32,
    /// 0 to 1 on a bright ray fleck.
    pub fleck: f32,
    /// Darkness of the ring at this point.
    pub late: f32,
    /// 0 to 1 inside a knot.
    pub knot: f32,
    /// Fine unevenness of the fibres, about -1 to 1.
    pub fibre: f32,
}

/// Short dashes along the grain: open pores and the ends of wood rays.
struct Dashes {
    /// Size of the cells they are scattered over, about, across and along the grain.
    cell: [f32; 2],
    width: f32,
    /// Share of the cells that have one.
    share: f32,
    seed: u32,
}

impl Dashes {
    /// How much of a dash covers the point.
    fn at(&self, x: f32, y: f32, repeat: [f32; 2]) -> f32 {
        // Whole cells only, or the pattern would jump where it repeats.
        let columns = cells(repeat[0], self.cell[0]);
        let rows = cells(repeat[1], self.cell[1]);
        let cell = repeat[0] / columns as f32;
        let gx = x / cell;
        let column = split(gx).0;
        let mut best = 0.0f32;
        for i in column - 1..=column + 1 {
            let c = wrap(i, columns);
            // Every column is shifted, so the dashes do not line up in rows.
            let gy = (y / repeat[1] + rnd2(c, 7, self.seed)) * rows as f32;
            let row = split(gy).0;
            for j in row - 1..=row + 1 {
                let h = hash2(c, wrap(j, rows), self.seed);
                if unit(h) >= self.share {
                    continue;
                }
                let k = unit(h.wrapping_mul(0x9e37_79b1));
                let m = unit(h.wrapping_mul(0x85eb_ca77));
                let centre_x = i as f32 + 0.2 + 0.6 * k;
                let centre_y = j as f32 + 0.2 + 0.6 * m;
                // Many short ones, few long ones.
                let l = unit(h.wrapping_mul(0xc2b2_ae3d));
                let half_length = 0.1 + 0.55 * l * l;
                let half_width = self.width * (0.3 + 0.35 * m);
                // A little sideways drift along the dash.
                let dy = (gy - centre_y) / half_length;
                if dy.abs() >= 1.0 {
                    continue;
                }
                let dx = (gx - centre_x) * cell + dy * (k - 0.5) * 0.4 * self.width;
                let taper = (1.0 - dy * dy).sqrt();
                let across = 1.0 - (dx.abs() / (half_width * (0.35 + 0.65 * taper))).powi(2);
                if across > 0.0 {
                    let strength = across.min(1.0) * (0.4 + 0.6 * k);
                    best = best.max(strength * smooth(0.0, 0.35, taper));
                }
            }
        }
        best
    }
}

/// Distance to the nearest repeat of the origin of a pattern that repeats after `length`.
#[inline]
fn nearest_repeat(d: f32, length: f32) -> f32 {
    d - split(d / length + 0.5).0 as f32 * length
}

/// The smaller of two distances, rounded off where they meet. Two logs side by side would meet in a
/// hard line otherwise.
fn soft_min(a: f32, b: f32, width: f32) -> f32 {
    let h = (0.5 + 0.5 * (b - a) / width).clamp(0.0, 1.0);
    mix(b, a, h) - width * h * (1.0 - h)
}

impl Sheet {
    /// One board of its own, `width` wide, that ends before the pattern repeats.
    pub fn board(rng: &mut Rng, width: f32, repeat: f32) -> Self {
        // Most boards are flat-sawn and show arches, some are cut to the side of the pith.
        let sideways = if rng.chance(0.62) {
            rng.range(-0.35, 0.35) * width
        } else {
            rng.range(0.7, 2.6) * width * if rng.chance(0.5) { 1.0 } else { -1.0 }
        };
        let taper = rng.range(0.014, 0.05) * if rng.chance(0.5) { 1.0 } else { -1.0 };
        Self {
            seed: rng.next_u32(),
            repeat: [repeat; 2],
            piths: vec![Pith {
                at: sideways,
                depth: rng.range(2.2, 8.0),
                taper,
                sway: 0.0,
                phase: 0.0,
            }],
            tone: rng.gauss(),
            warmth: rng.gauss(),
            knots: Vec::new(),
        }
    }

    /// An endless sheet without joints. Logs lie `spacing` apart, more or less.
    pub fn endless(rng: &mut Rng, spacing: f32, repeat: f32) -> Self {
        let count = cells(repeat, spacing) as usize;
        let step = repeat / count as f32;
        // Steps of the golden ratio: neighbours never have their arches side by side.
        let first = rng.unit();
        let piths = (0..count)
            .map(|i| Pith {
                at: (i as f32 + 0.5 + rng.range(-0.3, 0.3)) * step,
                depth: rng.range(2.4, 7.5),
                taper: 0.0,
                sway: rng.range(0.9, 2.1),
                phase: (first + i as f32 * 0.618).fract() * TAU,
            })
            .collect();
        Self {
            seed: rng.next_u32(),
            repeat: [repeat; 2],
            piths,
            tone: 0.0,
            warmth: 0.0,
            knots: Vec::new(),
        }
    }

    /// Distance across the grain from `x` to the nearest repeat of `at`.
    fn across(&self, x: f32, at: f32) -> f32 {
        nearest_repeat(x - at, self.repeat[0])
    }

    /// The wood at `x` across the grain and `y` along it.
    pub fn grain(&self, wood: &Species, x: f32, y: f32) -> Grain {
        let seed = self.seed;
        let [wide, long] = self.repeat;
        // Noise with features of the given size across and along the grain.
        let noise = |x: f32, y: f32, across: f32, along: f32, salt: u32| {
            let (cx, cy) = (cells(wide, across), cells(long, along));
            gradient(
                x * cx as f32 / wide,
                y * cy as f32 / long,
                cx,
                cy,
                seed ^ salt,
            )
        };

        let mut flow = x;
        let mut knot = KnotShade::default();
        for (i, k) in self.knots.iter().enumerate() {
            let dx = self.across(x, k.at[0]);
            let dy = nearest_repeat(y - k.at[1], long);
            let r = k.radius;
            if dy.abs() > 9.0 * r || dx.abs() > 9.0 * r {
                continue;
            }
            // The fibres flow around the knot.
            let near = (-(dy / (2.6 * r)).powi(2)).exp() * (-dx.abs() / (2.4 * r)).exp();
            flow -= dx / (dx * dx + 0.2 * r * r).sqrt() * r * 1.25 * near;
            knot.add(wood, seed ^ i as u32, dx, dy, r);
        }

        // The trunk is not straight: the whole pattern wanders sideways and in depth.
        let wave = 0.75 * noise(flow, y, 5.0, 38.0, 1)
            + 0.2 * noise(flow, y, 1.9, 15.0, 2)
            + 0.045 * noise(flow, y, 0.5, 6.0, 14);
        let fibre_x = flow + wave + 0.7 * noise(x, y, 19.0, 45.0, 3);
        let deeper = 0.45 * noise(x, y, 19.0, 31.0, 4) + 0.1 * noise(x, y, 9.0, 11.0, 5);
        let turn = y / long * TAU;
        let (mut radius, mut side) = (f32::MAX, 0.0f32);
        for p in &self.piths {
            let dx = self.across(fibre_x, p.at);
            let depth = p.depth + p.taper * y + p.sway * (turn + p.phase).cos() + deeper;
            let r = (dx * dx + depth * depth).sqrt();
            if r < radius {
                side = dx.abs() / r;
            }
            radius = if radius == f32::MAX {
                r
            } else {
                soft_min(radius, r, 1.4)
            };
        }

        // Rings of uneven width, from cold and warm years. Their edges are ragged, because every
        // fibre grew a little differently; a flat cut stretches that into long feathers.
        let feather =
            0.62 * noise(fibre_x, y, 0.05, 1.3, 15) + 0.66 * noise(fibre_x, y, 0.13, 4.2, 16);
        let t = radius / wood.ring;
        let t = t
            + 0.55 * gradient(t * 0.23, 0.5, 4096, 1, seed ^ 6)
            + 0.16 * gradient(t * 0.9, 0.5, 4096, 1, seed ^ 7)
            + wood.feather * feather;
        let (year, f) = split(t);
        let strength = 0.6 + 0.4 * rnd2(year, 1, seed);
        let late = wood.profile.dark(f, 0.02) * strength;

        // 1 where the cut runs across the rings (and so along the rays).
        let quarter = smooth(0.72, 0.98, side);

        let spring = 1.0 - smooth(0.2, 0.5, f);
        let share = mix(wood.pore_share[1], wood.pore_share[0], spring);
        let [pore_width, pore_length] = wood.pore;
        let big = Dashes {
            cell: [pore_width * 1.7, pore_length],
            width: pore_width,
            share,
            seed: seed ^ 8,
        };
        // Between the big ones lie finer and shorter ones.
        let small = Dashes {
            cell: [pore_width * 1.3, pore_length * 0.38],
            width: pore_width * 0.62,
            share: share * 0.75,
            seed: seed ^ 17,
        };
        let pore = big
            .at(fibre_x, y, self.repeat)
            .max(0.75 * small.at(fibre_x, y, self.repeat));

        let ray = if wood.rays > 0.0 && quarter < 1.0 {
            let ends = Dashes {
                cell: [0.11, 1.5],
                width: 0.028,
                share: 0.5,
                seed: seed ^ 9,
            };
            ends.at(fibre_x, y, self.repeat) * (1.0 - quarter)
        } else {
            0.0
        };
        let fleck = if wood.fleck > 0.0 && quarter > 0.0 {
            // They lie at a slant that changes slowly along the board.
            let slant = 1.0 * noise(x, y, 19.0, 9.0, 19);
            let ribbon = noise(fibre_x + slant, y, 0.42, 1.7, 10);
            smooth(0.3, 0.44, ribbon) * quarter * wood.fleck
        } else {
            0.0
        };

        let fibre =
            0.68 * noise(fibre_x, y, 0.028, 2.2, 11) + 0.45 * noise(fibre_x, y, 0.09, 7.0, 12);
        let streak = 0.7 * noise(fibre_x, y, 1.6, 48.0, 13) + 0.6 * noise(x, y, 11.0, 48.0, 20);
        let blotch = noise(fibre_x, y, 1.3, 8.0, 18);

        let mut color = mix3(wood.light, wood.dark, sat(late * wood.contrast));
        color = warm(color, 0.5 * self.warmth + 0.8 * streak);
        color = scale(
            color,
            (1.0 + 0.11 * self.tone)
                * (1.0 + 0.09 * fibre)
                * (1.0 + wood.streaks * streak + 0.07 * blotch)
                * (1.0 - wood.rays * ray)
                * (1.0 + 0.16 * fleck),
        );
        color = mix3(color, wood.pore_color, 0.8 * pore);
        color = scale(color, 1.0 - 0.28 * knot.halo);
        color = mix3(color, knot.color, knot.amount);
        Grain {
            color: color.map(|c| c.clamp(0.003, 0.95)),
            pore: pore * (1.0 - knot.amount),
            fleck,
            late,
            knot: knot.amount,
            fibre,
        }
    }
}

/// How knots colour a point.
#[derive(Default)]
struct KnotShade {
    /// 0 to 1 inside.
    amount: f32,
    /// 0 to 1 in the denser wood around it.
    halo: f32,
    color: [f32; 3],
}

impl KnotShade {
    fn add(&mut self, wood: &Species, seed: u32, dx: f32, dy: f32, r: f32) {
        let ragged = 0.16 * gradient(dx / r * 1.7, dy / r * 1.7, 64, 64, seed)
            + 0.05 * gradient(dx / r * 6.0, dy / r * 6.0, 64, 64, seed ^ 1);
        let d = (dx * dx + 0.5 * dy * dy).sqrt() / r + ragged;
        self.halo = self.halo.max(smooth(2.6, 0.95, d));
        if d >= 1.15 {
            return;
        }
        // A thin branch of its own: narrow rings, reddish and full of resin toward the middle.
        let ring = (d * r / 0.07 + 2.0 * ragged).fract();
        let around = dx.atan2(dy);
        let sector = 0.5 + 0.5 * gradient(around * 1.3 + 9.0, 0.5, 64, 1, seed ^ 2);
        // Bark grew in on part of the edge only.
        let bark = smooth(0.8, 0.97, d) * smooth(1.12, 1.0, d) * smooth(0.45, 0.8, sector);
        let ray = (around * 3.0 + 6.0 * sector).sin().abs();
        let crack = smooth(0.05, 0.0, ray) * smooth(0.85, 0.2, d) * smooth(0.0, 0.15, d);
        let tone = (0.75 + 0.35 * smooth(0.0, 1.0, d))
            * (0.86 + 0.22 * ring)
            * (1.0 - 0.7 * bark)
            * (1.0 - 0.6 * crack);
        let amount = smooth(1.13, 0.86, d);
        if amount > self.amount {
            self.amount = amount;
            let body = mix3(wood.dark, mul(wood.dark, [0.8, 0.52, 0.36]), 0.75);
            self.color = scale(body, tone);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST: Species = Species {
        ring: 0.3,
        light: [0.6, 0.4, 0.2],
        dark: [0.3, 0.2, 0.1],
        profile: Profile::RingPorous,
        contrast: 1.0,
        pore: [0.03, 0.6],
        pore_share: [0.9, 0.1],
        pore_color: [0.05, 0.03, 0.02],
        rays: 0.2,
        fleck: 1.0,
        streaks: 0.1,
        feather: 0.1,
    };

    #[test]
    fn a_sheet_repeats_in_both_directions() {
        let mut sheet = Sheet::endless(&mut Rng::new(3), 16.0, 64.0);
        sheet.knots.push(Knot {
            at: [1.0, 1.0],
            radius: 0.6,
        });
        for i in 0..600 {
            let (x, y) = (i as f32 * 0.107, i as f32 * 0.031);
            let a = sheet.grain(&TEST, x, y);
            for (sx, sy) in [(64.0, 0.0), (0.0, 64.0)] {
                let b = sheet.grain(&TEST, x + sx, y + sy);
                let off = (a.color[0] - b.color[0]).abs();
                assert!(off < 0.03, "{off} at {x} {y}, shifted by {sx} {sy}");
            }
        }
    }

    #[test]
    fn rings_have_a_sharp_end_and_a_soft_start() {
        for p in [Profile::Gradual, Profile::Softwood] {
            assert!(p.dark(0.92, 0.02) > 0.7 && p.dark(0.999, 0.02) < 0.1);
            assert!(p.dark(0.1, 0.02) < 0.2);
        }
    }
}
