//! The patchwork quilt: printed cotton squares, sewn together and quilted by hand.
//!
//! The squares are [`PATCH`] centimetres wide with their seams exactly on multiples of that. The puffs
//! between the seams belong to the mesh; the texture adds what is smaller: seams, stitches, puckers.

use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::{all, circle, line, plate, rect};
use crate::textures::color::{hex, mul, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::motifs;
use crate::textures::noise::{Rng, gradient, mix, mix3, sat, smooth, unit};
use crate::textures::recipe::Ctx;
use crate::textures::wear;
use crate::textures::weave::{Pattern, Thread, Weave};
use rayon::prelude::*;
use std::f32::consts::TAU;

/// Edge of a square in centimetres.
pub const PATCH: f32 = 15.0;
const ROWS: usize = 4;
/// Distance of the quilting stitches from the seam.
const STITCH_INSET: f32 = 0.62;
/// One stitch and the gap after it.
const STITCH_STEP: f32 = 0.42;

const NAVY: u32 = 0x22345c;
const DENIM: u32 = 0x3c5b8e;
const SKY: u32 = 0x8fb0cf;
const CREAM: u32 = 0xeee4cd;
const MUSTARD: u32 = 0xd6a136;
const BRICK: u32 = 0xae4a34;
const TEAL: u32 = 0x3d7f83;

#[derive(Clone, Copy)]
enum Fabric {
    Dots,
    PinDots,
    Stars,
    Gingham,
    Rockets,
    Ticking,
    Plain,
    Plaid,
    Clouds,
    Chevron,
    Sprigs,
    Crosses,
    Cars,
    Cats,
}

/// No square next to one of its own kind, also not across the edge of the tile.
const LAYOUT: [[Fabric; ROWS]; ROWS] = {
    use Fabric::*;
    [
        [Dots, Rockets, Plain, Plaid],
        [Chevron, PinDots, Clouds, Stars],
        [Gingham, Sprigs, Cats, Dots],
        [Cars, Plain, Ticking, Crosses],
    ]
};

/// Calls `draw` for every point of a staggered grid that covers the square and a little more.
fn scatter(step: f32, jitter: f32, rng: &mut Rng, mut draw: impl FnMut(&mut Rng, [f32; 2])) {
    let count = (PATCH / step).ceil() as i32 + 1;
    for j in -1..=count {
        for i in -1..=count {
            let shift = if j % 2 == 0 { 0.0 } else { 0.5 };
            let x = (i as f32 + shift + jitter * (rng.unit() - 0.5)) * step;
            let y = (j as f32 + jitter * (rng.unit() - 0.5)) * step * 0.87;
            draw(rng, [x, y]);
        }
    }
}

/// Prints one square of cloth.
fn print(fabric: Fabric, density: f32, seed: u32) -> Canvas {
    let mut rng = Rng::new(seed);
    let size = [PATCH, PATCH];
    let whole = rect(0.0, 0.0, PATCH, PATCH);
    let paper = |rgb: u32| Canvas::paper(size, density, rgb);
    match fabric {
        Fabric::Dots => {
            let mut c = paper(NAVY);
            scatter(1.36, 0.0, &mut rng, |_, [x, y]| {
                c.fill(&circle(x, y, 0.3), CREAM)
            });
            c
        }
        Fabric::PinDots => {
            let mut c = paper(BRICK);
            scatter(0.62, 0.0, &mut rng, |_, [x, y]| {
                c.fill(&circle(x, y, 0.07), CREAM)
            });
            c
        }
        Fabric::Stars => {
            let mut c = paper(DENIM);
            scatter(1.75, 0.5, &mut rng, |rng, at| {
                let ink = [CREAM, CREAM, MUSTARD][rng.index(3)];
                let (turn, size) = (rng.range(0.0, 72.0), rng.range(0.24, 0.52));
                c.at(at, turn, size, |c| motifs::rounded_star(c, ink));
            });
            c
        }
        Fabric::Gingham => {
            let mut c = paper(CREAM);
            let step = 0.75;
            for i in 0..(PATCH / step / 2.0) as i32 + 1 {
                let x = i as f32 * 2.0 * step + 0.2;
                c.fill_alpha(&rect(x, 0.0, step, PATCH), DENIM, 0.55);
                c.fill_alpha(&rect(0.0, x, PATCH, step), DENIM, 0.55);
            }
            c
        }
        Fabric::Rockets => {
            let mut c = paper(SKY);
            scatter(3.7, 0.35, &mut rng, |rng, at| {
                let turn = rng.range(-40.0, 55.0);
                match rng.index(4) {
                    0 => c.at(at, 0.0, 0.8, |c| {
                        motifs::planet(c, MUSTARD, 0xb9812a, CREAM)
                    }),
                    1 => c.at(at, turn, 1.15, |c| motifs::rocket(c, CREAM, NAVY, SKY)),
                    _ => c.at(at, turn, 1.15, |c| motifs::rocket(c, CREAM, BRICK, NAVY)),
                }
            });
            scatter(1.85, 0.9, &mut rng, |rng, at| {
                let size = rng.range(0.1, 0.2);
                c.at(at, 0.0, size, |c| motifs::sparkle(c, CREAM));
            });
            c
        }
        Fabric::Ticking => {
            let mut c = paper(CREAM);
            for i in 0..(PATCH / 0.95) as i32 + 1 {
                let x = i as f32 * 0.95 + 0.3;
                c.fill(&rect(x, 0.0, 0.3, PATCH), NAVY);
                c.fill(&rect(x + 0.4, 0.0, 0.07, PATCH), NAVY);
                c.fill(&rect(x - 0.17, 0.0, 0.07, PATCH), NAVY);
            }
            c
        }
        Fabric::Plain => paper(DENIM),
        Fabric::Plaid => {
            let mut c = paper(NAVY);
            for i in 0..5 {
                let x = i as f32 * 3.6 + 0.7;
                for (offset, width, ink, alpha) in [
                    (0.0, 1.3, DENIM, 0.65),
                    (1.75, 0.28, SKY, 0.6),
                    (2.3, 0.28, SKY, 0.6),
                    (0.6, 0.1, MUSTARD, 0.85),
                ] {
                    c.fill_alpha(&rect(x + offset, 0.0, width, PATCH), ink, alpha);
                    c.fill_alpha(&rect(0.0, x + offset, PATCH, width), ink, alpha * 0.75);
                }
            }
            c
        }
        Fabric::Clouds => {
            let mut c = paper(SKY);
            scatter(3.1, 0.35, &mut rng, |rng, at| {
                let size = rng.range(0.75, 1.15);
                c.at([at[0] + 0.1, at[1] + 0.13], 0.0, size, |c| {
                    motifs::cloud(c, DENIM)
                });
                c.at(at, 0.0, size, |c| motifs::cloud(c, CREAM));
            });
            c
        }
        Fabric::Chevron => {
            let mut c = paper(DENIM);
            let (step, rise) = (1.5, 0.8);
            for j in -1..(PATCH / step) as i32 + 2 {
                let y = j as f32 * step;
                let points: Vec<[f32; 2]> = (-1..14)
                    .map(|i| [i as f32 * 1.25, y + if i % 2 == 0 { 0.0 } else { rise }])
                    .collect();
                c.stroke(&line(&points), 0.42, SKY);
            }
            c
        }
        Fabric::Sprigs => {
            let mut c = paper(TEAL);
            scatter(2.3, 0.3, &mut rng, |rng, at| {
                let turn = rng.range(-60.0, 60.0);
                c.at(at, turn, 0.86, |c| motifs::sprig(c, CREAM));
            });
            c
        }
        Fabric::Crosses => {
            let mut c = paper(MUSTARD);
            scatter(1.5, 0.0, &mut rng, |_, [x, y]| {
                let cross = all(&[plate(x, y, 0.46, 0.12, 0.05), plate(x, y, 0.12, 0.46, 0.05)]);
                c.fill(&cross, CREAM);
            });
            c
        }
        Fabric::Cars => {
            let mut c = paper(CREAM);
            scatter(2.9, 0.0, &mut rng, |rng, at| {
                let body = [BRICK, DENIM, MUSTARD, TEAL][rng.index(4)];
                c.at(at, 0.0, 1.0, |c| motifs::car(c, body, CREAM, NAVY));
            });
            c
        }
        Fabric::Cats => {
            let mut c = paper(NAVY);
            scatter(3.0, 0.15, &mut rng, |rng, at| {
                let ink = [SKY, CREAM, MUSTARD][rng.index(3)];
                let turn = rng.range(-14.0, 14.0);
                c.at(at, turn, 0.85, |c| motifs::cat(c, ink, NAVY));
            });
            c
        }
    }
    .also(|c| c.fill_alpha(&whole, 0x8a7a5a, 0.05))
}

/// Small helper to finish a value in place.
trait Also: Sized {
    fn also(self, f: impl FnOnce(&mut Self)) -> Self;
}

impl Also for Canvas {
    fn also(mut self, f: impl FnOnce(&mut Self)) -> Self {
        f(&mut self);
        self
    }
}

/// What the needle does to one side of a square.
struct Seam {
    /// 0 to 1 on a stitch of the quilting line.
    stitch: f32,
    /// How deep the line pulls the cloth in, 0 to 1.
    pull: f32,
    /// Height of the puckers in centimetres.
    pucker: f32,
}

/// `d` is the distance to the seam, `along` the position on it, `id` tells the seams apart.
fn seam(d: f32, along: f32, id: u32) -> Seam {
    let steps = (PATCH / STITCH_STEP).round();
    let place = along / PATCH * steps + unit(id);
    let number = place.floor();
    let own = unit(super::super::noise::hash2(number as i32, 3, id));
    // Hand-sewn: every stitch is a little longer or shorter and off the line.
    let line_at = STITCH_INSET + 0.03 * (own - 0.5) + 0.035 * (along * 1.3 + own).sin();
    let t = (place - number - 0.5) / (0.29 + 0.08 * own);
    let across = (d - line_at + 0.02 * t * (own - 0.5)) / 0.034;
    let stitch = smooth(1.0, 0.7, (t.powi(4) + across * across).sqrt());
    let off = (d - STITCH_INSET).abs();
    let pull = (-off / 0.22).exp() * (0.55 + 0.45 * (1.0 - smooth(0.7, 1.2, t.abs())));
    // The thread is shorter than the cloth, so the cloth gathers into little folds across the line.
    let row = 32;
    let folds = gradient(along / PATCH * 22.0, d * 0.35 + 0.3, 22, row, id)
        + 0.6 * gradient(along / PATCH * 45.0, d * 0.6 + 0.3, 45, row, id ^ 1);
    let reach = (-off / 0.95).exp();
    Seam {
        stitch,
        pull,
        pucker: 0.11 * folds * reach,
    }
}

pub fn patchwork(ctx: &Ctx) -> Maps {
    let n = ctx.n;
    let density = n as f32 / ctx.tile;
    let cells: Vec<Fabric> = LAYOUT.into_iter().flatten().collect();
    let squares: Vec<Canvas> = cells
        .par_iter()
        .enumerate()
        .map(|(i, fabric)| print(*fabric, density, ctx.salt() ^ (i as u32 * 77)))
        .collect();
    let thread = Thread {
        pitch: 0.058,
        thick: 0.52,
        uneven: 0.42,
    };
    let weave = Weave::new(ctx, Pattern::Plain, thread, thread);
    let lint = wear::lint(ctx, 70, (0.3, 1.8), (0.005, 0.009), 5);
    let worn = wear::patches(ctx, 9.0, 0.3, 6);
    let cream = hex(CREAM);
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let (i, j) = (
            ((p.u / PATCH) as usize).min(ROWS - 1),
            ((p.v / PATCH) as usize).min(ROWS - 1),
        );
        let (x, y) = (p.u - i as f32 * PATCH, p.v - j as f32 * PATCH);
        let square = &squares[j * ROWS + i];
        let start = [i, j].map(|k| (k as f32 * PATCH * density).round() as usize);
        let ink = square.color(p.x - start[0].min(p.x), p.y - start[1].min(p.y));

        // Near a corner both seams pull; the nearer one matters more.
        let (left, top) = (x.min(PATCH - x), y.min(PATCH - y));
        let base_id = ctx.salt() ^ ((j * ROWS + i) as u32 * 0x1f1f);
        let side_id = base_id ^ u32::from(x > PATCH / 2.0) ^ (u32::from(y > PATCH / 2.0) << 1);
        let a = seam(left, y, side_id);
        let b = seam(top, x, side_id ^ 0x40);
        // Stitch lines end where they meet the other one.
        let stitch = (a.stitch * smooth(STITCH_INSET - 0.05, STITCH_INSET + 0.02, top))
            .max(b.stitch * smooth(STITCH_INSET - 0.05, STITCH_INSET + 0.02, left));
        let edge = left.min(top);

        // The seam itself: two folded edges that touch.
        let fold = smooth(0.16, 0.0, edge);
        let gap = smooth(0.03, 0.006, edge);
        let soft = 0.03 * ctx.fbm(p.u, p.v, 2.4, 3, 7) + a.pucker + b.pucker
            - 0.055 * a.pull.max(b.pull)
            - 0.09 * fold * fold;

        let old = worn(p.u, p.v);
        let mut t = Texel {
            // Fluff closes the holes between the threads.
            albedo: scale(ink, 0.9),
            mask: 1.0,
            height: soft + 0.12 * weave.floor(),
            rough: 0.92,
            ..Texel::default()
        };
        if let Some(s) = weave.at(p.u, p.v) {
            let tone = 1.0
                + 0.06 * (unit(s.id.rotate_left(17)) * 2.0 - 1.0)
                + 0.06 * s.slub
                + 0.07 * s.fibre;
            let shade = 1.0 - 0.12 * s.across.abs().powi(3);
            // Ink sits on the threads that were on top when it was printed; washing takes some off.
            let washed = 0.08 + 0.2 * old + 0.06 * s.fibre;
            t.albedo = scale(mix3(ink, cream, sat(washed * 0.6)), tone * shade);
            t.height = soft + 0.4 * s.height + 0.001 * s.fibre;
            t.ao = 1.0;
        }
        t.albedo = scale(t.albedo, 1.0 - 0.6 * gap - 0.16 * fold);
        t.ao = mix(t.ao, 0.45, gap);
        // The quilting thread: round, white, twisted.
        if stitch > 0.0 {
            let along = if a.stitch > b.stitch { y } else { x };
            let twist = 0.5 + 0.5 * (along / 0.05 * TAU + edge * 90.0).sin();
            t.albedo = mix3(t.albedo, scale(cream, 0.82 + 0.2 * twist), stitch);
            t.height += stitch * (0.035 + 0.004 * twist);
            t.rough = mix(t.rough, 0.7, stitch);
        }
        let hair = lint[p.y * n + p.x];
        t.albedo = mix3(t.albedo, mul(cream, [0.9; 3]), 0.45 * hair);
        t.height += 0.008 * hair;
        t
    });
    maps.cavities = vec![(0.05, 0.12), (0.35, 0.5)];
    maps.match_average(ctx.base());
    maps
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_differ() {
        for j in 0..ROWS {
            for i in 0..ROWS {
                let here = LAYOUT[j][i] as usize;
                assert_ne!(here, LAYOUT[j][(i + 1) % ROWS] as usize);
                assert_ne!(here, LAYOUT[(j + 1) % ROWS][i] as usize);
            }
        }
    }
}
