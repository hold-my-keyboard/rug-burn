//! Glass, lenses, mirrors, liquids and things that glow.

use crate::textures::color::{hex, mul, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{Rng, cells, mix, mix3, sat, smooth, worley};
use crate::textures::recipe::Ctx;
use crate::textures::wear::{self, Scratches};
use std::f32::consts::{PI, TAU};

/// A clean pane that somebody touched, wiped and forgot. Smears live in the roughness.
fn pane(ctx: &Ctx, prints: usize, drops: usize, scratches: usize) -> Maps {
    let base = ctx.base();
    let rough = ctx.rough();
    let big = ctx.tile > 20.0;
    // Wide arcs of a cloth.
    let wipes = wear::scratches(
        ctx,
        &Scratches {
            count: if big { 110 } else { 40 },
            length: (0.12 * ctx.tile, 0.7 * ctx.tile),
            width: (0.004 * ctx.tile, 0.03 * ctx.tile),
            strength: (0.15, 0.7),
            bend: 1.4,
            ..Scratches::default()
        },
        1,
    );
    let hair = wear::scratches(
        ctx,
        &Scratches {
            count: scratches,
            length: (0.02 * ctx.tile, 0.2 * ctx.tile),
            width: (0.0015, 0.004),
            strength: (0.1, 0.6),
            bend: 0.8,
            ..Scratches::default()
        },
        2,
    );
    let touched = wear::fingerprints(ctx, prints, 3);
    let dust = wear::specks(
        ctx,
        (3.0 * ctx.tile * ctx.tile).min(6000.0) as usize,
        (0.002, 0.012),
        0.6,
        4,
    );
    let dried = wear::specks(ctx, drops, (0.05, 0.22), 0.3, 5);
    let greasy = wear::patches(ctx, 0.16 * ctx.tile, 0.3, 6);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // A dried drop leaves a ring of lime.
        let ring = smooth(0.0, 0.25, dried[i]) * smooth(0.7, 0.3, dried[i]);
        let film = sat(0.3 * wipes[i] + 0.35 * greasy(p.u, p.v) + 0.5 * touched[i] + 0.55 * ring);
        let dirt = 0.7 * dust[i];
        Texel {
            albedo: mix3(
                scale(base, 1.0 - 0.02 * film),
                hex(0xaaa59b),
                sat(0.05 * film + dirt),
            ),
            mask: 1.0 - dirt,
            height: 0.0009 * ctx.fbm(p.u, p.v, 0.2 * ctx.tile, 2, 7) - 0.0001 * hair[i],
            rough: mix(sat(rough + 0.16 * film + 0.12 * hair[i]), 0.95, dirt),
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

pub fn car_window(ctx: &Ctx) -> Maps {
    pane(ctx, 1, 3, 90)
}

pub fn window(ctx: &Ctx) -> Maps {
    pane(ctx, 9, 60, 40)
}

pub fn mirror(ctx: &Ctx) -> Maps {
    let mut maps = pane(ctx, 7, 12, 30);
    maps.update(|_, t| t.metal = t.mask);
    maps
}

/// How the lens of a lamp is moulded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Prism {
    /// Upright ribs, crossed by a few steps: headlamps.
    Ribs,
    /// Small pyramids that throw light back: tail lamps.
    Pyramids,
    /// Little round lenses: indicators.
    Pillows,
}

fn lens(ctx: &Ctx, prism: Prism) -> Maps {
    let base = ctx.base();
    let dust = wear::specks(ctx, 60, (0.002, 0.007), 0.6, 1);
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 24,
            length: (0.05, 0.8),
            width: (0.0012, 0.003),
            strength: (0.2, 0.7),
            ..Scratches::default()
        },
        2,
    );
    let mut maps = ctx.maps();
    let n = ctx.n;
    // A whole number of prisms on the tile.
    let pitch = ctx.tile
        / match prism {
            Prism::Ribs => 14.0,
            Prism::Pyramids => 20.0,
            Prism::Pillows => 16.0,
        };
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let fold = |x: f32| (x / pitch - (x / pitch).floor()) * 2.0 - 1.0;
        let (height, seam) = match prism {
            Prism::Ribs => {
                let (a, b) = (fold(p.u), fold(p.v / 5.0));
                (
                    0.22 * (1.0 - a * a),
                    smooth(0.86, 1.0, a.abs()).max(smooth(0.97, 1.0, b.abs())),
                )
            }
            Prism::Pyramids => {
                let (a, b) = (fold(p.u).abs(), fold(p.v).abs());
                (0.3 * (1.0 - a.max(b)), smooth(0.85, 1.0, a.max(b)))
            }
            Prism::Pillows => {
                let row = (p.v / pitch).floor() as i32;
                let shift = if row % 2 == 0 { 0.0 } else { 0.5 * pitch };
                let (a, b) = (fold(p.u + shift), fold(p.v));
                let d = (a * a + b * b).min(1.0);
                (0.34 * (1.0 - d), smooth(0.8, 1.0, d))
            }
        };
        let dirt = 0.6 * dust[i];
        Texel {
            // Light gathers in the middle of every prism and is lost in the edges.
            albedo: mix3(scale(base, 1.08 - 0.45 * seam), hex(0x9a948a), dirt),
            mask: 1.0,
            height: height * pitch,
            rough: mix(0.07 + 0.2 * seam + 0.3 * marks[i], 0.9, dirt),
            ..Texel::default()
        }
    });
    // True prisms are too steep for a flat mesh; half of it already sparkles.
    maps.relief = 0.5;
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

pub fn headlight(ctx: &Ctx) -> Maps {
    lens(ctx, Prism::Ribs)
}

pub fn taillight(ctx: &Ctx) -> Maps {
    lens(ctx, Prism::Pyramids)
}

pub fn signal(ctx: &Ctx) -> Maps {
    lens(ctx, Prism::Pillows)
}

/// Energy in a tube: a bright core of restless threads. The colour map is the pattern of the light.
pub fn energy(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let c = cells(ctx.tile, 0.55);
    let k = c as f32 / ctx.tile;
    let salt = ctx.salt();
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let bend = 0.5 * ctx.fbm(p.u, p.v, 0.6, 3, 1);
        let cell = worley(p.u * k + bend, p.v * k - bend, c, c, salt);
        let thread = smooth(0.22, 0.0, cell.f2 - cell.f1);
        let glow = smooth(0.6, 0.0, cell.f2 - cell.f1);
        let flicker = ctx.fbm(p.u, p.v, 1.0, 4, 2);
        let light = 0.5 + 0.35 * glow + 1.1 * thread * (0.7 + 0.6 * flicker) + 0.2 * flicker;
        let hot = sat(0.7 * thread);
        Texel {
            albedo: mix3(scale(base, light.max(0.1)), [1.0; 3], 0.35 * hot).map(|c| c.min(1.0)),
            mask: 1.0,
            height: 0.004 * glow,
            rough: 0.3,
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

/// Milky plastic over a row of lamps, any colour.
pub fn diffuser(ctx: &Ctx) -> Maps {
    let mut maps = ctx.maps();
    let dust = wear::specks(ctx, 90, (0.003, 0.01), 0.6, 1);
    let n = ctx.n;
    // Lamps behind it, 8 per tile.
    let step = ctx.tile / 8.0;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let d = |x: f32| ((x / step).fract() - 0.5) * 2.0;
        let (a, b) = (d(p.u), d(p.v));
        let spot = (-(a * a + b * b) * 1.4).exp();
        let grain = ctx.fbm(p.u, p.v, 0.03, 2, 2);
        Texel {
            albedo: [(0.8 + 0.2 * spot + 0.01 * grain) * (1.0 - 0.5 * dust[i]); 3],
            mask: 1.0,
            height: 0.0006 * grain,
            rough: 0.34 + 0.04 * grain + 0.4 * dust[i],
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps
}

/// Ceiling stars that glow in the dark: waxy, greenish, a little lumpy.
pub fn glow_star(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 160,
            ..Scratches::default()
        },
        1,
    );
    let dust = wear::specks(ctx, 400, (0.003, 0.012), 0.6, 2);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let cloud = ctx.fbm(p.u, p.v, 0.8, 4, 3);
        let grain = ctx.fbm(p.u, p.v, 0.03, 2, 4);
        Texel {
            albedo: mix3(
                scale(base, 1.0 + 0.09 * cloud + 0.04 * grain - 0.12 * marks[i]),
                hex(0x9c958a),
                0.5 * dust[i],
            )
            .map(|c| c.min(1.0)),
            mask: 1.0,
            height: 0.0011 * grain + 0.004 * cloud - 0.001 * marks[i],
            rough: sat(0.46 + 0.06 * grain + 0.2 * marks[i] + 0.3 * dust[i]),
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.04, 0.3)];
    maps.match_average(base);
    maps
}

/// Marbles: clear glass with a twisted ribbon of colour. The ribbon takes the tint, the glass stays
/// greenish; tiny bubbles near the surface.
pub fn marble(ctx: &Ctx) -> Maps {
    let bubbles = wear::specks(ctx, 70, (0.004, 0.03), 0.3, 1);
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 60,
            length: (0.05, 1.2),
            width: (0.0015, 0.004),
            strength: (0.1, 0.6),
            ..Scratches::default()
        },
        2,
    );
    let mut maps = ctx.maps();
    let n = ctx.n;
    let tile = ctx.tile;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        // Ribbons wind around the ball once per tile and wander.
        let sway = 0.45 * ctx.fbm(p.u, p.v, 1.7, 3, 3);
        let turn = (p.u + p.v) / tile + sway;
        let wave = 0.5 + 0.5 * (turn * TAU * 2.0).sin();
        let ribbon = smooth(0.55, 0.8, wave + 0.12 * ctx.fbm(p.u, p.v, 0.3, 3, 4));
        let vein = smooth(0.08, 0.0, (wave - 0.42).abs())
            * smooth(-0.3, 0.3, ctx.fbm(p.u, p.v, 0.7, 2, 5));
        let glass = mix3(
            hex(0xcfe3da),
            hex(0xeef6f1),
            0.5 + 0.5 * ctx.fbm(p.u, p.v, 0.9, 3, 6),
        );
        let mut t = Texel {
            albedo: mix3(glass, [0.98; 3], ribbon),
            mask: ribbon,
            height: 0.0,
            rough: 0.025 + 0.2 * marks[i],
            ..Texel::default()
        };
        t.albedo = mix3(t.albedo, hex(0xf6f4ea), 0.8 * vein * (1.0 - ribbon));
        t.albedo = mix3(t.albedo, [1.0; 3], 0.6 * bubbles[i]);
        t.height = -0.0002 * marks[i] - 0.0006 * bubbles[i];
        t
    });
    maps.cavities.clear();
    maps
}

/// One bubble on the surface of the soda.
struct Bubble {
    at: [f32; 2],
    radius: f32,
}

/// Spilt soda: dark, sticky, with foam that gathers in rafts and rings.
pub fn soda(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let mut rng = Rng::new(ctx.salt());
    let tile = ctx.tile;
    let mut bubbles = Vec::new();
    let mut tries = 0;
    while bubbles.len() < 2600 && tries < 60_000 {
        tries += 1;
        let at = [rng.range(0.0, tile), rng.range(0.0, tile)];
        // Rafts: only where the slow noise says so, single ones elsewhere.
        let raft = ctx.fbm(at[0], at[1], 6.0, 4, 1);
        let chance = smooth(0.02, 0.3, raft).max(0.02);
        if !rng.chance(chance) {
            continue;
        }
        let radius = (0.03 + 0.22 * rng.unit().powi(3)) * if raft > 0.2 { 1.0 } else { 0.7 };
        bubbles.push(Bubble { at, radius });
    }
    // Big ones first, small ones fill the gaps.
    bubbles.sort_by(|a, b| b.radius.total_cmp(&a.radius));
    let (n, px) = (ctx.n, ctx.px());
    let mut dome = vec![0.0f32; n * n];
    let mut film = vec![0.0f32; n * n];
    for b in &bubbles {
        let r = b.radius / px;
        let (cx, cy) = (b.at[0] / px, b.at[1] / px);
        let reach = r.ceil() as isize + 1;
        let place = |dx: isize, dy: isize| {
            let x = (cx as isize + dx).rem_euclid(n as isize) as usize;
            let y = (cy as isize + dy).rem_euclid(n as isize) as usize;
            y * n + x
        };
        // No bubble sits on another one.
        if film[place(0, 0)] > 0.0 {
            continue;
        }
        for dy in -reach..=reach {
            for dx in -reach..=reach {
                let d = ((dx * dx + dy * dy) as f32).sqrt() / r;
                if d < 1.0 {
                    let i = place(dx, dy);
                    dome[i] = dome[i].max(b.radius * (1.0 - d * d).sqrt());
                    film[i] = film[i].max(0.25 + 0.75 * smooth(0.55, 0.97, d));
                }
            }
        }
    }
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let calm = ctx.fbm(p.u, p.v, 5.0, 2, 2);
        Texel {
            albedo: mix3(scale(base, 1.0 + 0.2 * calm), hex(0xd9b98c), 0.55 * film[i]),
            mask: 1.0,
            height: 0.006 * calm + 0.5 * dome[i],
            rough: 0.035 + 0.06 * film[i],
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}

/// What lies outside the window: sky, clouds, a hedge and roofs, far out of focus. One picture over the
/// whole tile; v = 0 is the top.
pub fn sky(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let mut maps = ctx.maps();
    let tile = ctx.tile;
    maps.fill(|p| {
        let y = p.v / tile;
        let cloud = ctx.streaks(p.u, p.v, 90.0, 45.0, 4, 1);
        let mut color = mix3(hex(0x7fb0ee), hex(0xd6e8fb), smooth(0.0, 0.62, y));
        color = mix3(
            color,
            [1.0; 3],
            0.8 * smooth(0.0, 0.5, cloud) * smooth(0.7, 0.3, y),
        );
        // Tree tops and a roof line, soft as an unfocused photograph.
        let hill =
            0.7 + 0.035 * (p.u / tile * TAU).sin() + 0.03 * (p.u / tile * TAU * 3.0 + 1.0).sin();
        let leaves = ctx.fbm(p.u, p.v, 24.0, 3, 2);
        let trees = mix3(hex(0x5e7f4a), hex(0x9db878), 0.5 + 0.7 * leaves);
        color = mix3(color, trees, smooth(hill - 0.05, hill + 0.05, y));
        let lawn = mix3(
            hex(0x86a860),
            hex(0xb4c98a),
            0.5 + 0.5 * (p.u / tile * PI * 2.0).cos(),
        );
        color = mix3(color, lawn, smooth(0.86, 0.94, y));
        Texel {
            albedo: color,
            mask: 1.0,
            rough: 1.0,
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps.match_average(mul(base, [1.0; 3]));
    maps
}

/// The window of a fluorescent display: light behind a fine metal mesh of hexagons.
pub fn display(ctx: &Ctx) -> Maps {
    let base = ctx.base();
    let across = (ctx.tile / 0.06).round();
    // Rows of hexagons are closer than columns; the count has to be even to tile.
    let rows = 2.0 * (ctx.tile / 0.052 / 2.0).round();
    let mut maps = ctx.maps();
    maps.fill(|p| {
        let y = p.v / ctx.tile * rows;
        let mut near = [f32::MAX; 2];
        for row in [y.floor(), y.floor() + 1.0] {
            let shift = if (row as i32).rem_euclid(2) == 0 {
                0.0
            } else {
                0.5
            };
            let x = p.u / ctx.tile * across - shift;
            for column in [x.floor(), x.floor() + 1.0] {
                let d = ((x - column).powi(2) + ((y - row) * 0.87).powi(2)).sqrt();
                if d < near[0] {
                    near = [d, near[0]];
                } else if d < near[1] {
                    near[1] = d;
                }
            }
        }
        let wire = smooth(0.1, 0.04, near[1] - near[0]);
        // Phosphor is never even.
        let glow =
            1.0 + 0.06 * ctx.fbm(p.u, p.v, 0.25, 3, 1) + 0.05 * ctx.fbm(p.u, p.v, 0.03, 2, 2);
        Texel {
            albedo: scale(base, glow * (1.0 - 0.45 * wire)).map(|c| c.min(1.0)),
            mask: 1.0,
            rough: 0.3,
            ..Texel::default()
        }
    });
    maps.cavities.clear();
    maps.match_average(base);
    maps
}
