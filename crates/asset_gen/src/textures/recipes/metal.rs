//! Metals: chrome, die-cast zinc, blued steel, brushed steel, copper and brass, a hot barrel.

use crate::textures::color::{hex, scale, warm};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{cells, mix, mix3, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};

/// Lines left by a belt or a brush along U: thin ones on top of broader bands, about -1 to 1.
fn brushing(ctx: &Ctx, u: f32, v: f32, seed: u32) -> f32 {
    0.55 * ctx.streaks(u, v, 1.6, 0.022, 2, seed)
        + 0.4 * ctx.streaks(u, v, 4.0, 0.06, 2, seed ^ 1)
        + 0.25 * ctx.streaks(u, v, 8.0, 0.4, 2, seed ^ 2)
}

/// Scratches of handling, the same on all bare metals.
fn handling(ctx: &Ctx, count: usize, strength: f32) -> Vec<f32> {
    wear::scratches(
        ctx,
        &Scratches {
            count,
            length: (0.05, 2.6),
            width: (0.002, 0.007),
            strength: (0.1 * strength, 0.8 * strength),
            bend: 0.5,
            ..Scratches::default()
        },
        71,
    )
}

/// Plated and polished. Nearly a mirror: only swirls from wiping, prints and a few pits break it.
pub fn chrome(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let swirls = wear::scratches(
        ctx,
        &Scratches {
            count: 1500,
            length: (0.2, 2.4),
            width: (0.0014, 0.003),
            strength: (0.05, 0.5),
            bend: 1.3,
            ..Scratches::default()
        },
        1,
    );
    let pits = wear::specks(ctx, 70, (0.002, 0.012), 0.6, 2);
    let prints = wear::fingerprints(ctx, 2, 3);
    let dust = wear::specks(ctx, 160, (0.002, 0.009), 0.6, 4);
    let haze = wear::patches(ctx, 2.4, 0.3, 5);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // Plating follows every unevenness of the plastic or zinc under it.
        let wave = ctx.fbm(p.u, p.v, 1.3, 3, 6);
        let dirt = 0.8 * dust[i];
        let mut t = Texel {
            albedo: scale(base, 1.0 - 0.06 * prints[i] - 0.35 * pits[i]),
            mask: 1.0,
            height: 0.0011 * wave - 0.00007 * swirls[i] - 0.002 * pits[i] + 0.0012 * dirt,
            rough: 0.045 + 0.05 * haze(p.u, p.v) + 0.1 * swirls[i] + 0.16 * prints[i],
            metal: 1.0,
            ..Texel::default()
        };
        t.rough = mix(sat(t.rough + 0.3 * pits[i]), 0.9, dirt);
        t.albedo = mix3(t.albedo, hex(0x9a948a), dirt);
        t.metal = 1.0 - dirt;
        t
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

/// Zinc straight from the mould: a fine crust, flow lines where the metal froze, polished high spots.
pub fn cast(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let marks = handling(ctx, 260, 0.9);
    let pits = wear::specks(ctx, 520, (0.003, 0.016), 0.6, 2);
    let c = cells(ctx.tile, 0.034);
    let k = c as f32 / ctx.tile;
    let salt = ctx.salt();
    let stained = wear::patches(ctx, 1.5, 0.35, 3);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let push = 0.7 * ctx.fbm(p.u, p.v, 0.09, 2, 4);
        let crust = 1.0
            - smooth(
                0.1,
                0.8,
                worley(p.u * k + push, p.v * k - push, c, c, salt).f1,
            );
        let bend = 0.5 * ctx.fbm(p.u, p.v, 1.6, 2, 5);
        let flow = ctx.streaks(p.u + bend, p.v, 0.22, 1.8, 3, 6);
        let wave = ctx.fbm(p.u, p.v, 0.5, 3, 7);
        let old = stained(p.u, p.v);
        let high = smooth(0.35, 0.9, crust);
        Texel {
            albedo: warm(
                scale(
                    base,
                    (0.82 + 0.26 * crust + 0.09 * flow)
                        * (1.0 - 0.18 * old)
                        * (1.0 - 0.5 * pits[i])
                        + 0.35 * marks[i],
                ),
                0.5 * old + 0.3 * flow,
            )
            .map(|c| c.min(1.0)),
            mask: 1.0,
            height: 0.0026 * crust + 0.0022 * flow + 0.003 * wave
                - 0.005 * pits[i]
                - 0.0012 * marks[i],
            rough: sat(0.5 - 0.13 * high + 0.08 * old + 0.2 * pits[i] - 0.1 * marks[i]),
            metal: 1.0 - 0.25 * old * (1.0 - high),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.025, 0.55)];
    maps.match_average(base);
    maps
}

/// Bead-blasted and blued steel, bright where something scraped it, oily in places.
pub fn gunmetal(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let marks = handling(ctx, 300, 1.0);
    let rubbed = wear::scuffs(ctx, 6, (0.5, 2.0), (0.1, 0.5), 2);
    let oily = wear::patches(ctx, 1.8, 0.4, 3);
    let dust = wear::specks(ctx, 260, (0.002, 0.009), 0.6, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    let steel = hex(0x9b9c9f);
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let blast = ctx.fbm(p.u, p.v, 0.026, 2, 5);
        let cloud = ctx.fbm(p.u, p.v, 0.9, 4, 6);
        let oil = oily(p.u, p.v);
        let bare = sat(0.7 * marks[i] + 0.55 * rubbed[i]);
        // The oxide shimmers between blue and brown.
        let mut albedo = warm(scale(base, 1.0 + 0.16 * cloud + 0.07 * blast), 1.1 * cloud);
        albedo = mix3(albedo, steel, bare);
        let dirt = 0.6 * dust[i];
        Texel {
            albedo: mix3(albedo, hex(0x8a847a), dirt),
            mask: 1.0,
            height: 0.0011 * blast + 0.0015 * cloud - 0.0012 * marks[i] - 0.0004 * rubbed[i],
            rough: mix(
                sat(0.44 + 0.05 * blast - 0.14 * oil - 0.1 * bare),
                0.95,
                dirt,
            ),
            metal: 1.0 - dirt,
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.35)];
    maps.match_average(base);
    maps
}

/// What a brushed sheet turns into over the years.
struct Tarnish {
    color: [f32; 3],
    share: f32,
    size: f32,
    /// How dull it gets.
    dull: f32,
}

fn brushed(ctx: &Ctx, depth: f32, tarnish: &Tarnish) -> Maps {
    let base = ctx.base();
    let rough = ctx.rough();
    let marks = handling(ctx, 220, 0.9);
    let stains = wear::tarnish(ctx, tarnish.size, tarnish.share, 2);
    let spots = wear::specks(ctx, 260, (0.004, 0.035), 0.9, 3);
    let prints = wear::fingerprints(ctx, 2, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let line = brushing(ctx, p.u, p.v, 5);
        // It starts in the deep lines and where fingers were.
        let old = sat(stains(p.u, p.v) * (0.7 - 0.7 * line) + 0.7 * spots[i] + 0.3 * prints[i]);
        let mut albedo = scale(base, 1.0 + 0.16 * line);
        albedo = mix3(albedo, tarnish.color, 0.75 * old);
        albedo = mix3(albedo, scale(base, 1.5), 0.5 * marks[i]);
        Texel {
            albedo: albedo.map(|c| c.min(1.0)),
            mask: 1.0,
            height: 0.0009 * depth * line - 0.001 * marks[i]
                + 0.0006 * ctx.fbm(p.u, p.v, 2.0, 2, 6),
            rough: sat(rough - 0.02 - 0.09 * line + tarnish.dull * old + 0.1 * prints[i]),
            metal: 1.0 - 0.35 * old,
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

pub fn brushed_steel(ctx: &Ctx) -> Maps {
    brushed(
        ctx,
        1.0,
        &Tarnish {
            color: hex(0x7d7a74),
            share: 0.18,
            size: 2.0,
            dull: 0.12,
        },
    )
}

pub fn copper(ctx: &Ctx) -> Maps {
    brushed(
        ctx,
        0.6,
        &Tarnish {
            color: hex(0x5a2f1c),
            share: 0.45,
            size: 1.2,
            dull: 0.22,
        },
    )
}

pub fn brass(ctx: &Ctx) -> Maps {
    brushed(
        ctx,
        0.7,
        &Tarnish {
            color: hex(0x6b4d1d),
            share: 0.35,
            size: 2.2,
            dull: 0.25,
        },
    )
}

/// Steel that has glowed often: temper colours from straw over purple to blue, soot and scale.
pub fn hot(ctx: &Ctx) -> Maps {
    let marks = handling(ctx, 90, 0.7);
    let scale_flakes = wear::patches(ctx, 0.7, 0.35, 2);
    let colors = [
        hex(0x8d8c8a),
        hex(0xa58a52),
        hex(0x86553c),
        hex(0x553a58),
        hex(0x3d4f7c),
        hex(0x6d7f8a),
    ];
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let heat = 0.5 + 0.95 * ctx.streaks(p.u, p.v, 2.0, 1.0, 4, 3);
        let place = sat(heat) * (colors.len() - 1) as f32;
        let k = (place as usize).min(colors.len() - 2);
        let mut albedo = mix3(colors[k], colors[k + 1], place - k as f32);
        let line = brushing(ctx, p.u, p.v, 4);
        let flake = scale_flakes(p.u, p.v);
        let grain = ctx.fbm(p.u, p.v, 0.03, 3, 5);
        albedo = scale(albedo, 1.0 + 0.12 * line);
        albedo = mix3(albedo, hex(0x2e2a28), flake * (0.75 + 0.2 * grain));
        Texel {
            albedo: mix3(albedo, hex(0xa9a6a0), 0.5 * marks[i]),
            mask: 1.0,
            height: 0.0008 * line + flake * (0.0016 + 0.001 * grain) - 0.001 * marks[i],
            rough: sat(0.36 - 0.06 * line + 0.36 * flake),
            metal: 1.0 - 0.6 * flake,
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.3)];
    maps
}

/// Pencil lead: graphite pressed and rubbed until it shines.
pub fn graphite(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let marks = handling(ctx, 200, 1.0);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let line = brushing(ctx, p.u, p.v, 5);
        let grain = ctx.fbm(p.u, p.v, 0.04, 3, 6);
        let shiny = smooth(-0.2, 0.5, ctx.fbm(p.u, p.v, 0.6, 3, 7));
        Texel {
            albedo: scale(base, 1.0 + 0.2 * line + 0.15 * grain + 0.4 * marks[i]),
            mask: 1.0,
            height: 0.0014 * grain + 0.0008 * line - 0.0012 * marks[i],
            rough: sat(0.56 - 0.18 * shiny + 0.1 * grain),
            metal: 0.3,
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.4)];
    maps.match_average(base);
    maps
}
