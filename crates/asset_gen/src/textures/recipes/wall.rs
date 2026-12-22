//! Walls and ceiling: paint from a lambswool roller, plaster from a trowel.

use crate::textures::color::{mul, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{mix3, sat, smooth};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};

/// The stipple a roller leaves: rounded blobs of paint that were pulled apart and settled.
pub fn stipple(ctx: &Ctx, u: f32, v: f32, seed: u32) -> f32 {
    // Rolled up and down: the blobs are a little longer along V.
    let coarse = ctx.streaks(u, v, 0.34, 0.42, 2, seed);
    let fine = ctx.streaks(u, v, 0.14, 0.18, 2, seed ^ 1);
    let blobs = smooth(-0.32, 0.42, coarse + 0.45 * fine);
    // Paint flows back a little, so the tops are flatter than the valleys are deep.
    blobs * (2.0 - blobs)
}

pub fn painted(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let hairs = wear::lint(ctx, 5, (0.8, 2.6), (0.012, 0.022), 1);
    let lumps = wear::specks(ctx, 60, (0.02, 0.09), 0.9, 2);
    let dents = wear::specks(ctx, 9, (0.12, 0.45), 1.0, 3);
    let scratches = wear::scratches(
        ctx,
        &Scratches {
            count: 26,
            length: (0.6, 7.0),
            width: (0.012, 0.035),
            strength: (0.2, 0.7),
            ..Scratches::default()
        },
        4,
    );
    let greasy = wear::patches(ctx, 14.0, 0.16, 5);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        let texture = stipple(ctx, u, v, 10);
        // Plaster under the paint is never flat.
        let trowel = ctx.fbm(u, v, 16.0, 4, 11);
        // Each pass of the roller leaves a slightly thicker edge.
        let lap = (ctx.streaks(u, v, 9.0, 48.0, 2, 12) * 6.0).sin().abs();
        let tone = 1.0 + 0.025 * trowel + 0.03 * (texture - 0.6) + 0.008 * lap;
        let mut albedo = scale(base, tone);
        albedo = mix3(albedo, mul(albedo, [0.86, 0.84, 0.8]), 0.8 * scratches[i]);
        albedo = mix3(albedo, mul(albedo, [0.95, 0.94, 0.9]), 0.7 * greasy(u, v));
        Texel {
            albedo,
            mask: 1.0,
            height: 0.017 * texture + 0.05 * trowel + 0.012 * hairs[i] + 0.022 * lumps[i]
                - 0.05 * dents[i]
                - 0.008 * scratches[i],
            rough: sat(0.86 - 0.07 * texture - 0.12 * greasy(u, v) + 0.05 * scratches[i]),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.12, 0.35)];
    maps.match_average(base);
    maps
}

pub fn ceiling(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let grit = wear::specks(ctx, 2200, (0.012, 0.05), 0.8, 1);
    let cracks = wear::scratches(
        ctx,
        &Scratches {
            count: 7,
            length: (6.0, 26.0),
            width: (0.012, 0.03),
            strength: (0.4, 0.9),
            bend: 1.6,
            ..Scratches::default()
        },
        2,
    );
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        // Plaster thrown on in drops and pressed flat with a wide blade before it set: islands with a
        // level top and steep, ragged edges, denser in some places than in others.
        let dense = 0.12 * ctx.fbm(u, v, 9.0, 2, 3);
        let ragged = 0.35 * ctx.fbm(u, v, 0.22, 2, 4);
        let drops = ctx.fbm(u, v, 1.5, 3, 5) + ragged * 0.3 + dense;
        let island = smooth(0.03, 0.13, drops);
        let top = island * (1.0 - 0.25 * smooth(0.1, 0.5, drops));
        // The blade leaves its own fine lines on what it touched.
        let drag = ctx.streaks(u, v, 2.4, 0.09, 2, 6);
        let sand = ctx.fbm(u, v, 0.11, 2, 7);
        Texel {
            albedo: scale(
                base,
                1.0 + 0.02 * dense + 0.025 * island + 0.012 * sand - 0.25 * cracks[i],
            ),
            mask: 1.0,
            height: 0.055 * top
                + 0.003 * drag * island
                + 0.007 * sand * (1.0 - 0.6 * island)
                + 0.014 * grit[i]
                - 0.03 * cracks[i],
            rough: 0.93 - 0.05 * island,
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.12, 0.4)];
    maps.match_average(base);
    maps
}
