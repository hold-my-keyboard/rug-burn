//! Floorboards, varnished oak and walnut, raw pine.
//!
//! All of them are endless sheets without joints, so a board of any width can be cut out of them at any
//! place. Only variant 1 of the floorboards is a finished floor with gaps, for a flat slab.

use crate::textures::color::{hex, mul, scale};
use crate::textures::maps::{Maps, Texel};
use crate::textures::noise::{Rng, mix, mix3, sat, smooth, wrap_to};
use crate::textures::recipe::Ctx;
use crate::textures::timber::{Grain, Knot, Profile, Sheet, Species};
use crate::textures::wear::{self, Scratches};
use std::f32::consts::FRAC_PI_2;

/// Boards side by side in the finished floor. They are 8 cm wide.
const LANES: usize = 12;
/// Distance between the logs a sheet is cut from.
const LOG_SPACING: f32 = 23.0;

fn oak() -> Species {
    Species {
        ring: 0.34,
        light: hex(0xc79a62),
        dark: hex(0x8e5f33),
        profile: Profile::RingPorous,
        contrast: 0.75,
        pore: [0.034, 0.75],
        pore_share: [0.88, 0.1],
        pore_color: hex(0x3d2412),
        rays: 0.22,
        fleck: 0.8,
        streaks: 0.12,
        feather: 0.16,
    }
}

fn walnut() -> Species {
    Species {
        ring: 0.42,
        light: hex(0x7d5638),
        dark: hex(0x3b2314),
        profile: Profile::Gradual,
        contrast: 0.8,
        pore: [0.03, 1.1],
        pore_share: [0.6, 0.28],
        pore_color: hex(0x1d100a),
        rays: 0.0,
        fleck: 0.0,
        streaks: 0.26,
        feather: 0.26,
    }
}

fn pine() -> Species {
    Species {
        ring: 0.42,
        light: hex(0xe6c896),
        dark: hex(0xb67a3c),
        profile: Profile::Softwood,
        contrast: 0.85,
        // Resin canals: rare, thin, only slightly darker.
        pore: [0.022, 0.55],
        pore_share: [0.02, 0.1],
        pore_color: hex(0x9a6a3a),
        rays: 0.0,
        fleck: 0.0,
        streaks: 0.08,
        feather: 0.09,
    }
}

/// A sheet without joints, with about `knots` knots per 1000 square centimetres.
fn endless(ctx: &Ctx, knots: f32) -> Sheet {
    let mut rng = Rng::new(ctx.salt());
    let mut sheet = Sheet::endless(&mut rng, LOG_SPACING, ctx.tile);
    let count = (knots * ctx.tile * ctx.tile / 1000.0 + rng.unit()).floor() as usize;
    add_knots(&mut sheet, &mut rng, count, [ctx.tile, ctx.tile]);
    sheet
}

fn add_knots(sheet: &mut Sheet, rng: &mut Rng, count: usize, size: [f32; 2]) {
    for _ in 0..count {
        sheet.knots.push(Knot {
            at: [rng.range(-0.3, 0.3) * size[0], rng.range(0.0, size[1])],
            // Many small ones, few big ones.
            radius: 0.2 + 0.6 * rng.unit().powi(2),
        });
    }
}

/// One lane of a floor: boards one after the other along V.
struct Lane {
    /// Start of every board along V, ascending.
    starts: Vec<f32>,
    boards: Vec<Sheet>,
    /// Half the width of the gap on the left side of the lane.
    gap: f32,
}

impl Lane {
    /// The board at `v`, the position on it, and the distance to its nearest end.
    fn at(&self, v: f32, tile: f32) -> (&Sheet, f32, f32) {
        let i = self.starts.iter().rposition(|s| *s <= v);
        // Before the first start lies the last board, which began on the tile above.
        let i = i.unwrap_or(self.starts.len() - 1);
        let along = wrap_to(v - self.starts[i], tile);
        let next = self.starts[(i + 1) % self.starts.len()];
        let length = wrap_to(next - self.starts[i], tile);
        let length = if length == 0.0 { tile } else { length };
        (&self.boards[i], along, along.min(length - along))
    }
}

/// Boards of random length with joints that never meet those of the neighbours.
fn jointed(ctx: &Ctx) -> Vec<Lane> {
    let mut rng = Rng::new(ctx.salt());
    let tile = ctx.tile;
    let width = tile / LANES as f32;
    let mut last = 0.0f32;
    (0..LANES)
        .map(|i| {
            // A step of roughly a third of the length each time, like a careful floor layer.
            last = (last + tile * rng.range(0.27, 0.42)).rem_euclid(tile);
            let mut starts = vec![last];
            if i % 3 != 1 {
                starts.push((last + tile * rng.range(0.42, 0.58)).rem_euclid(tile));
            }
            starts.sort_by(f32::total_cmp);
            let boards = starts
                .iter()
                .map(|_| {
                    let mut board = Sheet::board(&mut rng, width, tile);
                    let count = usize::from(rng.chance(0.12));
                    add_knots(&mut board, &mut rng, count, [width, tile]);
                    board
                })
                .collect();
            Lane {
                starts,
                boards,
                gap: rng.range(0.018, 0.042),
            }
        })
        .collect()
}

/// Where a texel is on its board.
struct Spot {
    grain: Grain,
    /// Distance to the nearest edge of the board, minus the gap. Negative inside the gap.
    edge: f32,
    /// Height of the whole board and of its slightly hollow face, in centimetres.
    lift: f32,
}

fn spot(ctx: &Ctx, wood: &Species, lanes: &[Lane], u: f32, v: f32) -> Spot {
    let width = ctx.tile / lanes.len() as f32;
    let i = ((u / width) as usize).min(lanes.len() - 1);
    let x = u - i as f32 * width;
    let (lane, next) = (&lanes[i], &lanes[(i + 1) % lanes.len()]);
    let (board, along, end) = lane.at(v, ctx.tile);
    let edge = (x - lane.gap)
        .min(width - x - next.gap)
        .min(end - lane.gap * 0.8);
    let across = x / width * 2.0 - 1.0;
    Spot {
        grain: board.grain(wood, x - width * 0.5, along),
        edge,
        lift: 0.012 * board.tone.clamp(-1.0, 1.0) - 0.006 * across * across,
    }
}

/// What a year of living leaves on a varnished surface.
struct Wear {
    hairlines: Vec<f32>,
    deep: Vec<f32>,
    rubbed: Vec<f32>,
    dents: Vec<f32>,
    dust: Vec<f32>,
    lint: Vec<f32>,
}

impl Wear {
    /// `amount` 1 is a floor that children play on. Counts are per square metre.
    fn new(ctx: &Ctx, amount: f32) -> Self {
        let area = (ctx.tile / 100.0).powi(2) * amount;
        let count = |per_square_metre: f32| (per_square_metre * area) as usize;
        let hairlines = wear::scratches(
            ctx,
            &Scratches {
                count: count(4200.0),
                length: (0.3, 11.0),
                width: (0.004, 0.012),
                strength: (0.12, 0.75),
                bend: 0.25,
                ..Scratches::default()
            },
            21,
        );
        let along = wear::scratches(
            ctx,
            &Scratches {
                count: count(2200.0),
                length: (0.5, 14.0),
                width: (0.004, 0.01),
                strength: (0.1, 0.6),
                direction: Some((FRAC_PI_2, 0.22)),
                bend: 0.1,
            },
            22,
        );
        Self {
            hairlines: wear::strongest(hairlines, &along),
            deep: wear::scratches(
                ctx,
                &Scratches {
                    count: count(170.0),
                    length: (0.4, 12.0),
                    width: (0.014, 0.055),
                    strength: (0.4, 1.0),
                    bend: 0.35,
                    ..Scratches::default()
                },
                23,
            ),
            rubbed: wear::scuffs(ctx, count(42.0), (2.0, 9.0), (0.4, 1.8), 24),
            dents: wear::specks(ctx, count(110.0), (0.06, 0.32), 0.95, 25),
            dust: wear::specks(ctx, count(16000.0), (0.006, 0.032), 0.6, 26),
            lint: wear::lint(ctx, count(85.0), (0.35, 2.4), (0.006, 0.011), 27),
        }
    }

    /// Puts the marks on a varnished texel. `bare` is the colour of the wood under the varnish.
    fn apply(&self, i: usize, t: &mut Texel, bare: [f32; 3]) {
        let (hair, deep, rub) = (self.hairlines[i], self.deep[i], self.rubbed[i]);
        let (dent, dust, lint) = (self.dents[i], self.dust[i], self.lint[i]);
        t.height -= 0.0009 * hair + 0.007 * deep + 0.016 * dent + 0.0006 * rub;
        // Broken varnish scatters light: fine marks look paler than the wood around them.
        let pale = mix3(t.albedo, [0.62, 0.55, 0.46], 0.3);
        t.albedo = mix3(t.albedo, pale, sat(0.6 * hair + 0.55 * rub));
        t.albedo = mix3(t.albedo, mix3(bare, [0.5, 0.44, 0.36], 0.35), 0.8 * deep);
        t.albedo = scale(t.albedo, 1.0 - 0.14 * dent);
        t.rough = sat(t.rough + 0.2 * hair + 0.34 * deep + 0.24 * rub);
        t.albedo = mix3(t.albedo, hex(0xa79d8e), 0.7 * dust);
        t.albedo = mix3(t.albedo, hex(0xb9b4ac), 0.6 * lint);
        t.rough = mix(t.rough, 0.95, sat(0.8 * dust + 0.7 * lint));
        t.height += 0.005 * dust + 0.004 * lint;
    }
}

/// Oak floorboards under satin varnish. Variant 0 is one endless sheet for boards that are modelled;
/// variant 1 is a finished floor with gaps, bevels and end joints for a flat slab.
pub fn floorboards(ctx: &Ctx) -> Maps {
    let mut wood = oak();
    wood.dark = hex(0x85552c);
    let wear = Wear::new(ctx, 1.0);
    let worn = wear::patches(ctx, 24.0, 0.32, 31);
    let mut maps = ctx.maps();
    let n = ctx.n;
    let varnished = |g: &Grain, u: f32, v: f32| {
        let old = worn(u, v);
        Texel {
            // Worn varnish is a little greyer.
            albedo: mix3(g.color, scale(g.color, 0.9), old),
            mask: 1.0,
            // Varnish fills the pores almost to the top.
            height: -0.0032 * g.pore + 0.0005 * g.fibre,
            rough: 0.27 + 0.2 * old + 0.16 * g.pore + 0.03 * g.fibre - 0.05 * g.fleck,
            ..Texel::default()
        }
    };
    if ctx.seed == 0 {
        let sheet = endless(ctx, 0.35);
        maps.fill(|p| {
            let g = sheet.grain(&wood, p.u, p.v);
            let mut t = varnished(&g, p.u, p.v);
            wear.apply(p.y * n + p.x, &mut t, g.color);
            t
        });
    } else {
        let lanes = jointed(ctx);
        maps.fill(|p| {
            let s = spot(ctx, &wood, &lanes, p.u, p.v);
            let mut t = varnished(&s.grain, p.u, p.v);
            t.height += s.lift;
            let chip = 0.012 * ctx.fbm(p.u, p.v, 0.5, 3, 32);
            let edge = s.edge + chip;
            // Rounded by the plane and by sanding, darker where dirt sits.
            let bevel = 1.0 - smooth(0.0, 0.13, edge);
            t.height -= 0.045 * bevel * bevel;
            t.albedo = mix3(t.albedo, scale(t.albedo, 0.55), 0.75 * bevel * bevel);
            t.rough += 0.12 * bevel;
            if edge < 0.012 {
                // The gap: dark, with grey dust packed into it here and there.
                let dirt = smooth(-0.1, 0.5, ctx.streaks(p.u, p.v, 0.12, 1.4, 4, 33));
                let deep = smooth(0.012, -0.006, edge);
                let gap = mix3(hex(0x140d08), hex(0x6a6055), 0.75 * dirt);
                t.albedo = mix3(t.albedo, gap, deep);
                t.rough = mix(t.rough, 0.95, deep);
                t.height = mix(t.height, -0.15 + 0.085 * dirt, deep);
                t.ao = mix(1.0, 0.35 + 0.4 * dirt, deep);
            }
            wear.apply(p.y * n + p.x, &mut t, s.grain.color);
            t
        });
    }
    maps.cavities = vec![(0.1, 0.55), (0.5, 0.25)];
    maps.match_average(ctx.base());
    maps
}

/// Furniture wood under varnish.
fn furniture(ctx: &Ctx, wood: &Species, wear: f32, sheen: f32) -> Maps {
    let sheet = endless(ctx, 0.2);
    let wear = Wear::new(ctx, wear);
    let worn = wear::patches(ctx, 18.0, 0.22, 31);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let g = sheet.grain(wood, p.u, p.v);
        let old = worn(p.u, p.v);
        let mut t = Texel {
            albedo: g.color,
            mask: 1.0,
            height: -0.0045 * g.pore + 0.0006 * g.fibre,
            rough: sheen + 0.14 * old + 0.18 * g.pore + 0.03 * g.fibre - 0.06 * g.fleck,
            ..Texel::default()
        };
        wear.apply(p.y * n + p.x, &mut t, g.color);
        t
    });
    maps.cavities = vec![(0.08, 0.5)];
    maps.match_average(ctx.base());
    maps
}

pub fn oak_varnish(ctx: &Ctx) -> Maps {
    furniture(ctx, &oak(), 0.35, 0.34)
}

pub fn walnut_dark(ctx: &Ctx) -> Maps {
    furniture(ctx, &walnut(), 0.3, 0.32)
}

/// Planed softwood without any finish: slats, drawer sides, blocks.
pub fn pine_raw(ctx: &Ctx) -> Maps {
    let wood = pine();
    let sheet = endless(ctx, 4.5);
    let marks = wear::scratches(
        ctx,
        &Scratches {
            count: 700,
            length: (0.2, 5.0),
            width: (0.008, 0.03),
            strength: (0.15, 0.8),
            bend: 0.3,
            ..Scratches::default()
        },
        41,
    );
    // The sanding belt leaves fine lines along the grain.
    let sanding = wear::scratches(
        ctx,
        &Scratches {
            count: 5200,
            length: (0.6, 5.0),
            width: (0.006, 0.014),
            strength: (0.1, 0.6),
            direction: Some((FRAC_PI_2, 0.05)),
            bend: 0.02,
        },
        42,
    );
    let dents = wear::specks(ctx, 45, (0.05, 0.28), 0.95, 43);
    let dirt = wear::specks(ctx, 1400, (0.006, 0.03), 0.6, 44);
    let grubby = wear::patches(ctx, 9.0, 0.3, 45);
    let mut maps = ctx.maps();
    let n = ctx.n;
    maps.fill(|p| {
        let i = p.y * n + p.x;
        let g = sheet.grain(&wood, p.u, p.v);
        let soiled = grubby(p.u, p.v);
        let mut color = mix3(g.color, mul(g.color, [0.9, 0.86, 0.8]), 0.5 * soiled);
        color = mix3(color, scale(color, 0.62), 0.6 * marks[i]);
        color = mix3(color, scale(color, 0.92), sanding[i]);
        color = mix3(color, hex(0x6b5a46), 0.6 * dirt[i]);
        Texel {
            albedo: color,
            mask: 1.0,
            // Soft spring wood wears down between the hard lines.
            height: 0.0045 * g.late + 0.0016 * g.fibre - 0.004 * g.pore + 0.004 * g.knot
                - 0.006 * marks[i]
                - 0.0012 * sanding[i]
                - 0.018 * dents[i],
            rough: 0.68 - 0.1 * g.late - 0.12 * g.knot + 0.05 * g.fibre - 0.06 * soiled
                + 0.06 * marks[i],
            ..Texel::default()
        }
    });
    maps.cavities = vec![(0.08, 0.5)];
    maps.match_average(ctx.base());
    maps
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceKind;

    #[test]
    fn joints_of_neighbours_keep_their_distance() {
        let ctx = Ctx::new(SurfaceKind::Floorboards, 64, 1);
        let lanes = jointed(&ctx);
        for (i, lane) in lanes.iter().enumerate() {
            for a in &lane.starts {
                for b in &lanes[(i + 1) % lanes.len()].starts {
                    let d = (a - b).rem_euclid(ctx.tile);
                    assert!(d.min(ctx.tile - d) > 3.0, "lane {i}: {a} and {b}");
                }
            }
        }
    }

    #[test]
    fn every_place_has_a_board() {
        let ctx = Ctx::new(SurfaceKind::Floorboards, 64, 1);
        for lane in jointed(&ctx) {
            for k in 0..960 {
                let (board, along, end) = lane.at(k as f32 * 0.1, ctx.tile);
                assert_eq!(board.piths.len(), 1);
                assert!(along >= 0.0 && along < ctx.tile && end >= 0.0);
            }
        }
    }
}
