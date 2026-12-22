//! Rubber: tyres, shoe soles, erasers.

use crate::textures::color::{hex, mul, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{cells, mix, mix3, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};

/// Tyre rubber from a sand-blasted mould: dull black, chalky where it scrubbed over the floor, with
/// house dust in every hollow.
pub fn tire(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let c = cells(ctx.tile, 0.035);
    let k = c as f32 / ctx.tile;
    let seed = ctx.salt();
    let scrub = wear::scuffs(ctx, 26, (0.4, 1.6), (0.12, 0.5), 1);
    let nicks = wear::scratches(
        ctx,
        &Scratches {
            count: 130,
            length: (0.03, 0.5),
            width: (0.003, 0.012),
            strength: (0.3, 1.0),
            bend: 0.6,
            ..Scratches::default()
        },
        2,
    );
    let pits = wear::specks(ctx, 420, (0.003, 0.016), 0.7, 3);
    let dust = wear::specks(ctx, 900, (0.002, 0.008), 0.6, 4);
    let lint = wear::lint(ctx, 9, (0.12, 0.7), (0.0015, 0.003), 5);
    let bloom = wear::patches(ctx, 0.9, 0.45, 6);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        let push = 0.7 * ctx.fbm(u, v, 0.08, 2, 7);
        let cell = worley(u * k + push, v * k + push, c, c, seed);
        let bump = 1.0 - smooth(0.1, 0.75, cell.f1);
        let fine = ctx.fbm(u, v, 0.012, 2, 8);
        let wave = ctx.fbm(u, v, 0.6, 3, 9);
        let height = 0.0024 * bump + 0.0008 * fine + 0.002 * wave
            - 0.004 * nicks[i]
            - 0.005 * pits[i]
            - 0.0008 * scrub[i];
        // Dust stays in the hollows and is rubbed off the tops.
        let hollow = smooth(0.55, 0.1, bump) * smooth(-0.35, 0.45, wave);
        let grey = bloom(u, v);
        // No tyre is the same black all over: it wears, dries out and gets greasy in patches.
        let mut albedo = scale(base, 1.0 + 0.12 * fine + 0.12 * bump + 0.22 * wave);
        albedo = mix3(albedo, [0.034, 0.0332, 0.032], 0.36 * grey * (0.4 + bump));
        albedo = mix3(albedo, [0.085, 0.083, 0.08], 0.6 * scrub[i]);
        albedo = mix3(albedo, hex(0x6f675c), 0.2 * hollow);
        albedo = mix3(albedo, hex(0x9a948a), sat(0.6 * dust[i] + 0.55 * lint[i]));
        Texel {
            albedo,
            mask: 1.0,
            height: height + 0.0014 * lint[i],
            rough: sat(0.79 + 0.09 * grey + 0.12 * hollow - 0.1 * scrub[i]
                + 0.04 * fine
                + 0.06 * wave),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.02, 0.5)];
    maps.match_average(base);
    maps
}

/// The white sidewall of a sneaker: soft, scuffed, never quite clean again.
pub fn sneaker(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let scuffed = wear::scuffs(ctx, 30, (0.8, 3.6), (0.2, 0.9), 1);
    let black = wear::scuffs(ctx, 9, (0.6, 2.6), (0.08, 0.35), 2);
    let pits = wear::specks(ctx, 700, (0.004, 0.02), 0.7, 3);
    let grime = wear::patches(ctx, 3.0, 0.35, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        let grain = ctx.fbm(u, v, 0.03, 3, 5);
        let wave = ctx.fbm(u, v, 1.4, 3, 6);
        let dirty = grime(u, v);
        let hollow = smooth(0.25, -0.45, grain);
        let mut albedo = scale(base, 1.0 + 0.03 * wave);
        albedo = mix3(
            albedo,
            mul(albedo, [0.86, 0.81, 0.71]),
            dirty * (0.18 + 0.5 * hollow),
        );
        albedo = mix3(
            albedo,
            hex(0x8b8172),
            sat(0.4 * hollow * dirty + 0.7 * pits[i]),
        );
        albedo = mix3(albedo, hex(0xb8ab98), 0.45 * scuffed[i]);
        albedo = mix3(albedo, hex(0x2a2826), 0.6 * black[i]);
        Texel {
            albedo,
            mask: 1.0 - 0.7 * black[i],
            height: 0.0016 * grain + 0.004 * wave - 0.005 * pits[i] - 0.0012 * scuffed[i],
            rough: sat(0.58 + 0.1 * dirty + 0.14 * scuffed[i] - 0.14 * black[i] + 0.04 * grain),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.4)];
    maps.match_average(base);
    maps
}

/// A pink eraser: powdery, with crumbs of itself and grey smears of pencil.
pub fn eraser(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let smears = wear::scuffs(ctx, 16, (0.6, 2.4), (0.2, 0.8), 1);
    let crumbs = wear::specks(ctx, 420, (0.006, 0.03), 0.4, 2);
    let pits = wear::specks(ctx, 900, (0.004, 0.02), 0.8, 3);
    let used = wear::patches(ctx, 1.4, 0.4, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        let grain = ctx.fbm(u, v, 0.05, 4, 5);
        let wave = ctx.fbm(u, v, 0.9, 3, 6);
        let grey = sat(0.7 * smears[i] + 0.35 * used(u, v));
        let mut albedo = scale(base, 1.0 + 0.05 * grain + 0.04 * wave);
        albedo = mix3(albedo, hex(0x8d7c80), mix(0.0, 0.7, grey));
        albedo = mix3(albedo, scale(base, 1.12), 0.6 * crumbs[i]);
        Texel {
            albedo: albedo.map(|c| c.min(1.0)),
            mask: 1.0 - 0.5 * grey,
            height: 0.003 * grain + 0.006 * wave - 0.006 * pits[i] + 0.012 * crumbs[i],
            rough: sat(0.88 - 0.12 * grey + 0.04 * grain),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.04, 0.5)];
    maps.match_average(base);
    maps
}
