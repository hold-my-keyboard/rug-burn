//! Paint: car lacquer, enamel on sheet metal, brushed paint on wood, pencils, window blinds.

use crate::look::look;
use crate::surface::Surface;
use crate::textures::color::{hex, mul, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{cells, mix, mix3, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};
use std::f32::consts::FRAC_PI_2;

/// The skin of sprayed lacquer: "orange peel", dimples about a millimetre and a half wide.
fn orange_peel(ctx: &Ctx, u: f32, v: f32, seed: u32) -> f32 {
    0.7 * ctx.fbm(u, v, 0.2, 2, seed) + 0.5 * ctx.fbm(u, v, 0.075, 2, seed ^ 1)
}

/// Dust and lint on top of a glossy paint.
fn settle(t: &mut Texel, dirt: f32) {
    t.albedo = mix3(t.albedo, hex(0xa39c91), dirt);
    t.mask *= 1.0 - dirt;
    t.metal *= 1.0 - dirt;
    t.rough = mix(t.rough, 0.95, dirt);
    t.height += 0.0012 * dirt;
}

/// Car lacquer. White here, tinted by the paint job. Roughness is that of the glossy skin; the flakes
/// under it belong to the shader.
pub fn lacquer(ctx: &Ctx) -> Maps {
    let metallic = look(Surface::new(ctx.kind)).metallic;
    // Wiping with a dry cloth leaves fine swirls that only show around highlights.
    let swirls = wear::scratches(
        ctx,
        &Scratches {
            count: 1300,
            length: (0.2, 2.8),
            width: (0.0013, 0.003),
            strength: (0.05, 0.55),
            bend: 1.1,
            ..Scratches::default()
        },
        1,
    );
    let deep = wear::scratches(
        ctx,
        &Scratches {
            count: 7,
            length: (0.15, 1.4),
            width: (0.003, 0.007),
            strength: (0.4, 0.9),
            ..Scratches::default()
        },
        2,
    );
    let chips = wear::specks(ctx, 9, (0.006, 0.026), 0.12, 3);
    let dust = wear::specks(ctx, 170, (0.002, 0.008), 0.6, 4);
    let lint = wear::lint(ctx, 2, (0.15, 0.6), (0.0018, 0.0035), 5);
    let prints = wear::fingerprints(ctx, 1, 6);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let peel = orange_peel(ctx, p.u, p.v, 7);
        let chip = smooth(0.25, 0.4, chips[i]);
        let mut t = Texel {
            albedo: [0.96; 3],
            mask: 1.0,
            height: 0.00035 * peel - 0.00006 * swirls[i] - 0.0008 * deep[i] - 0.0022 * chip,
            rough: sat(0.07 + 0.14 * swirls[i] + 0.25 * deep[i] + 0.12 * prints[i]),
            metal: metallic,
            ..Texel::default()
        };
        // Grey primer in the chips.
        t.albedo = mix3(t.albedo, hex(0x85878a), chip);
        t.mask = 1.0 - chip;
        t.metal *= 1.0 - chip;
        t.rough = mix(t.rough, 0.7, chip);
        settle(&mut t, sat(0.7 * dust[i] + 0.6 * lint[i]));
        t
    });
    maps.cavities.clear();
    maps
}

/// Enamel baked on sheet metal: thick, glassy, with chips down to the steel.
pub fn enamel(ctx: &Ctx) -> Maps {
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 260,
            length: (0.1, 3.0),
            width: (0.0025, 0.007),
            strength: (0.1, 0.7),
            bend: 0.5,
            ..Scratches::default()
        },
        1,
    );
    let chips = wear::specks(ctx, 16, (0.02, 0.12), 0.25, 2);
    let dust = wear::specks(ctx, 420, (0.003, 0.012), 0.6, 3);
    let prints = wear::fingerprints(ctx, 2, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let peel = orange_peel(ctx, p.u, p.v, 5);
        let ragged = chips[i] + 0.2 * ctx.fbm(p.u, p.v, 0.03, 3, 6) * smooth(0.02, 0.2, chips[i]);
        let chip = smooth(0.42, 0.55, ragged);
        // A dark rim where the enamel lifted and rust began.
        let rim = smooth(0.12, 0.42, ragged) * (1.0 - chip);
        let rust = smooth(-0.1, 0.5, ctx.fbm(p.u, p.v, 0.06, 3, 7));
        let mut t = Texel {
            albedo: scale([0.95; 3], 1.0 - 0.45 * rim),
            mask: 1.0 - chip,
            height: 0.0006 * peel - 0.0005 * marks[i] - 0.009 * chip,
            rough: sat(0.13 + 0.25 * marks[i] + 0.14 * prints[i] + 0.2 * rim),
            metal: 0.0,
            ..Texel::default()
        };
        let steel = mix3(hex(0x6d6e70), hex(0x6a3b22), 0.8 * rust);
        t.albedo = mix3(t.albedo, steel, chip);
        t.rough = mix(t.rough, 0.45 + 0.4 * rust, chip);
        t.metal = chip * (1.0 - 0.8 * rust);
        settle(&mut t, 0.7 * dust[i]);
        t
    });
    maps.cavities = vec![(0.04, 0.4)];
    maps
}

/// Marks of a paint brush along V: ridges of single bristles, with places where the brush was set down.
fn bristles(ctx: &Ctx, u: f32, v: f32, seed: u32) -> f32 {
    let wander = 0.25 * ctx.streaks(u, v, 5.0, 14.0, 2, seed ^ 9);
    0.6 * ctx.streaks(u + wander, v, 0.05, 6.0, 2, seed)
        + 0.5 * ctx.streaks(u + wander, v, 0.17, 11.0, 2, seed ^ 1)
}

struct WoodPaint {
    base: [f32; 3],
    /// Chips per square metre and their radius. The texture knows nothing about edges, where paint
    /// really comes off, so in the middle of a face there may only be a few small ones; the worn edges
    /// are the shader's.
    chips: f32,
    chip: (f32, f32),
    rough: f32,
}

fn painted(ctx: &Ctx, w: &WoodPaint, extra: impl Fn(f32, f32, &mut Texel) + Sync) -> Maps {
    let area = (ctx.tile / 100.0).powi(2);
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: (900.0 * area) as usize,
            length: (0.4, 9.0),
            width: (0.006, 0.02),
            strength: (0.15, 0.8),
            ..Scratches::default()
        },
        1,
    );
    let chips = wear::specks(ctx, (w.chips * area) as usize, w.chip, 0.3, 2);
    let dents = wear::specks(ctx, (110.0 * area) as usize, (0.1, 0.5), 1.0, 3);
    let dust = wear::specks(ctx, (9000.0 * area) as usize, (0.006, 0.03), 0.6, 4);
    let grubby = wear::patches(ctx, 11.0, 0.25, 5);
    let mut maps = ctx.maps();
    let n = ctx.n;
    let (primer, wood) = (hex(0xd9d5c8), hex(0xb98f5c));
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let brush = bristles(ctx, p.u, p.v, 6);
        // The grain of the board under the paint never fills up completely.
        let grain = ctx.streaks(p.u, p.v, 0.11, 7.0, 3, 7);
        let old = grubby(p.u, p.v);
        let ragged =
            chips[i] + 0.25 * ctx.streaks(p.u, p.v, 0.09, 0.3, 3, 8) * smooth(0.02, 0.2, chips[i]);
        let first = smooth(0.3, 0.38, ragged);
        let second = smooth(0.52, 0.62, ragged);
        let mut t = Texel {
            albedo: scale(w.base, 1.0 + 0.012 * brush),
            mask: 1.0,
            height: 0.0035 * brush + 0.0025 * grain
                - 0.0025 * marks[i]
                - 0.02 * dents[i]
                - 0.007 * first
                - 0.01 * second,
            rough: sat(w.rough + 0.03 * brush + 0.08 * old + 0.18 * marks[i]),
            ..Texel::default()
        };
        t.albedo = mix3(
            t.albedo,
            mul(t.albedo, [0.84, 0.8, 0.72]),
            0.4 * old + 0.35 * marks[i],
        );
        // Two coats: primer shows at the edge of a chip, wood in its middle.
        t.albedo = mix3(t.albedo, primer, first);
        t.albedo = mix3(t.albedo, scale(wood, 1.0 + 0.4 * grain), second);
        t.mask = 1.0 - first;
        t.rough = mix(t.rough, 0.8, first);
        extra(p.u, p.v, &mut t);
        let dirt = 0.6 * dust[i];
        t.albedo = mix3(t.albedo, hex(0xa39c91), dirt);
        t.mask *= 1.0 - dirt;
        t.rough = mix(t.rough, 0.95, dirt);
        t
    });
    maps.cavities = vec![(0.08, 0.45)];
    maps
}

/// Toy blocks, shelves, frames: two coats by hand, any colour.
pub fn wood(ctx: &Ctx) -> Maps {
    let w = WoodPaint {
        base: [0.95; 3],
        chips: 24.0,
        chip: (0.03, 0.13),
        rough: 0.38,
    };
    painted(ctx, &w, |_, _, _| {})
}

/// The skirting board. V runs along the wall and U = 0 is the floor, so it is scuffed at the bottom.
/// Boards are lower than the tile; the upper part of the picture is never seen.
pub fn baseboard(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let w = WoodPaint {
        base,
        chips: 40.0,
        chip: (0.04, 0.2),
        rough: 0.31,
    };
    // Black lines from shoes, vacuum cleaners and small cars.
    let kicks = wear::scratches(
        ctx,
        &Scratches {
            count: 420,
            length: (0.6, 9.0),
            width: (0.02, 0.12),
            strength: (0.2, 0.9),
            direction: Some((FRAC_PI_2, 0.12)),
            bend: 0.1,
        },
        11,
    );
    let n = ctx.n;
    let px = ctx.px();
    let mut maps = painted(ctx, &w, |u, v, t| {
        let i = (v / px) as usize * n + (u / px) as usize;
        let low = smooth(4.5, 0.6, u);
        let kick = kicks[i] * low;
        t.albedo = mix3(t.albedo, hex(0x4a4742), 0.55 * kick);
        t.rough = sat(t.rough + 0.2 * kick);
        // Dirt creeps up from the gap at the floor.
        let edge = 0.9 + 0.5 * ctx.streaks(u, v, 6.0, 2.5, 3, 12);
        let grime = smooth(edge, 0.0, u);
        t.albedo = mix3(t.albedo, mul(t.albedo, hex(0x8d7f68)), 0.8 * grime);
        t.rough = mix(t.rough, 0.85, 0.7 * grime);
    });
    maps.match_average(base);
    maps
}

/// Pencils: thick glossy lacquer with bite marks. Everybody has done it.
pub fn pencil(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 420,
            length: (0.05, 2.0),
            width: (0.002, 0.008),
            strength: (0.15, 0.8),
            ..Scratches::default()
        },
        1,
    );
    let bites = wear::specks(ctx, 26, (0.05, 0.16), 1.0, 2);
    let c = cells(ctx.tile, 0.09);
    let k = c as f32 / ctx.tile;
    let mut maps = ctx.maps();
    let n = ctx.n;
    let wood = hex(0xcaa070);
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // The lacquer cracks around a bite.
        let cell = worley(p.u * k, p.v * k, c, c, 3);
        let crack = smooth(0.07, 0.01, cell.f2 - cell.f1) * smooth(0.25, 0.6, bites[i]);
        let line = ctx.streaks(p.u, p.v, 0.06, 5.0, 2, 4);
        Texel {
            albedo: mix3(
                scale(base, 1.0 + 0.03 * line - 0.12 * bites[i]),
                wood,
                sat(0.8 * crack + 0.5 * marks[i]),
            ),
            mask: 1.0 - sat(crack + 0.6 * marks[i]),
            height: 0.0012 * line - 0.024 * bites[i] - 0.004 * crack - 0.001 * marks[i],
            rough: sat(0.2 + 0.05 * line + 0.35 * marks[i] + 0.4 * crack + 0.1 * bites[i]),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.06, 0.4)];
    maps.match_average(base);
    maps
}

/// Slats of the blind: painted metal that nobody ever dusts. V runs along the slat.
pub fn slat(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let dust = wear::specks(ctx, 5200, (0.006, 0.03), 0.7, 1);
    let lint = wear::lint(ctx, 60, (0.2, 1.4), (0.005, 0.01), 2);
    let wiped = wear::scratches(
        ctx,
        &Scratches {
            count: 60,
            length: (3.0, 20.0),
            width: (0.1, 0.7),
            strength: (0.3, 0.9),
            direction: Some((FRAC_PI_2, 0.08)),
            bend: 0.1,
        },
        3,
    );
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let peel = orange_peel(ctx, p.u, p.v, 4);
        let film = sat(0.5 + 0.5 * ctx.fbm(p.u, p.v, 5.0, 4, 5) - 0.6 * wiped[i]);
        let grains = sat(dust[i] + 0.8 * lint[i]);
        let mut albedo = mix3(base, mul(base, hex(0xc9c0b0)), 0.55 * film);
        albedo = mix3(albedo, hex(0xa59d91), 0.6 * grains);
        Texel {
            albedo,
            mask: 1.0 - 0.6 * grains,
            height: 0.0008 * peel + 0.004 * grains + 0.001 * film,
            rough: sat(0.4 + 0.3 * film + 0.4 * grains),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.04, 0.3)];
    maps.match_average(base);
    maps
}
