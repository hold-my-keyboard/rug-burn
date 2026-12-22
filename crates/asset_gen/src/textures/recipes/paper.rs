//! Paper and cardboard.

use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::rect;
use crate::textures::color::{hex, mul, scale, warm};
use crate::textures::ink::Ink;
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{Rng, mix3, sat, smooth, unit};
use crate::textures::raster::{Piece, lines, polyline};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};
use std::f32::consts::{PI, TAU};

/// Distance between the waves inside corrugated board.
const FLUTE: f32 = 0.64;

/// Short fibres pressed into a sheet. `count` per square centimetre.
fn fibres(ctx: &Ctx, count: f32, length: (f32, f32), width: (f32, f32), seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(ctx.salt() ^ seed);
    let mut pieces: Vec<Piece> = Vec::new();
    for id in 0..(count * ctx.tile * ctx.tile) as usize {
        let long = rng.range(length.0, length.1);
        let half = 0.5 * rng.range(width.0, width.1);
        let strength = rng.range(0.2, 1.0);
        // The web of the machine runs along V, so fibres lie that way more often.
        let mut angle = PI * 0.5 + 0.8 * rng.gauss();
        let turn = 0.35 * rng.gauss();
        let mut at = [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)];
        polyline(&mut pieces, id as u32, 5, |i| {
            if i > 0 {
                angle += turn;
                at[0] += angle.cos() * long / 4.0;
                at[1] += angle.sin() * long / 4.0;
            }
            [at[0], at[1], strength, half]
        });
    }
    lines(ctx.n, ctx.tile, &pieces)
}

/// The outside of a moving box: kraft paper over waves that show through, dented and scuffed. The
/// waves run along V.
pub fn cardboard(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let light = fibres(ctx, 34.0, (0.08, 0.5), (0.006, 0.02), 1);
    let dark = fibres(ctx, 16.0, (0.06, 0.35), (0.006, 0.018), 2);
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 160,
            length: (0.5, 9.0),
            width: (0.01, 0.04),
            strength: (0.2, 0.9),
            ..Scratches::default()
        },
        3,
    );
    let dents = wear::specks(ctx, 22, (0.15, 0.7), 1.0, 4);
    let scuffed = wear::scuffs(ctx, 16, (1.0, 5.0), (0.3, 1.2), 5);
    let stained = wear::patches(ctx, 9.0, 0.08, 6);
    let waves = (ctx.tile / FLUTE).round();
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let wave = (p.u / ctx.tile * waves * TAU).cos();
        let press = 0.7 + 0.5 * ctx.fbm(p.u, p.v, 6.0, 3, 7);
        let cloud = ctx.streaks(p.u, p.v, 0.4, 0.9, 4, 8);
        let fine = ctx.fbm(p.u, p.v, 0.045, 2, 9);
        let stain = stained(p.u, p.v);
        // A stain is darkest at its rim, where the water stopped.
        let rim = smooth(0.0, 0.3, stain) * smooth(0.95, 0.35, stain);
        let mut albedo = scale(
            base,
            1.0 + 0.07 * cloud + 0.05 * fine + 0.022 * wave * press,
        );
        albedo = warm(albedo, 0.5 * cloud);
        albedo = mix3(albedo, scale(base, 1.45), 0.42 * light[i]);
        albedo = mix3(albedo, scale(base, 0.55), 0.38 * dark[i]);
        albedo = mix3(albedo, scale(base, 0.75), 0.35 * rim + 0.12 * stain);
        albedo = mix3(
            albedo,
            scale(base, 1.35),
            0.4 * marks[i] + 0.35 * scuffed[i],
        );
        Texel {
            albedo: albedo.map(|c| c.min(1.0)),
            mask: 1.0,
            height: 0.0085 * wave * press + 0.0012 * light[i] + 0.0012 * fine
                - 0.06 * dents[i]
                - 0.005 * marks[i],
            rough: sat(0.86 - 0.05 * light[i] + 0.06 * scuffed[i]),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.06, 0.3)];
    maps.match_average(base);
    maps
}

/// A block of pages seen from the side. The pages run along V.
pub fn page_edges(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    // About two hundred micrometres per page here, so they can still be told apart.
    let pages = (ctx.tile / 0.021).round();
    let bundles = (ctx.tile / 0.3).round();
    let salt = ctx.salt();
    let thumbed = wear::patches(ctx, 3.4, 0.3, 1);
    let specks = wear::specks(ctx, 700, (0.004, 0.016), 0.6, 2);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // Pages lie in waves, more so where the book got damp once.
        let wave = 0.05 * ctx.streaks(p.u, p.v, 1.2, 5.0, 2, 3)
            + 0.012 * ctx.streaks(p.u, p.v, 0.12, 2.0, 2, 4);
        let u = (p.u + wave).rem_euclid(ctx.tile);
        let x = u / ctx.tile * pages;
        let page = x.floor();
        let own = unit(crate::textures::noise::hash2(page as i32, 1, salt));
        // Each was cut a little longer or shorter and is lit on one side.
        let side = (x - page) * 2.0 - 1.0;
        let gap = smooth(0.5, 1.0, side.abs());
        let bundle = u / ctx.tile * bundles;
        // Sheets are sewn in bundles; a slightly wider gap shows where two of them meet.
        let fold = smooth(0.05, 0.0, (bundle - bundle.round()).abs())
            * smooth(
                0.2,
                0.8,
                unit(crate::textures::noise::hash2(
                    bundle.round() as i32 % bundles as i32,
                    2,
                    salt,
                )),
            );
        let dirt = thumbed(p.u, p.v);
        let mut albedo = scale(
            base,
            (0.9 + 0.2 * own) * (1.0 - 0.3 * gap) * (1.0 - 0.1 * fold),
        );
        albedo = mix3(albedo, mul(albedo, [0.86, 0.78, 0.64]), 0.6 * dirt);
        albedo = mix3(albedo, hex(0x8c7a5c), 0.5 * specks[i]);
        Texel {
            albedo: albedo.map(|c| c.min(1.0)),
            mask: 1.0,
            height: 0.007 * (own - 0.5) - 0.005 * gap - 0.004 * fold,
            rough: 0.9 - 0.05 * dirt,
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.03, 0.35)];
    maps.match_average(base);
    maps
}

/// The three papers of a school bag.
fn ruling(ctx: &Ctx) -> Option<Canvas> {
    let tile = ctx.tile;
    let mut c = Canvas::new([tile, tile], ctx.n as f32 / tile).wrapping();
    match ctx.seed {
        0 => return None,
        1 => {
            // Lines 7.5 mm apart and the margin.
            for i in 0..28 {
                c.fill(&rect(0.0, 0.75 * i as f32 + 0.36, tile, 0.026), 0x8ba6c9);
            }
            c.fill(&rect(2.6, 0.0, 0.03, tile), 0xcf6a68);
        }
        _ => {
            for i in 0..42 {
                let at = 0.5 * i as f32 + 0.24;
                c.fill(&rect(0.0, at, tile, 0.018), 0x9db4cf);
                c.fill(&rect(at, 0.0, 0.018, tile), 0x9db4cf);
            }
        }
    }
    Some(c)
}

/// Writing paper: seed 0 is blank, 1 is ruled, 2 is squared.
pub fn sheet(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let ruling = ruling(ctx);
    let ink = Ink {
        rough: 0.88,
        metal: 0.0,
        thick: 0.0,
        sheer: 0.4,
    };
    let light = fibres(ctx, 60.0, (0.04, 0.22), (0.0025, 0.006), 1);
    let creases = wear::scratches(
        ctx,
        &Scratches {
            count: 7,
            length: (1.5, 9.0),
            width: (0.03, 0.08),
            strength: (0.15, 0.6),
            bend: 0.4,
            ..Scratches::default()
        },
        2,
    );
    let specks = wear::specks(ctx, 260, (0.003, 0.012), 0.7, 3);
    let thumbed = wear::patches(ctx, 6.0, 0.14, 4);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // Held against the light, paper is cloudy.
        let cloud = ctx.fbm(p.u, p.v, 0.6, 4, 5);
        let felt = ctx.fbm(p.u, p.v, 0.05, 3, 6);
        let wave = ctx.fbm(p.u, p.v, 8.0, 2, 7);
        let old = thumbed(p.u, p.v);
        let mut t = Texel {
            albedo: scale(base, 1.0 + 0.012 * cloud + 0.014 * felt),
            mask: 1.0,
            height: 0.0012 * felt + 0.0008 * light[i] + 0.03 * wave - 0.008 * creases[i],
            rough: 0.9 - 0.06 * old,
            ..Texel::default()
        };
        if let Some(sheet) = &ruling {
            // The pen of the ruling machine skips on the fibres.
            ink.print(&mut t, sheet, p.x, p.y, sat(0.86 + 0.5 * felt));
        }
        t.albedo = mix3(
            t.albedo,
            mul(t.albedo, [0.93, 0.9, 0.84]),
            0.5 * old + 0.4 * creases[i],
        );
        t.albedo = mix3(t.albedo, hex(0x8f7f66), 0.45 * specks[i]);
        t
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

/// Card: smooth, white, with the faint cloudiness of pulp and edges that have been held.
pub fn card(ctx: &Ctx) -> Maps {
    let scuffs = wear::scratches(
        ctx,
        &Scratches {
            count: 260,
            length: (0.3, 4.0),
            width: (0.004, 0.012),
            strength: (0.05, 0.5),
            bend: 0.6,
            ..Scratches::default()
        },
        1,
    );
    let prints = wear::fingerprints(ctx, 9, 2);
    let base = ctx.base();
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let cloud = ctx.fbm(p.u, p.v, 0.9, 3, 3);
        let grain = ctx.fbm(p.u, p.v, 0.03, 2, 4);
        Texel {
            albedo: scale(
                base,
                1.0 + 0.012 * cloud + 0.014 * grain - 0.035 * scuffs[i],
            ),
            mask: 1.0,
            height: 0.0006 * grain + 0.0012 * cloud - 0.0005 * scuffs[i],
            rough: sat(ctx.rough()
                + 0.03 * cloud
                + 0.05 * grain
                + 0.14 * scuffs[i]
                + 0.1 * prints[i]),
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps
}
