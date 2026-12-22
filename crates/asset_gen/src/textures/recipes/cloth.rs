//! Woven things: bed sheet, denim, sneaker canvas, rain jacket, lamp shade.

use crate::textures::color::{hex, mul, scale, warm};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{mix, mix3, sat, smooth, unit};
use crate::textures::recipe::Ctx;
use crate::textures::wear;
use crate::textures::weave::{Pattern, Strand, Thread, Weave};

/// Threads in the same tone never look all the same.
fn own_tone(s: &Strand, amount: f32) -> f32 {
    1.0 + amount * (unit(s.id.rotate_left(17)) * 2.0 - 1.0) + 0.6 * amount * s.slub
}

/// Light that is lost between the threads. `depth` is how open the cloth is.
fn between(s: &Strand, depth: f32) -> f32 {
    1.0 - depth * s.across.abs().powi(3)
}

/// Percale: thin, tight, a little creased from the night.
pub fn bed_sheet(ctx: &Ctx) -> Maps {
    let thread = Thread {
        pitch: 0.036,
        thick: 0.5,
        uneven: 0.6,
    };
    let weave = Weave::new(ctx, Pattern::Plain, thread, thread);
    let base = ctx.base();
    let lint = wear::lint(ctx, 10, (0.2, 1.1), (0.003, 0.006), 3);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        // Creases: narrow ridges between broad flat areas. Each of them runs out somewhere, or all
        // together would form a net.
        let fold = 1.0 - ctx.fbm(p.u, p.v, 3.4, 3, 4).abs() * 3.2;
        let crease = sat(fold).powi(3) * smooth(-0.05, 0.4, ctx.fbm(p.u, p.v, 2.4, 2, 6));
        let soft = 0.018 * crease + 0.02 * ctx.fbm(p.u, p.v, 5.0, 2, 5);
        let hair = lint[p.y * n + p.x];
        let mut t = Texel {
            mask: 1.0,
            rough: 0.88,
            height: soft + 0.4 * weave.floor(),
            albedo: scale(base, 0.84),
            ao: 0.9,
            ..Texel::default()
        };
        if let Some(s) = weave.at(p.u, p.v) {
            let tone = own_tone(&s, 0.05) * between(&s, 0.14) * (1.0 + 0.05 * s.fibre);
            t.albedo = scale(base, tone);
            // Pressed flat by the iron.
            t.height = soft + 0.5 * s.height + 0.0006 * s.fibre;
            t.ao = 1.0;
        }
        t.albedo = mix3(t.albedo, hex(0x8f96a3), 0.6 * hair);
        t.height += 0.006 * hair;
        t
    });
    maps.cavities = vec![(0.03, 0.2), (0.6, 0.3)];
    maps.threads = weave.periods();
    maps.match_average(base);
    maps
}

/// Denim: indigo warp with a white core over undyed weft, worn pale where it rubs.
pub fn denim(ctx: &Ctx) -> Maps {
    let warp = Thread {
        pitch: 0.043,
        thick: 0.53,
        uneven: 0.5,
    };
    let weft = Thread {
        pitch: 0.054,
        thick: 0.44,
        uneven: 0.35,
    };
    let weave = Weave::new(ctx, Pattern::Twill, warp, weft);
    let base = ctx.base();
    let washed = wear::tarnish(ctx, 3.2, 0.45, 2);
    let lint = wear::lint(ctx, 16, (0.1, 0.9), (0.003, 0.006), 3);
    let mut maps = ctx.maps();
    let n = ctx.n;
    let white = hex(0xd9dadb);
    maps.fill(|p| {
        let fade = washed(p.u, p.v);
        // Washing leaves soft stripes along the warp. Pale lines would look like marble, and where
        // trousers crease and rub, only their shape knows.
        let stripe = ctx.streaks(p.u, p.v, 0.45, 8.0, 3, 4);
        let soft = 0.012 * ctx.fbm(p.u, p.v, 4.0, 2, 5);
        let mut t = Texel {
            mask: 1.0,
            rough: 0.92,
            height: soft + weave.floor(),
            albedo: scale(base, 0.22),
            ao: 0.55,
            ..Texel::default()
        };
        if let Some(s) = weave.at(p.u, p.v) {
            // Cotton is fluffy: single fibres stand off the yarn and blur its outline.
            let fuzz = ctx.streaks(p.u, p.v, 0.012, 0.05, 2, 6);
            let fibre = 1.0 + 0.24 * s.fibre + 0.3 * fuzz;
            t.albedo = if s.warp {
                // The dye never reaches the core of the yarn: rubbed tops turn white.
                let top = (1.0 - s.across * s.across) * s.up;
                let rub = 0.2 + 0.3 * fade + 0.3 * stripe + 0.24 * s.fibre + 0.3 * fuzz;
                let rubbed = sat(top * rub);
                let dye = scale(base, own_tone(&s, 0.26) * fibre);
                mix3(dye, white, rubbed)
            } else {
                scale(white, 1.05 * own_tone(&s, 0.08) * fibre)
            };
            t.albedo = scale(t.albedo, between(&s, 0.42));
            t.height = soft + s.height + 0.0025 * s.fibre + 0.003 * fuzz;
            t.ao = 1.0;
        }
        let hair = lint[p.y * n + p.x];
        t.albedo = mix3(t.albedo, white, 0.6 * hair);
        t.height += 0.006 * hair;
        t
    });
    maps.cavities = vec![(0.03, 0.6), (0.4, 0.25)];
    maps.threads = weave.periods();
    maps.match_average(base);
    maps
}

/// Sneaker canvas: thick, even threads, any colour.
pub fn canvas(ctx: &Ctx) -> Maps {
    let thread = Thread {
        pitch: 0.074,
        thick: 0.49,
        uneven: 0.22,
    };
    let weave = Weave::new(ctx, Pattern::Plain, thread, thread);
    let dirt = wear::patches(ctx, 2.6, 0.3, 2);
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let grubby = dirt(p.u, p.v);
        let soft = 0.012 * ctx.fbm(p.u, p.v, 3.0, 2, 5);
        let mut t = Texel {
            mask: 1.0,
            rough: 0.92,
            height: soft + weave.floor(),
            albedo: [0.25; 3],
            ao: 0.5,
            ..Texel::default()
        };
        if let Some(s) = weave.at(p.u, p.v) {
            let tone = own_tone(&s, 0.07) * between(&s, 0.38) * (1.0 + 0.15 * s.fibre);
            t.albedo = [0.9 * tone; 3];
            // Dust sits where the threads dive under each other.
            let hidden = 1.0 - s.up * (1.0 - s.across * s.across);
            let dust = grubby * (0.25 + 0.6 * hidden);
            t.albedo = mix3(t.albedo, mul(t.albedo, hex(0xd8cbb4)), dust);
            t.height = soft + s.height + 0.0016 * s.fibre;
            t.ao = 1.0;
        }
        t.albedo = t.albedo.map(|c| c.min(1.0));
        t
    });
    maps.cavities = vec![(0.05, 0.55)];
    maps.threads = weave.periods();
    maps
}

/// Rain jacket and backpack: a fine coated weave with a grid of thick threads that stops tears.
pub fn nylon(ctx: &Ctx) -> Maps {
    let thread = Thread {
        pitch: 0.031,
        thick: 0.5,
        uneven: 0.12,
    };
    let weave = Weave::new(ctx, Pattern::Plain, thread, thread);
    // Distance between the thick threads.
    let grid = ctx.tile / (ctx.tile / 0.5).round();
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let line = |x: f32| {
            let d = (x / grid - (x / grid).round()).abs() * grid;
            smooth(0.036, 0.012, d)
        };
        let (a, b) = (line(p.u), line(p.v));
        let rib = a.max(b);
        // Cushions between the ribs, and the crumple of a jacket on the floor.
        let cushion = (p.u / grid * std::f32::consts::PI).sin().abs()
            * (p.v / grid * std::f32::consts::PI).sin().abs();
        let crumple = sat(1.0 - ctx.fbm(p.u, p.v, 2.6, 3, 4).abs() * 4.0).powi(2);
        let soft = 0.02 * crumple + 0.006 * cushion;
        let s = weave.at(p.u, p.v);
        let (h, tone) = s.map_or((weave.floor(), 0.8), |s| {
            (s.height, own_tone(&s, 0.03) * (1.0 + 0.04 * s.fibre))
        });
        Texel {
            mask: 1.0,
            albedo: [(0.93 * tone * (1.0 - 0.06 * rib)).min(1.0); 3],
            // The coating fills the weave half up.
            height: soft + 0.45 * h + 0.011 * rib,
            rough: 0.42 - 0.05 * crumple + 0.06 * (1.0 - tone).abs(),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.05, 0.35)];
    // Only the single threads: fading more would take the grid of ribs along.
    maps.threads = weave.periods();
    maps.threads.truncate(1);
    maps
}

/// Linen on the lamp shade: thick and thin threads, light shines through the holes.
pub fn lamp_shade(ctx: &Ctx) -> Maps {
    let thread = Thread {
        pitch: 0.088,
        thick: 0.42,
        uneven: 0.85,
    };
    let weave = Weave::new(ctx, Pattern::Plain, thread, thread);
    let base = ctx.base();
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let mut t = Texel {
            mask: 1.0,
            rough: 0.92,
            height: weave.floor(),
            // The glue on the plastic foil behind it.
            albedo: scale(base, 1.18),
            ..Texel::default()
        };
        if let Some(s) = weave.at(p.u, p.v) {
            let thick = 1.0 - 0.16 * s.slub;
            let tone = own_tone(&s, 0.08) * between(&s, 0.34) * thick * (1.0 + 0.12 * s.fibre);
            t.albedo = warm(scale(base, tone), 0.6 * s.slub);
            t.height = s.height + 0.0016 * s.fibre;
        }
        t.rough = mix(t.rough, 0.98, 0.3);
        t
    });
    maps.cavities = vec![(0.06, 0.5)];
    maps.threads = weave.periods();
    maps.match_average(base);
    maps
}
