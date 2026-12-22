//! A year in a child's room: scratches, dents, dust, lint, smudges and fingerprints.
//!
//! Every function returns a field of `n * n` values in 0..=1 that wraps around, for a recipe to use as
//! it likes (a scratch lowers the height, dulls the varnish and collects dust).

use super::fields;
use super::noise::{Rng, cells, fbm, smooth};
use super::raster::{bands, lines, polyline};
use super::recipe::Ctx;
use rayon::prelude::*;
use std::f32::consts::TAU;

/// How a group of scratches looks. Lengths in centimetres.
#[derive(Clone, Copy, Debug)]
pub struct Scratches {
    pub count: usize,
    pub length: (f32, f32),
    /// Full width.
    pub width: (f32, f32),
    pub strength: (f32, f32),
    /// Preferred direction in radians (0 along u, a quarter turn along v) and spread around it.
    /// `None` scatters them evenly.
    pub direction: Option<(f32, f32)>,
    /// Radians a scratch bends over its length.
    pub bend: f32,
}

impl Default for Scratches {
    fn default() -> Self {
        Self {
            count: 100,
            length: (0.3, 3.0),
            width: (0.003, 0.01),
            strength: (0.2, 1.0),
            direction: None,
            bend: 0.15,
        }
    }
}

fn direction(rng: &mut Rng, wanted: Option<(f32, f32)>) -> f32 {
    let angle = match wanted {
        Some((angle, spread)) => angle + spread * rng.gauss(),
        None => rng.range(0.0, TAU),
    };
    if rng.chance(0.5) {
        angle
    } else {
        angle + TAU / 2.0
    }
}

/// Single scratches that taper out at both ends.
pub fn scratches(ctx: &Ctx, spec: &Scratches, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(ctx.salt() ^ seed);
    let mut pieces = Vec::with_capacity(spec.count * 6);
    for id in 0..spec.count {
        // Short ones are far more common than long ones.
        let length = spec.length.0 + (spec.length.1 - spec.length.0) * rng.unit().powi(3);
        let half_width = 0.5 * rng.range(spec.width.0, spec.width.1);
        let strength = rng.range(spec.strength.0, spec.strength.1);
        let mut angle = direction(&mut rng, spec.direction);
        let steps = (length / 0.35).ceil().clamp(2.0, 40.0) as usize;
        let turn = spec.bend * rng.gauss() / steps as f32;
        let mut at = [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)];
        let peak = rng.range(0.15, 0.6);
        polyline(&mut pieces, id as u32, steps + 1, |i| {
            if i > 0 {
                angle += turn;
                at[0] += angle.cos() * length / steps as f32;
                at[1] += angle.sin() * length / steps as f32;
            }
            let t = i as f32 / steps as f32;
            let pressure = smooth(0.0, peak, t) * smooth(1.0, peak, t);
            [
                at[0],
                at[1],
                strength * pressure.max(0.06),
                half_width * (0.35 + 0.65 * pressure),
            ]
        });
    }
    lines(ctx.n, ctx.tile, &pieces)
}

/// Rubbed places: bundles of fine parallel scratches, as something sliding over the surface leaves.
pub fn scuffs(
    ctx: &Ctx,
    count: usize,
    length: (f32, f32),
    width: (f32, f32),
    seed: u32,
) -> Vec<f32> {
    let mut rng = Rng::new(ctx.salt() ^ seed);
    let mut pieces = Vec::new();
    for id in 0..count {
        let angle = rng.range(0.0, TAU);
        let (long, wide) = (rng.range(length.0, length.1), rng.range(width.0, width.1));
        let centre = [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)];
        let (dx, dy) = (angle.cos(), angle.sin());
        let bend = rng.gauss() * 0.12;
        for _ in 0..(wide / 0.016) as usize {
            let across = rng.gauss() * 0.4 * wide;
            let start = (rng.unit() - 0.5) * long * 0.9;
            let run = long * rng.range(0.08, 0.5);
            let strength = rng.range(0.15, 0.9) * (1.0 - (across / wide).abs()).max(0.1);
            let half = rng.range(0.0015, 0.005);
            polyline(&mut pieces, id as u32, 5, |i| {
                let along = start + run * i as f32 / 4.0;
                let side = across + bend * along * along / long;
                let edge = if i == 0 || i == 4 { 0.1 } else { 1.0 };
                [
                    centre[0] + dx * along - dy * side,
                    centre[1] + dy * along + dx * side,
                    strength * edge,
                    half,
                ]
            });
        }
    }
    lines(ctx.n, ctx.tile, &pieces)
}

/// Curled textile fibres and hairs that lie on everything in a bedroom.
pub fn lint(ctx: &Ctx, count: usize, length: (f32, f32), width: (f32, f32), seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(ctx.salt() ^ seed);
    let mut pieces = Vec::new();
    for id in 0..count {
        let long = rng.range(length.0, length.1);
        let half = 0.5 * rng.range(width.0, width.1);
        let strength = rng.range(0.4, 1.0);
        let steps = (long / 0.06).ceil().clamp(4.0, 80.0) as usize;
        let mut angle = rng.range(0.0, TAU);
        let mut turn = rng.gauss() * 0.12;
        let mut at = [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)];
        polyline(&mut pieces, id as u32, steps + 1, |i| {
            if i > 0 {
                turn = 0.86 * turn + 0.09 * rng.gauss();
                angle += turn;
                at[0] += angle.cos() * long / steps as f32;
                at[1] += angle.sin() * long / steps as f32;
            }
            [at[0], at[1], strength, half]
        });
    }
    lines(ctx.n, ctx.tile, &pieces)
}

/// One grain of dust or one dent.
struct Speck {
    at: [f32; 2],
    radius: f32,
    /// Flattening and direction.
    stretch: f32,
    angle: f32,
    strength: f32,
    lumps: u32,
}

/// Small irregular dots, strongest in the middle: dust grains, crumbs, pits, dents.
pub fn specks(ctx: &Ctx, count: usize, radius: (f32, f32), softness: f32, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(ctx.salt() ^ seed);
    let items: Vec<Speck> = (0..count)
        .map(|_| Speck {
            at: [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)],
            radius: radius.0 + (radius.1 - radius.0) * rng.unit().powi(3),
            stretch: rng.range(1.0, 1.9),
            angle: rng.range(0.0, TAU),
            strength: rng.range(0.35, 1.0),
            lumps: rng.next_u32(),
        })
        .collect();
    let (n, px) = (ctx.n, ctx.px());
    let mut out = vec![0.0f32; n * n];
    let reach = |s: &Speck| s.radius * s.stretch * 1.3 / px + 1.0;
    bands(
        &mut out,
        n,
        &items,
        |s| (s.at[1] / px - reach(s), s.at[1] / px + reach(s)),
        |s, first_row, shift, texels| {
            let rows = (texels.len() / n) as isize;
            let (cx, cy) = (s.at[0] / px - 0.5, s.at[1] / px - 0.5 + shift as f32);
            let r = reach(s);
            let (sin, cos) = s.angle.sin_cos();
            // Never thinner than a texel, only fainter.
            let shown = (s.radius / px).max(0.6);
            let faint = (s.radius / px / shown).powi(2) * s.strength;
            let phase = (s.lumps & 0xff) as f32;
            // Beyond this nothing is left, not even where a lump sticks out by a quarter.
            let end = 1.0 + 0.5 / shown;
            let far = (1.26 * end * shown).powi(2);
            let y0 = ((cy - r).ceil() as isize).max(first_row as isize);
            let y1 = ((cy + r).floor() as isize).min(first_row as isize + rows - 1);
            for y in y0..=y1 {
                for x in (cx - r).ceil() as isize..=(cx + r).floor() as isize {
                    let (dx, dy) = (x as f32 - cx, y as f32 - cy);
                    let (a, b) = (dx * cos + dy * sin, dy * cos - dx * sin);
                    let square = a * a / (s.stretch * s.stretch) + b * b;
                    if square >= far {
                        continue;
                    }
                    let around = b.atan2(a);
                    let lump = 1.0
                        + 0.16 * (around * 3.0 + phase).sin()
                        + 0.1 * (around * 5.0 + phase * 1.7).sin();
                    let d = square.sqrt() / (shown * lump);
                    let v = (1.0 - smooth(1.0 - softness, end, d)) * faint;
                    let texel = &mut texels
                        [(y as usize - first_row) * n + x.rem_euclid(n as isize) as usize];
                    *texel = texel.max(v);
                }
            }
        },
    );
    out
}

/// Points per cell of the cloudy noise: four for each cell of the finest of its five octaves.
const CLOUD_POINTS: usize = 64;

/// Cloudy noise with patches of about `size` centimetres, about -1 to 1.
///
/// It is far smoother than a texture is fine, so it is worked out on a coarse grid and looked up
/// there. Doing it for every texel was a third of the time that most recipes took.
fn clouds(ctx: &Ctx, size: f32, seed: u32) -> impl Fn(f32, f32) -> f32 + Sync {
    let c = cells(ctx.tile, size);
    let n = (c as usize * CLOUD_POINTS).min(ctx.n);
    let seed = ctx.salt() ^ seed;
    let step = c as f32 / n as f32;
    let mut grid = vec![0.0f32; n * n];
    grid.par_chunks_mut(n).enumerate().for_each(|(j, row)| {
        for (i, value) in row.iter_mut().enumerate() {
            let (x, y) = ((i as f32 + 0.5) * step, (j as f32 + 0.5) * step);
            // Bent by itself, or the square cells of the noise would show in the outlines.
            let bend_x = 0.9 * fbm(x, y, c, c, 3, seed ^ 0x77);
            let bend_y = 0.9 * fbm(x, y, c, c, 3, seed ^ 0x99);
            *value = fbm(x + bend_x, y + bend_y, c, c, 5, seed);
        }
    });
    let k = n as f32 / ctx.tile;
    move |u, v| fields::sample(&grid, n, u * k - 0.5, v * k - 0.5)
}

/// Soft cloudy patches covering about `share` of the surface: greasy smears, worn varnish.
pub fn patches(ctx: &Ctx, size: f32, share: f32, seed: u32) -> impl Fn(f32, f32) -> f32 + Sync {
    // The noise is roughly normal with a spread of 0.27.
    let edge = 0.62 * (0.5 - share);
    let cloud = clouds(ctx, size, seed);
    move |u, v| smooth(edge - 0.16, edge + 0.24, cloud(u, v))
}

/// Like [`patches`], but without outlines: it only gets slowly stronger and weaker, 0 to 1. This is
/// how air and sweat stain metal.
pub fn tarnish(ctx: &Ctx, size: f32, share: f32, seed: u32) -> impl Fn(f32, f32) -> f32 + Sync {
    let middle = 0.62 * (0.5 - share);
    let cloud = clouds(ctx, size, seed);
    move |u, v| smooth(middle - 0.45, middle + 0.55, cloud(u, v))
}

/// Fingerprints: oval patches of curved ridges, broken where the skin did not touch.
pub fn fingerprints(ctx: &Ctx, count: usize, seed: u32) -> Vec<f32> {
    let mut rng = Rng::new(ctx.salt() ^ seed);
    let prints: Vec<Speck> = (0..count)
        .map(|_| Speck {
            at: [rng.range(0.0, ctx.tile), rng.range(0.0, ctx.tile)],
            // Child-size fingers.
            radius: rng.range(0.42, 0.62),
            stretch: rng.range(1.2, 1.5),
            angle: rng.range(0.0, TAU),
            strength: rng.range(0.35, 1.0),
            lumps: rng.next_u32(),
        })
        .collect();
    let (n, px) = (ctx.n, ctx.px());
    let mut out = vec![0.0f32; n * n];
    let c = cells(ctx.tile, 0.22);
    let k = c as f32 / ctx.tile;
    bands(
        &mut out,
        n,
        &prints,
        |s| {
            let r = s.radius * s.stretch;
            ((s.at[1] - r) / px, (s.at[1] + r) / px)
        },
        |s, first_row, shift, texels| {
            let rows = (texels.len() / n) as isize;
            let (cx, cy) = (s.at[0] / px - 0.5, s.at[1] / px - 0.5 + shift as f32);
            let r = s.radius * s.stretch / px;
            let (sin, cos) = s.angle.sin_cos();
            let core = 0.12 * ((s.lumps & 0xff) as f32 / 255.0 - 0.5);
            let y0 = ((cy - r).ceil() as isize).max(first_row as isize);
            let y1 = ((cy + r).floor() as isize).min(first_row as isize + rows - 1);
            for y in y0..=y1 {
                for x in (cx - r).ceil() as isize..=(cx + r).floor() as isize {
                    let (dx, dy) = ((x as f32 - cx) * px, (y as f32 - cy) * px);
                    let (a, b) = (dx * cos + dy * sin, dy * cos - dx * sin);
                    let oval = ((a / s.stretch).powi(2) + b * b).sqrt() / s.radius;
                    if oval >= 1.0 {
                        continue;
                    }
                    let (u, v) = ((x as f32 + 0.5) * px, (y as f32 - shift as f32 + 0.5) * px);
                    let wobble = fbm(u * k, v * k, c, c, 2, s.lumps);
                    // Loops around a core that open toward one end of the finger.
                    let open = (a + 0.25 * s.radius).max(0.0) * 0.75;
                    let ring = (((a - core) * 0.8).powi(2) + (b * 1.15).powi(2)).sqrt() - open
                        + 0.018 * wobble;
                    let ridge = 0.5 + 0.5 * (ring / 0.046 * TAU).cos();
                    let contact = smooth(-0.35, 0.25, wobble + 0.5 - oval * oval);
                    let value = smooth(0.35, 0.8, ridge) * contact * smooth(1.0, 0.75, oval);
                    let texel = &mut texels
                        [(y as usize - first_row) * n + x.rem_euclid(n as isize) as usize];
                    *texel = texel.max(value * s.strength);
                }
            }
        },
    );
    out
}

/// Adds up fields, keeping the stronger value.
pub fn strongest(a: Vec<f32>, b: &[f32]) -> Vec<f32> {
    let mut a = a;
    a.par_iter_mut()
        .zip(b.par_iter())
        .for_each(|(x, y)| *x = x.max(*y));
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceKind;

    #[test]
    fn patches_tile_and_cover_about_their_share() {
        let ctx = Ctx::new(SurfaceKind::ColorPlastic, 256, 0);
        let field = patches(&ctx, 2.0, 0.4, 7);
        let soft = tarnish(&ctx, 2.0, 0.4, 7);
        let mut sum = 0.0;
        for i in 0..4096 {
            let at = |k: usize| (k as f32 + 0.5) / 64.0 * ctx.tile;
            let (u, v) = (at(i % 64), at(i / 64));
            for f in [&field as &dyn Fn(f32, f32) -> f32, &soft] {
                assert!((0.0..=1.0).contains(&f(u, v)));
                assert!((f(u, v) - f(u + ctx.tile, v)).abs() < 1e-2, "{u} {v}");
                assert!((f(u, v) - f(u, v + ctx.tile)).abs() < 1e-2, "{u} {v}");
            }
            sum += field(u, v) / 4096.0;
        }
        assert!(sum > 0.15 && sum < 0.7, "{sum}");
    }

    #[test]
    fn marks_stay_in_range_and_do_not_depend_on_threads() {
        // 0.03 cm per texel: marks thinner than that must still show, only fainter.
        let ctx = Ctx::new(SurfaceKind::ColorPlastic, 256, 0);
        for (name, field) in [
            ("scratches", scratches(&ctx, &Scratches::default(), 1)),
            ("scuffs", scuffs(&ctx, 3, (2.0, 5.0), (0.3, 1.0), 2)),
            ("lint", lint(&ctx, 30, (0.5, 2.0), (0.01, 0.02), 3)),
            ("specks", specks(&ctx, 200, (0.1, 0.9), 0.5, 4)),
            ("fingerprints", fingerprints(&ctx, 8, 5)),
        ] {
            assert!(field.iter().all(|v| (0.0..=1.0).contains(v)), "{name}");
            let strongest = field.iter().fold(0.0f32, |a, b| a.max(*b));
            assert!(strongest > 0.05, "{name} {strongest}");
        }
        assert_eq!(
            specks(&ctx, 200, (0.1, 0.9), 0.5, 4),
            specks(&ctx, 200, (0.1, 0.9), 0.5, 4)
        );
    }
}
