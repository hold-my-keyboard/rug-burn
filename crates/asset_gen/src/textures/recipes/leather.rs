//! Leather: folded skin with pores, polished on the high spots.

use crate::textures::color::{mul, scale, warm};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{cells, mix3, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};

pub fn leather(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let salt = ctx.salt();
    let grid = |size: f32| {
        let c = cells(ctx.tile, size);
        (c, c as f32 / ctx.tile)
    };
    let (big, small) = (grid(0.24), grid(0.095));
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 120,
            length: (0.2, 3.4),
            width: (0.004, 0.018),
            strength: (0.15, 0.8),
            bend: 0.5,
            ..Scratches::default()
        },
        1,
    );
    let pores = wear::specks(ctx, 2600, (0.004, 0.011), 0.9, 2);
    let creases = wear::scratches(
        ctx,
        &Scratches {
            count: 34,
            length: (1.0, 5.0),
            width: (0.02, 0.05),
            strength: (0.3, 0.9),
            bend: 0.9,
            ..Scratches::default()
        },
        3,
    );
    let dry = wear::patches(ctx, 3.0, 0.35, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // Skin stretches: its cells are longer in one place, wider in another.
        let push = 1.5 * ctx.fbm(p.u, p.v, 1.1, 3, 5);
        let pull = 1.5 * ctx.fbm(p.u, p.v, 0.9, 3, 6);
        let cell = |g: (u32, f32), seed: u32| {
            worley(p.u * g.1 + push, p.v * g.1 + pull, g.0, g.0, salt ^ seed)
        };
        let (a, b) = (cell(big, 1), cell(small, 2));
        let fold = smooth(0.0, 0.34, a.f2 - a.f1);
        let grain = smooth(0.0, 0.42, b.f2 - b.f1);
        // The tops are domed, not flat.
        let dome = 1.0 - smooth(0.0, 0.9, b.f1);
        let height = 0.011 * fold + 0.0065 * grain + 0.004 * dome
            - 0.008 * pores[i]
            - 0.012 * creases[i]
            - 0.002 * marks[i];
        let top = fold * grain;
        let old = dry(p.u, p.v);
        // Wax and dirt darken the folds, use polishes and bleaches the tops.
        let mut albedo = scale(base, 0.62 + 0.42 * top + 0.05 * (b.id - 0.5));
        albedo = warm(albedo, 0.7 * ctx.fbm(p.u, p.v, 2.4, 3, 7));
        albedo = mix3(
            albedo,
            mul(scale(base, 1.55), [1.0, 1.06, 1.12]),
            0.25 * old * top,
        );
        albedo = mix3(albedo, scale(base, 1.9), 0.4 * marks[i]);
        albedo = scale(albedo, 1.0 - 0.3 * creases[i] - 0.4 * pores[i]);
        Texel {
            albedo: albedo.map(|c| c.min(1.0)),
            mask: 1.0,
            height,
            rough: sat(0.66 - 0.17 * top + 0.12 * old + 0.12 * marks[i]),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.45), (0.15, 0.3)];
    maps.match_average(base);
    maps
}
