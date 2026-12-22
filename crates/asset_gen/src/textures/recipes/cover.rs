//! What books are bound in: seed 0 is linen, 1 is laminated print, 2 is embossed imitation leather. White;
//! the surface colour dyes them.

use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{cells, mix, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};
use crate::textures::weave::{Pattern, Thread, Weave};

pub fn binding(ctx: &Ctx) -> Maps {
    match ctx.seed {
        0 => linen(ctx),
        1 => laminate(ctx),
        _ => embossed(ctx),
    }
}

fn shelf_wear(ctx: &Ctx, count: usize) -> Vec<f32> {
    wear::scratches(
        ctx,
        &Scratches {
            count,
            length: (0.2, 6.0),
            width: (0.003, 0.014),
            strength: (0.1, 0.8),
            bend: 0.4,
            ..Scratches::default()
        },
        1,
    )
}

fn linen(ctx: &Ctx) -> Maps {
    let thread = |pitch| Thread {
        pitch,
        thick: 0.44,
        uneven: 0.6,
    };
    let weave = Weave::new(ctx, Pattern::Plain, thread(0.052), thread(0.058));
    let marks = shelf_wear(ctx, 240);
    let rubbed = wear::patches(ctx, 6.0, 0.25, 2);
    let dust = wear::specks(ctx, 700, (0.004, 0.014), 0.6, 3);
    let mut maps = ctx.maps();
    let n = ctx.n;
    let floor = weave.floor();
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let old = rubbed(p.u, p.v);
        let mut t = Texel {
            // Starch fills the holes.
            albedo: [0.82; 3],
            mask: 1.0,
            height: 0.35 * floor,
            rough: 0.82,
            ..Texel::default()
        };
        if let Some(s) = weave.at(p.u, p.v) {
            let tone = 0.93 * (1.0 + 0.05 * s.fibre + 0.1 * s.slub - 0.18 * s.across.abs().powi(3));
            t.albedo = [tone.clamp(0.0, 1.0); 3];
            t.height = s.height;
        }
        t.albedo = t
            .albedo
            .map(|c| (c * (1.0 + 0.05 * old + 0.12 * marks[i])).min(1.0));
        t.rough = sat(t.rough - 0.12 * old);
        t.mask = 1.0 - 0.5 * dust[i];
        t
    });
    maps.cavities = vec![(0.03, 0.45)];
    maps.threads = weave.periods();
    maps.relief = 0.7;
    maps
}

fn laminate(ctx: &Ctx) -> Maps {
    let marks = shelf_wear(ctx, 900);
    let creases = wear::scratches(
        ctx,
        &Scratches {
            count: 5,
            length: (0.6, 3.5),
            width: (0.015, 0.05),
            strength: (0.3, 0.9),
            ..Scratches::default()
        },
        2,
    );
    let prints = wear::fingerprints(ctx, 5, 3);
    let dust = wear::specks(ctx, 900, (0.003, 0.011), 0.6, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // The board under the film is not flat.
        let board = ctx.fbm(p.u, p.v, 0.18, 3, 5);
        let dirt = 0.6 * dust[i];
        Texel {
            albedo: [mix(0.94, 1.0, 0.8 * creases[i]); 3],
            mask: (1.0 - 0.7 * creases[i]) * (1.0 - dirt),
            height: 0.0011 * board - 0.0006 * marks[i] - 0.003 * creases[i],
            rough: mix(
                sat(0.24 + 0.2 * marks[i] + 0.16 * prints[i] + 0.4 * creases[i]),
                0.95,
                dirt,
            ),
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps
}

fn embossed(ctx: &Ctx) -> Maps {
    let marks = shelf_wear(ctx, 300);
    let c = cells(ctx.tile, 0.085);
    let k = c as f32 / ctx.tile;
    let salt = ctx.salt();
    let rubbed = wear::patches(ctx, 5.0, 0.3, 2);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let push = 0.8 * ctx.fbm(p.u, p.v, 0.3, 2, 3);
        let cell = worley(p.u * k + push, p.v * k - push, c, c, salt);
        let pebble = smooth(0.0, 0.4, cell.f2 - cell.f1) * (1.0 - 0.4 * cell.f1);
        let old = rubbed(p.u, p.v);
        Texel {
            albedo: [(0.8 + 0.18 * pebble + 0.05 * old * pebble + 0.1 * marks[i]).min(1.0); 3],
            mask: 1.0,
            height: 0.0065 * pebble - 0.0016 * marks[i],
            rough: sat(0.58 - 0.12 * pebble - 0.1 * old + 0.15 * marks[i]),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.4)];
    maps
}
