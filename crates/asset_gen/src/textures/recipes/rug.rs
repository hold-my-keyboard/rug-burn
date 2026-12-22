//! The shag rug: thick twisted yarn, tufted in rows and lying over each other. Drawn yarn by yarn.

use crate::textures::color::{scale, warm};
use crate::textures::fields;
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{Rng, hash, mix, smooth, unit};
use crate::textures::raster::{Hit, Piece, polyline, strands};
use crate::textures::recipe::Ctx;
use crate::textures::yarn::Yarn;

/// Distance between the holes in the backing, in centimetres.
const TUFT_SPACING: f32 = 0.8;
const YARNS_PER_TUFT: usize = 7;
/// Half thickness of a yarn.
const YARN_RADIUS: (f32, f32) = (0.115, 0.16);
const YARN: Yarn = Yarn {
    plies: 2,
    pitch: 0.95,
};
/// Loose fibres that stick out of a yarn and of its cut end.
const FUZZ_PER_YARN: usize = 16;
const FUZZ_PER_TIP: usize = 18;

/// Path of one yarn: up out of the backing, then bending over until it lies on its neighbours.
fn yarn_path(rng: &mut Rng, at: [f32; 2], lay: f32, id: u32, pieces: &mut Vec<Piece>) -> [f32; 4] {
    let length = rng.range(2.1, 3.4);
    let radius = rng.range(YARN_RADIUS.0, YARN_RADIUS.1);
    let mut heading = lay + 0.75 * rng.gauss();
    let bend = rng.gauss() * 0.5;
    let droop = rng.range(0.25, 0.7);
    let steps = 26;
    let step = length / steps as f32;
    let mut p = [at[0], at[1], rng.range(0.0, 0.28)];
    let mut elevation = 1.35f32;
    polyline(pieces, id, steps + 1, |i| {
        if i > 0 {
            let t = i as f32 / steps as f32;
            // Stiff at the root, limp at the tip.
            elevation += (mix(1.25, -droop, smooth(0.05, 0.5, t)) - elevation) * 0.4;
            heading += bend * step + 0.05 * rng.gauss();
            let (rise, run) = elevation.sin_cos();
            p[0] += heading.cos() * run * step;
            p[1] += heading.sin() * run * step;
            p[2] = (p[2] + rise * step).max(radius);
        }
        [p[0], p[1], p[2], radius]
    });
    [p[0], p[1], p[2], heading]
}

/// Short hairs along the yarn and a little brush at its cut end.
fn fuzz(rng: &mut Rng, yarn: &[Piece], tip: [f32; 4], hair: f32, id: u32, out: &mut Vec<Piece>) {
    let radius = yarn[0].r[0];
    let mut hair_from = |rng: &mut Rng, at: [f32; 3], heading: f32, length: f32, curl: f32| {
        let mut angle = heading;
        let mut p = at;
        let steps = 5;
        let lift = rng.range(-0.02, 0.05);
        polyline(out, id, steps + 1, |i| {
            if i > 0 {
                angle += curl * rng.gauss();
                p[0] += angle.cos() * length / steps as f32;
                p[1] += angle.sin() * length / steps as f32;
                p[2] += lift;
            }
            [p[0], p[1], p[2], hair]
        });
    };
    for _ in 0..FUZZ_PER_YARN {
        let from = &yarn[8 + rng.index(yarn.len() - 8)];
        let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
        let heading = (from.b[1] - from.a[1]).atan2(from.b[0] - from.a[0]);
        let at = [from.a[0], from.a[1], from.z[0] + radius * 0.6];
        let away = heading + side * rng.range(0.3, 1.1);
        let length = rng.range(0.2, 0.7);
        hair_from(rng, at, away, length, 0.3);
    }
    for _ in 0..FUZZ_PER_TIP {
        let spread = rng.gauss();
        let side = spread * radius * 0.5;
        let at = [
            tip[0] - tip[3].sin() * side,
            tip[1] + tip[3].cos() * side,
            tip[2] + radius * rng.range(0.0, 0.9),
        ];
        let length = rng.range(0.08, 0.26);
        hair_from(rng, at, tip[3] + 0.35 * spread, length, 0.12);
    }
}

pub fn shag(ctx: &Ctx) -> Maps {
    let mut rng = Rng::new(ctx.salt());
    let rows = (ctx.tile / TUFT_SPACING).round() as usize;
    let spacing = ctx.tile / rows as f32;
    let hair = (0.0045f32).max(0.55 * ctx.px());
    let (mut pieces, mut hairs) = (Vec::new(), Vec::new());
    let mut id = 0;
    for row in 0..rows {
        for column in 0..rows {
            let shift = if row % 2 == 0 { 0.25 } else { 0.75 };
            let at = [
                (column as f32 + shift + 0.16 * rng.gauss()) * spacing,
                (row as f32 + 0.5 + 0.16 * rng.gauss()) * spacing,
            ];
            // Feet and wheels comb the pile: neighbours lean the same way.
            let lay = 3.0 * ctx.fbm(at[0], at[1], 8.0, 2, 1) + 0.8;
            for _ in 0..YARNS_PER_TUFT {
                let first = pieces.len();
                let root = [at[0] + 0.1 * rng.gauss(), at[1] + 0.1 * rng.gauss()];
                let tip = yarn_path(&mut rng, root, lay, id, &mut pieces);
                fuzz(&mut rng, &pieces[first..], tip, hair, id, &mut hairs);
                id += 1;
            }
        }
    }
    let hits = strands(ctx.n, ctx.tile, &pieces, |p, s, c| {
        YARN.at(p.id, s, c)
            .map_or(f32::NEG_INFINITY, |ply| ply.height)
    });
    let loose = strands(ctx.n, ctx.tile, &hairs, |_, _, _| 0.0);

    let top = hits.iter().map(|h| h.z).fold(0.0, f32::max);
    let base = ctx.base();
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let hit = &hits[p.y * n + p.x];
        if hit.id == Hit::NOTHING {
            // The woven backing, deep between the tufts.
            return Texel {
                albedo: scale(base, 0.3),
                mask: 1.0,
                height: 0.0,
                rough: 1.0,
                ao: 0.3,
                ..Texel::default()
            };
        }
        let yarn = hit.id;
        let random = |k: u32| unit(hash(yarn.wrapping_mul(0x9e37) ^ k)) * 2.0 - 1.0;
        let mut height = hit.z;
        let (mut tone, mut side) = (1.0, 1.0);
        if let Some(ply) = YARN.at(yarn, hit.s, hit.c) {
            let fibres = YARN.fibres(yarn, hit.s, &ply, 0.05);
            height += 0.012 * fibres;
            tone = 1.0 + 0.42 * fibres;
            // Light gets lost in the groove between the plies.
            side = 1.0 - 0.45 * ply.across.abs().powi(4) - 0.2 * hit.c.abs().powi(3);
        }
        let deep = smooth(0.12, 0.85, hit.z / top);
        // A hair on top is too thin to have a shape of its own; it only catches some light.
        let over = loose[p.y * n + p.x].z - hit.z;
        let hair = smooth(0.0, 0.02, over) * smooth(0.5, 0.15, over);
        let shade =
            mix(tone * side, 1.3, 0.55 * hair) * (1.0 + 0.09 * random(1)) * mix(0.42, 1.0, deep);
        // A few yarns of the blend are darker, like in undyed wool.
        let blend = if random(2) > 0.72 { 0.8 } else { 1.0 };
        Texel {
            albedo: warm(scale(base, shade * blend), 0.5 * random(3)),
            mask: 1.0,
            height,
            rough: 0.95,
            ao: mix(0.25, 1.0, deep),
            ..Texel::default()
        }
    });
    // The jumps from one yarn to the next are cliffs; soften them to what a pixel can show.
    let smoothed = fields::box_blur(&maps.heights(), n, 1);
    maps.update(|p, t| t.height = mix(t.height, smoothed[p.y * n + p.x], 0.6));
    maps.cavities = vec![(0.1, 0.45), (0.45, 0.6)];
    maps.relief = 0.75;
    maps.deep = true;
    maps.match_average(base);
    maps
}
