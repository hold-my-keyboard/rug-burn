//! Things made of loops, fur and fluff: knitwear, towels, plush toys, dust under the bed.

use crate::textures::color::{hex, scale, warm};
use crate::textures::fields;
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{Rng, gradient, hash, hash2, mix, smooth, unit};
use crate::textures::raster::{Hit, Piece, polyline, strands};
use crate::textures::recipe::Ctx;
use crate::textures::wear;
use crate::textures::yarn::Yarn;
use bevy::math::Vec2;
use std::f32::consts::TAU;

/// A steady random number for a strand, -1 to 1.
fn own(id: u32, salt: u32) -> f32 {
    unit(hash(id.wrapping_mul(0x9e37_79b1) ^ salt)) * 2.0 - 1.0
}

/// Fine loose hairs lying on top of a fabric. Returns how strongly one covers each texel.
fn fluff(ctx: &Ctx, count: usize, length: (f32, f32), radius: f32, seed: u32) -> Vec<f32> {
    wear::lint(ctx, count, length, (radius, radius * 1.6), seed)
}

/// Stocking stitch: columns of Vs. Every leg of a V comes out of the stitch below it, on top, and dives
/// behind the one above.
pub fn knit(ctx: &Ctx) -> Maps {
    let columns = (ctx.tile / 0.5).round() as i32;
    let rows = (ctx.tile / 0.36).round() as i32;
    let (wide, high) = (ctx.tile / columns as f32, ctx.tile / rows as f32);
    // The legs lean outwards on their way up and reach under the next stitch.
    let reach = Vec2::new(0.34 * wide, -1.3 * high);
    let half = 0.61 * reach.length();
    let lean = reach.normalize();
    let thick = 0.23 * wide;
    let hairs = fluff(ctx, 4200, (0.12, 0.7), 0.004, 2);
    let pilling = wear::patches(ctx, 2.6, 0.3, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (i, j) = ((p.u / wide).floor() as i32, (p.v / high).floor() as i32);
        let hair = hairs[p.y * n + p.x];
        // Height, place across, place along and number of the leg on top.
        let mut best: Option<(f32, f32, f32, u32)> = None;
        for dj in -1..=1 {
            for (di, side) in [(-1, 1.0f32), (0, -1.0), (0, 1.0), (1, -1.0)] {
                let (column, row) = (i + di, j + dj);
                let id = hash2(column.rem_euclid(columns), row.rem_euclid(rows), ctx.salt())
                    ^ u32::from(side > 0.0);
                // Hands are not machines.
                let (tight, shift) = (own(id, 0x31), own(id, 0x77));
                let middle = Vec2::new(
                    (column as f32 + 0.5 + side * (0.245 + 0.012 * tight)) * wide,
                    (row as f32 + 0.5 + 0.05 * shift) * high,
                );
                let d = Vec2::new(p.u, p.v) - middle;
                let axis = Vec2::new(side * lean.x, lean.y);
                let (along, across) = (d.dot(axis) / half, d.perp_dot(axis));
                if along.abs() > 1.0 {
                    continue;
                }
                // A leg is full in the middle and thin at both ends.
                let bulge = (1.0 - along.abs().powf(2.4)).max(0.0).sqrt();
                let radius = thick * (1.0 + 0.06 * tight) * bulge;
                let c = across / radius.max(1e-4);
                if c.abs() >= 1.0 {
                    continue;
                }
                let z = radius * (1.0 - c * c).sqrt() - 1.15 * thick * along;
                if best.is_none_or(|b| z > b.0) {
                    best = Some((z, c, along * half * side, id));
                }
            }
        }
        let low = -1.6 * thick;
        let mut t = Texel {
            albedo: [0.3; 3],
            mask: 1.0,
            height: low,
            rough: 0.96,
            ao: 0.4,
            ..Texel::default()
        };
        if let Some((z, c, s, id)) = best {
            // Three plies run around the yarn; soft wool shows them as shallow grooves.
            let turn = c.asin() * 0.3 + s / 0.5 + 0.07 * own(id, 0x19);
            let ply = (turn * 3.0).rem_euclid(1.0) * 2.0 - 1.0;
            let groove = ply.abs().powi(5);
            // Fibres lie almost along the yarn.
            let fibre = gradient(turn * 16.0, s / 0.11 + 40.0, 1 << 16, 1 << 16, id)
                + 0.6 * gradient(turn * 34.0, s / 0.05 + 80.0, 1 << 16, 1 << 16, id ^ 5);
            let fuzz = ctx.fbm(p.u, p.v, 0.03, 2, 7);
            let deep = smooth(-1.5 * thick, 0.5 * thick, z);
            let edge = 1.0 - 0.3 * c.abs().powi(4);
            let own_tone = 1.0 + 0.045 * own(id, 0x55) + 0.05 * ctx.fbm(p.u, p.v, 1.1, 3, 3);
            let old = pilling(p.u, p.v);
            let tone = edge
                * own_tone
                * (1.0 - 0.2 * groove)
                * (1.0 + 0.2 * fibre + 0.12 * fuzz)
                * mix(0.5, 1.0, deep);
            t.albedo = [(0.92 * tone + 0.03 * old).min(1.0); 3];
            t.height = z - 0.12 * thick * groove + 0.004 * fibre + 0.004 * fuzz;
            t.ao = mix(0.5, 1.0, deep);
        }
        t.albedo = t.albedo.map(|a| mix(a, 0.95, 0.42 * hair));
        t.height += 0.005 * hair;
        t
    });
    let smoothed = fields::box_blur(&maps.heights(), n, 1);
    maps.update(|p, t| t.height = mix(t.height, smoothed[p.y * n + p.x], 0.4));
    maps.cavities = vec![(0.05, 0.35), (0.3, 0.45)];
    maps.threads = vec![high, wide];
    maps.relief = 0.85;
    maps.deep = true;
    maps
}

/// Towelling: thousands of small loops that lean every way.
pub fn terry(ctx: &Ctx) -> Maps {
    const YARN: Yarn = Yarn {
        plies: 2,
        pitch: 0.16,
    };
    let mut rng = Rng::new(ctx.salt());
    let mut pieces: Vec<Piece> = Vec::new();
    let step = 0.105;
    let count = (ctx.tile / step).round() as usize;
    let spacing = ctx.tile / count as f32;
    // Two loops out of every hole of the ground weave: short ones that stand close together look like
    // a towel, long ones that lie down look like noodles.
    for id in 0..2 * count * count {
        let hole = id / 2;
        let at = [
            ((hole % count) as f32 + 0.5 + 0.32 * rng.gauss()) * spacing,
            ((hole / count) as f32 + 0.5 + 0.32 * rng.gauss()) * spacing,
        ];
        // Washing and drying comb the loops into patches.
        let lay = 4.0 * ctx.fbm(at[0], at[1], 1.6, 2, 1) + 1.1 * rng.gauss();
        let open = lay + rng.range(0.9, 2.2);
        let (height, width) = (rng.range(0.2, 0.32), rng.range(0.055, 0.09));
        let lean = rng.range(0.04, 0.15);
        let radius = rng.range(0.028, 0.036);
        polyline(&mut pieces, id as u32, 13, |i| {
            let t = i as f32 / 12.0 * TAU * 0.5;
            let up = t.sin();
            let side = -t.cos() * width * (0.55 + 0.6 * up);
            [
                at[0] + open.cos() * side + lay.cos() * lean * up,
                at[1] + open.sin() * side + lay.sin() * lean * up,
                height * up,
                radius,
            ]
        });
    }
    let hits = strands(ctx.n, ctx.tile, &pieces, |p, s, c| {
        YARN.at(p.id, s, c)
            .map_or(f32::NEG_INFINITY, |ply| ply.height)
    });
    let top = 0.32;
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let hit = &hits[p.y * n + p.x];
        if hit.id == Hit::NOTHING {
            return Texel {
                albedo: [0.6; 3],
                mask: 1.0,
                height: 0.06,
                rough: 1.0,
                ao: 0.5,
                ..Texel::default()
            };
        }
        let mut tone = 0.85;
        let mut fine = 0.0;
        if let Some(ply) = YARN.at(hit.id, hit.s, hit.c) {
            fine = YARN.fibres(hit.id, hit.s, &ply, 0.02);
            tone = (1.0 - 0.28 * ply.across.abs().powi(4)) * (1.0 + 0.2 * fine);
        }
        let deep = smooth(0.0, 0.85 * top, hit.z);
        Texel {
            albedo: [(0.93 * tone * (1.0 + 0.05 * own(hit.id, 1)) * mix(0.72, 1.0, deep)).min(1.0);
                3],
            mask: 1.0,
            height: hit.z.max(0.0) + 0.003 * fine,
            rough: 0.97,
            ao: mix(0.4, 1.0, deep),
            ..Texel::default()
        }
    });
    let smoothed = fields::box_blur(&maps.heights(), n, 1);
    maps.update(|p, t| t.height = mix(t.height, smoothed[p.y * n + p.x], 0.5));
    maps.cavities = vec![(0.04, 0.35), (0.14, 0.35)];
    maps.relief = 0.6;
    maps.deep = true;
    maps
}

/// Fur of a plush toy: short soft hair in tufts, stroked one way, with swirls where it was slept on.
pub fn plush(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let mut rng = Rng::new(ctx.salt());
    let mut pieces: Vec<Piece> = Vec::new();
    let tufts = (ctx.tile * ctx.tile * 60.0) as usize;
    let hairs_per_tuft = 9;
    // Hairs thinner than a texel would only flicker.
    let hair = 0.0055f32.max(0.6 * ctx.px());
    for tuft in 0..tufts {
        let at = [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)];
        let swirl = ctx.fbm(at[0], at[1], 3.2, 2, 1);
        // Mostly down (along V), as fur is combed on a toy.
        let lay = TAU * 0.25 + 2.6 * swirl + 0.22 * rng.gauss();
        let length = rng.range(0.4, 0.75);
        let lift = rng.range(0.16, 0.32);
        // Curly, or the fur looks like straw.
        let bend = 1.3 * rng.gauss();
        for k in 0..hairs_per_tuft {
            let spread = rng.gauss();
            let root = [at[0] + 0.045 * rng.gauss(), at[1] + 0.045 * rng.gauss()];
            let long = length * rng.range(0.75, 1.1);
            let id = (tuft * hairs_per_tuft + k) as u32;
            let mut angle = lay + 0.3 * spread;
            let mut p = [root[0], root[1], 0.02];
            let steps = 8;
            polyline(&mut pieces, id, steps + 1, |i| {
                let t = i as f32 / steps as f32;
                if i > 0 {
                    // Hairs of a tuft come together at the tip.
                    angle += (bend - 0.55 * spread) * 0.5 / steps as f32;
                    p[0] += angle.cos() * long / steps as f32;
                    p[1] += angle.sin() * long / steps as f32;
                    p[2] = 0.02 + lift * (1.0 - (1.0 - t).powi(2));
                }
                [p[0], p[1], p[2], hair * (1.0 - 0.45 * t)]
            });
        }
    }
    let hits = strands(ctx.n, ctx.tile, &pieces, |_, _, c| (1.0 - c * c).sqrt());
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let hit = &hits[p.y * n + p.x];
        if hit.id == Hit::NOTHING {
            return Texel {
                albedo: scale(base, 0.55),
                mask: 1.0,
                height: 0.04,
                rough: 1.0,
                ao: 0.55,
                ..Texel::default()
            };
        }
        let tuft = hit.id / hairs_per_tuft as u32;
        let deep = smooth(0.0, 0.26, hit.z);
        // Tips are bleached, roots keep the dye and the shade.
        let along = smooth(0.0, 0.65, hit.s);
        // Tufts differ more than the hairs in them: fur is soft, straw is made of single stalks.
        let tone = (1.0 + 0.1 * own(tuft, 1) + 0.07 * own(hit.id, 2))
            * (1.0 - 0.18 * hit.c.abs().powi(3))
            * mix(0.75, 1.08, along)
            * mix(0.74, 1.0, deep);
        Texel {
            albedo: warm(scale(base, tone), 0.5 * own(tuft, 3)).map(|c| c.min(1.0)),
            mask: 1.0,
            height: hit.z,
            rough: 0.86 + 0.1 * (1.0 - along),
            ao: mix(0.45, 1.0, deep),
            ..Texel::default()
        }
    });
    let smoothed = fields::box_blur(&maps.heights(), n, 1);
    maps.update(|p, t| t.height = mix(t.height, smoothed[p.y * n + p.x], 0.6));
    maps.cavities = vec![(0.05, 0.35), (0.25, 0.4)];
    maps.relief = 0.42;
    maps.deep = true;
    maps.match_average(base);
    maps
}

/// What lives under the bed: a felt of lint, hair, crumbs and time.
pub fn dust(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let mut rng = Rng::new(ctx.salt());
    let mut pieces: Vec<Piece> = Vec::new();
    let count = (ctx.tile * ctx.tile * 170.0) as usize;
    for id in 0..count {
        let hair = rng.chance(0.012);
        let long = if hair {
            rng.range(3.0, 9.0)
        } else {
            rng.range(0.3, 1.8)
        };
        let radius = if hair {
            0.0055
        } else {
            rng.range(0.003, 0.008)
        }
        .max(0.5 * ctx.px());
        let steps = (long / 0.09).ceil() as usize;
        let mut angle = rng.range(0.0, TAU);
        let mut turn = 0.3 * rng.gauss();
        let mut p = [
            rng.range(0.0, ctx.tile),
            rng.range(0.0, ctx.tile),
            rng.range(0.0, 0.5),
        ];
        polyline(
            &mut pieces,
            id as u32 * 2 + u32::from(hair),
            steps + 1,
            |i| {
                if i > 0 {
                    turn = 0.9 * turn + if hair { 0.02 } else { 0.13 } * rng.gauss();
                    angle += turn;
                    p[0] += angle.cos() * long / steps as f32;
                    p[1] += angle.sin() * long / steps as f32;
                    p[2] = (p[2] + 0.02 * rng.gauss()).clamp(0.0, 0.55);
                }
                [p[0], p[1], p[2], radius]
            },
        );
    }
    let hits = strands(ctx.n, ctx.tile, &pieces, |_, _, c| (1.0 - c * c).sqrt());
    let crumbs = crate::textures::wear::specks(ctx, 500, (0.008, 0.05), 0.3, 2);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let hit = &hits[i];
        let clump = ctx.fbm(p.u, p.v, 2.2, 4, 3);
        if hit.id == Hit::NOTHING {
            return Texel {
                albedo: scale(base, 0.8),
                mask: 1.0,
                height: 0.12 + 0.2 * clump,
                rough: 1.0,
                ao: 0.6,
                ..Texel::default()
            };
        }
        let deep = smooth(-0.1, 0.55, hit.z);
        // Mostly grey, with threads from every sweater of the house.
        let kind = own(hit.id, 1);
        let color = if hit.id % 2 == 1 {
            hex(0x3a2a20)
        } else if kind > 0.94 {
            hex(0x9c4a48)
        } else if kind > 0.88 {
            hex(0x4d668f)
        } else {
            scale(base, 1.0 + 0.35 * own(hit.id, 2))
        };
        let crumb = crumbs[i];
        Texel {
            albedo: crate::textures::noise::mix3(
                scale(color, mix(0.8, 1.1, deep)),
                hex(0xa88f6a),
                0.7 * crumb,
            ),
            mask: 1.0,
            height: hit.z + 0.25 * clump + 0.03 * crumb,
            rough: 1.0,
            ao: mix(0.55, 1.0, deep),
            ..Texel::default()
        }
    });
    let smoothed = fields::box_blur(&maps.heights(), n, 1);
    maps.update(|p, t| t.height = mix(t.height, smoothed[p.y * n + p.x], 0.7));
    maps.cavities = vec![(0.08, 0.25), (0.6, 0.3)];
    maps.relief = 0.3;
    maps.deep = true;
    maps.match_average(base);
    maps
}
