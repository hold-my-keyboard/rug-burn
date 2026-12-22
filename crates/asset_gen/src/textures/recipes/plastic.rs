//! Moulded plastics: what the toys are made of. White here; the surface colour tints them.

use crate::textures::color::{hex, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{cells, mix, mix3, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};
use std::f32::consts::FRAC_PI_2;

/// Marks on a plastic part that has been played with.
struct Handled {
    fine: Vec<f32>,
    coarse: Vec<f32>,
    rubbed: Vec<f32>,
    dust: Vec<f32>,
    lint: Vec<f32>,
    prints: Vec<f32>,
}

impl Handled {
    /// Counts are per 100 square centimetres at `amount` 1.
    fn new(ctx: &Ctx, amount: f32, prints: f32) -> Self {
        let area = (ctx.tile / 10.0).powi(2);
        let count = |per_area: f32| (per_area * area * amount).round() as usize;
        Self {
            fine: wear::scratches(
                ctx,
                &Scratches {
                    count: count(420.0),
                    length: (0.1, 3.2),
                    width: (0.0016, 0.005),
                    strength: (0.1, 0.8),
                    bend: 0.35,
                    ..Scratches::default()
                },
                1,
            ),
            coarse: wear::scratches(
                ctx,
                &Scratches {
                    count: count(14.0),
                    length: (0.2, 2.4),
                    width: (0.006, 0.018),
                    strength: (0.4, 1.0),
                    bend: 0.4,
                    ..Scratches::default()
                },
                2,
            ),
            rubbed: wear::scuffs(ctx, count(5.0), (0.8, 3.0), (0.15, 0.7), 3),
            dust: wear::specks(ctx, count(420.0), (0.0025, 0.012), 0.6, 4),
            lint: wear::lint(ctx, count(7.0), (0.12, 0.9), (0.0022, 0.0045), 5),
            prints: wear::fingerprints(ctx, (prints * area).round() as usize, 6),
        }
    }

    /// Puts the marks on a texel. `whitening` is how pale the plastic turns where it is hurt.
    fn apply(&self, i: usize, t: &mut Texel, whitening: f32) {
        let (fine, coarse, rub) = (self.fine[i], self.coarse[i], self.rubbed[i]);
        t.height -= 0.0002 * fine + 0.0016 * coarse + 0.0002 * rub;
        t.rough = sat(t.rough + 0.14 * fine + 0.24 * coarse + 0.2 * rub + 0.09 * self.prints[i]);
        let hurt = sat(0.35 * fine + 0.7 * coarse + 0.45 * rub) * whitening;
        t.albedo = mix3(t.albedo, [0.95, 0.95, 0.95], hurt);
        // Scratched plastic is paler than its pigment.
        t.mask *= 1.0 - 0.45 * hurt;
        let dirt = sat(0.75 * self.dust[i] + 0.65 * self.lint[i]);
        t.albedo = mix3(t.albedo, hex(0xa8a29a), dirt);
        t.mask *= 1.0 - dirt;
        t.rough = mix(t.rough, 0.95, dirt);
        t.height += 0.0016 * dirt;
    }
}

/// Injection-moulded ABS: smooth, with the faint matt grain of the mould and flow marks.
pub fn color(ctx: &Ctx) -> Maps {
    let marks = Handled::new(ctx, 1.0, 1.6);
    let matt = wear::patches(ctx, 2.6, 0.45, 11);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        // Spark-eroded moulds leave a fine irregular grain.
        let grain = ctx.fbm(u, v, 0.032, 2, 12);
        // The melt cools unevenly: broad, very shallow waves.
        let sink = ctx.fbm(u, v, 2.4, 2, 13);
        let flow = ctx.fbm(u + 0.6 * sink, v, 0.9, 4, 14);
        let cloud = matt(u, v);
        let mut t = Texel {
            albedo: [0.955 * (1.0 + 0.018 * flow); 3],
            mask: 1.0,
            height: 0.00055 * grain * (0.5 + 0.7 * cloud) + 0.0035 * sink,
            rough: 0.24 + 0.13 * cloud + 0.03 * flow,
            ..Texel::default()
        };
        marks.apply(p.y * n + p.x, &mut t, 0.35);
        t
    });
    maps.cavities.clear();
    maps
}

/// Black moulded nylon with the fine matt grain of car bumpers. Flat on purpose: a deeper grain catches
/// the light on the side faces of thin parts and then looks like leather or wood.
pub fn black(ctx: &Ctx) -> Maps {
    let marks = Handled::new(ctx, 1.1, 1.0);
    let worn = wear::patches(ctx, 1.8, 0.3, 11);
    let c = cells(ctx.tile, 0.045);
    let k = c as f32 / ctx.tile;
    let seed = ctx.salt();
    let base = ctx.base();
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let push = 0.6 * ctx.fbm(u, v, 0.1, 2, 12);
        let cell = worley(u * k + push, v * k - push, c, c, seed);
        // Flat-topped pebbles with narrow valleys between them.
        let pebble = smooth(0.02, 0.3, cell.f2 - cell.f1);
        let fine = ctx.fbm(u, v, 0.02, 2, 13);
        let shiny = worn(u, v);
        let mut t = Texel {
            albedo: scale(base, mix(0.9, 1.02, pebble) * (1.0 + 0.04 * fine)),
            mask: 1.0,
            height: 0.0011 * pebble + 0.0003 * (cell.id - 0.5) + 0.0002 * fine,
            // The tops get polished by handling, the valleys stay matt.
            rough: 0.6 - 0.05 * pebble - 0.11 * shiny * pebble + 0.03 * fine,
            ..Texel::default()
        };
        marks.apply(p.y * n + p.x, &mut t, 0.1);
        t
    });
    maps.cavities = vec![(0.02, 0.25)];
    maps.match_average(base);
    maps
}

/// Glossy interlocking bricks: nearly a mirror when new, dulled by a thousand rebuilds.
pub fn brick(ctx: &Ctx) -> Maps {
    let marks = Handled::new(ctx, 1.5, 2.2);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let sink = ctx.fbm(u, v, 1.6, 2, 13);
        let haze = ctx.fbm(u, v, 1.1, 4, 14);
        let mut t = Texel {
            albedo: [0.96 * (1.0 + 0.012 * haze); 3],
            mask: 1.0,
            height: 0.0026 * sink,
            rough: 0.15 + 0.06 * smooth(-0.2, 0.6, haze),
            ..Texel::default()
        };
        marks.apply(p.y * n + p.x, &mut t, 0.4);
        t
    });
    maps.cavities.clear();
    maps
}

/// Stunt track: glossy, with grey-white lines worn in by hundreds of toy wheels along V.
pub fn track(ctx: &Ctx) -> Maps {
    let marks = Handled::new(ctx, 0.8, 0.35);
    let runs = wear::scratches(
        ctx,
        &Scratches {
            count: 1500,
            length: (1.5, 15.0),
            width: (0.003, 0.012),
            strength: (0.1, 0.9),
            direction: Some((FRAC_PI_2, 0.045)),
            bend: 0.05,
        },
        21,
    );
    let gouges = wear::scratches(
        ctx,
        &Scratches {
            count: 46,
            length: (0.4, 7.0),
            width: (0.008, 0.028),
            strength: (0.3, 0.9),
            direction: Some((FRAC_PI_2, 0.16)),
            bend: 0.12,
        },
        22,
    );
    let base = ctx.base();
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let i = p.y * n + p.x;
        let sink = ctx.fbm(u, v, 3.0, 2, 13);
        // Bands where wheels usually run are duller than the rest.
        let lane = smooth(-0.25, 0.4, ctx.streaks(u, v, 1.7, 16.0, 3, 14));
        let (run, gouge) = (runs[i] * (0.45 + 0.75 * lane), gouges[i]);
        let mut t = Texel {
            albedo: scale(base, 1.0 + 0.03 * ctx.fbm(u, v, 5.0, 3, 15)),
            mask: 1.0,
            height: 0.004 * sink - 0.0005 * run - 0.004 * gouge,
            rough: sat(0.17 + 0.1 * lane + 0.24 * run + 0.4 * gouge),
            ..Texel::default()
        };
        let pale = sat(0.26 * run + 0.5 * gouge);
        t.albedo = mix3(t.albedo, [0.95, 0.5, 0.3], pale);
        // Rubber from the tyres stays behind as grey bloom.
        let rubber = lane * smooth(0.0, 0.7, ctx.streaks(u, v, 0.35, 7.0, 4, 16));
        t.albedo = mix3(t.albedo, scale(t.albedo, 0.72), 0.4 * rubber);
        t.rough = sat(t.rough + 0.12 * rubber);
        marks.apply(i, &mut t, 0.4);
        t
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

/// Storage boxes: milky polypropylene, frosted by the mould, scratched by everything that lived in it.
pub fn bin(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let marks = Handled::new(ctx, 0.35, 0.3);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let (u, v) = (p.u, p.v);
        let frost = ctx.fbm(u, v, 0.04, 2, 11);
        // Lines where the melt flowed around corners.
        let bend = 1.6 * ctx.fbm(u, v, 9.0, 2, 12);
        let flow = ctx.streaks(u + bend, v, 0.9, 13.0, 3, 13);
        let sink = ctx.fbm(u, v, 6.0, 2, 14);
        let mut t = Texel {
            albedo: scale(base, 1.0 + 0.035 * flow + 0.012 * frost),
            mask: 1.0,
            height: 0.0011 * frost + 0.006 * sink + 0.001 * flow,
            rough: 0.36 + 0.05 * frost + 0.04 * flow,
            ..Texel::default()
        };
        marks.apply(p.y * n + p.x, &mut t, 0.5);
        t
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}
