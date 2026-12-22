//! Mip chains that keep what a plain average would lose.
//!
//! * Colour is averaged in linear light, not in sRGB.
//! * Normals are averaged as slopes; the detail that the average throws away turns into roughness (the
//!   spread of slopes inside a texel adds to the microfacet variance), so a rough surface far away does
//!   not turn into a mirror.
//! * The tint mask is averaged weighted by brightness, so `colour * mix(1, tint, mask)` of a small mip
//!   equals the average of the same expression on the big one.
//! * Woven threads fade out before they are too fine for a level. A plain average leaves up to 40 % of
//!   them there as a slow false pattern: moire that no filter on the graphics card takes out again.

use super::color::luma;
use super::fields::box_blur;
use super::maps::Level;
use super::noise::{mix, mix3, smooth};
use rayon::prelude::*;

/// A woven pattern starts to fade when it repeats after this many texels, and is gone at the second
/// number, the least that can show it.
const FADES: (f32, f32) = (4.0, 2.0);

struct Texel {
    albedo: [f32; 3],
    mask: f32,
    tilt: [f32; 2],
    ao: f32,
    rough: f32,
    metal: f32,
    height: f32,
}

fn average4(s: &Level, idx: [usize; 4]) -> Texel {
    let mut albedo = [0.0f32; 3];
    let (mut mask_weighted, mut weight) = (0.0, 0.0);
    let (mut p, mut q, mut pp, mut qq) = (0.0, 0.0, 0.0, 0.0);
    let (mut ao, mut metal, mut height, mut alpha2) = (0.0, 0.0, 0.0, 0.0);
    for &i in &idx {
        let c = s.albedo[i];
        for k in 0..3 {
            albedo[k] += c[k] * 0.25;
        }
        let light = luma(c).max(1e-4);
        mask_weighted += light * s.mask[i];
        weight += light;
        let [x, y] = s.tilt[i];
        p += x * 0.25;
        q += y * 0.25;
        pp += x * x * 0.25;
        qq += y * y * 0.25;
        ao += s.ao[i] * 0.25;
        metal += s.metal[i] * 0.25;
        height += s.height[i] * 0.25;
        let alpha = s.rough[i] * s.rough[i];
        alpha2 += alpha * alpha * 0.25;
    }
    // Spread of the slopes of the four children around their mean.
    let spread = (pp - p * p).max(0.0) + (qq - q * q).max(0.0);
    Texel {
        albedo,
        mask: mask_weighted / weight,
        tilt: [p, q],
        ao,
        rough: (alpha2 + spread).min(1.0).sqrt().sqrt(),
        metal,
        height,
    }
}

/// The next smaller level.
pub fn downsample(src: &Level) -> Level {
    let m = src.n;
    let n = (m / 2).max(1);
    let texels: Vec<Texel> = (0..n * n)
        .into_par_iter()
        .with_min_len(512)
        .map(|i| {
            let (x, y) = (2 * (i % n), 2 * (i / n) * m);
            let (right, down) = ((x + 1).min(m - 1), if m > 1 { m } else { 0 });
            average4(src, [y + x, y + right, y + down + x, y + down + right])
        })
        .collect();
    let channel = |get: fn(&Texel) -> f32| -> Vec<f32> { texels.par_iter().map(get).collect() };
    Level {
        n,
        albedo: texels.par_iter().map(|t| t.albedo).collect(),
        mask: channel(|t| t.mask),
        tilt: texels.par_iter().map(|t| t.tilt).collect(),
        ao: channel(|t| t.ao),
        rough: channel(|t| t.rough),
        metal: channel(|t| t.metal),
        height: channel(|t| t.height),
    }
}

/// The level without everything that repeats after `period` texels.
fn without(level: &Level, period: f32) -> Level {
    let n = level.n;
    // A box as wide as the pattern takes it out; the second pass gets what an odd width leaves.
    let radius = (0.5 * period).max(1.0) as usize;
    let soft = |f: &[f32]| box_blur(&box_blur(f, n, radius), n, radius);
    let [r, g, b] = [0, 1, 2].map(|k| {
        let part: Vec<f32> = level.albedo.par_iter().map(|c| c[k]).collect();
        soft(&part)
    });
    let [x, y] = [0, 1].map(|k| {
        let part: Vec<f32> = level.tilt.par_iter().map(|t| t[k]).collect();
        soft(&part)
    });
    Level {
        n,
        albedo: (0..n * n).map(|i| [r[i], g[i], b[i]]).collect(),
        mask: soft(&level.mask),
        tilt: (0..n * n).map(|i| [x[i], y[i]]).collect(),
        ao: soft(&level.ao),
        rough: soft(&level.rough),
        metal: soft(&level.metal),
        height: soft(&level.height),
    }
}

/// Moves a level toward another one of the same size.
fn approach(level: &mut Level, other: &Level, share: f32) {
    for (a, b) in level.albedo.iter_mut().zip(&other.albedo) {
        *a = mix3(*a, *b, share);
    }
    for (a, b) in level.tilt.iter_mut().zip(&other.tilt) {
        *a = [mix(a[0], b[0], share), mix(a[1], b[1], share)];
    }
    for (a, b) in [
        (&mut level.mask, &other.mask),
        (&mut level.ao, &other.ao),
        (&mut level.rough, &other.rough),
        (&mut level.metal, &other.metal),
        (&mut level.height, &other.height),
    ] {
        for (a, b) in a.iter_mut().zip(b) {
            *a = mix(*a, *b, share);
        }
    }
}

/// The full chain from the biggest level down to 1 x 1. `threads` are the distances after which a
/// woven pattern repeats, in texels of the biggest level; empty for everything else.
pub fn chain(biggest: Level, threads: &[f32]) -> Vec<Level> {
    let widest = biggest.n as f32;
    let mut levels = vec![biggest];
    while let Some(last) = levels.last()
        && last.n > 1
    {
        let mut next = downsample(last);
        for thread in threads {
            let before = thread * last.n as f32 / widest;
            let share = smooth(FADES.0, FADES.1, 0.5 * before);
            // Nothing is left to take out where the level before had none of it any more. The pattern
            // has to go before the average, afterwards it cannot be told from the cloth.
            if share > 0.0 && before > FADES.1 && last.n >= 8 {
                approach(&mut next, &downsample(&without(last, before)), share);
            }
        }
        levels.push(next);
    }
    levels
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(n: usize, rough: f32) -> Level {
        Level {
            n,
            albedo: vec![[0.5; 3]; n * n],
            mask: vec![1.0; n * n],
            tilt: vec![[0.0; 2]; n * n],
            ao: vec![1.0; n * n],
            rough: vec![rough; n * n],
            metal: vec![0.0; n * n],
            height: vec![0.5; n * n],
        }
    }

    #[test]
    fn flat_stays_flat() {
        let l = downsample(&flat(8, 0.5));
        assert_eq!(l.n, 4);
        assert!((l.rough[0] - 0.5).abs() < 1e-4);
        assert!((l.mask[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn detail_lost_in_the_normal_becomes_roughness() {
        let mut l = flat(8, 0.2);
        for (i, t) in l.tilt.iter_mut().enumerate() {
            *t = [if i % 2 == 0 { 0.5 } else { -0.5 }, 0.0];
        }
        let d = downsample(&l);
        assert!(d.rough[0] > 0.3, "{}", d.rough[0]);
        assert!(d.tilt[0][0].abs() < 1e-3);
    }

    #[test]
    fn mask_is_weighted_by_brightness() {
        let mut l = flat(2, 0.5);
        l.albedo = vec![[0.8; 3], [0.1; 3], [0.8; 3], [0.1; 3]];
        l.mask = vec![1.0, 0.0, 1.0, 0.0];
        let d = downsample(&l);
        // The bright half carries the tint, so the average is tinted by more than half.
        assert!(d.mask[0] > 0.85, "{}", d.mask[0]);
    }

    #[test]
    fn chain_ends_at_one_texel_with_the_same_mean() {
        let mut l = flat(16, 0.5);
        for (i, h) in l.height.iter_mut().enumerate() {
            *h = i as f32;
        }
        let c = chain(l, &[]);
        assert_eq!(c.len(), 5);
        assert_eq!(c[4].n, 1);
        assert!((c[4].height[0] - 127.5).abs() < 1e-3);
    }

    /// Thirteen threads on 64 texels: 4.9 texels each, 2.5 on the first smaller level and 1.2 on the
    /// second, where a plain average keeps 0.8 * 0.29 of their contrast as a wrong, slower pattern.
    #[test]
    fn threads_are_gone_before_they_turn_into_moire() {
        let n = 64;
        let mut l = flat(n, 0.9);
        for (i, c) in l.albedo.iter_mut().enumerate() {
            let turn = (i % n) as f32 * 13.0 / n as f32 * std::f32::consts::TAU;
            *c = [0.5 + 0.3 * turn.cos(); 3];
        }
        let swing = |l: &Level| {
            let (lo, hi) = l.albedo.iter().fold((f32::MAX, f32::MIN), |(lo, hi), c| {
                (lo.min(c[0]), hi.max(c[0]))
            });
            0.5 * (hi - lo)
        };
        let plain = chain(l.clone(), &[]);
        let calm = chain(l, &[n as f32 / 13.0]);
        assert!(swing(&plain[1]) > 0.2 && swing(&plain[2]) > 0.05);
        assert!(swing(&calm[1]) < 0.08, "{}", swing(&calm[1]));
        assert!(swing(&calm[2]) < 0.005, "{}", swing(&calm[2]));
        // Only the threads go: the colour stays, and so does cloth that is still wide enough.
        assert!((calm[6].albedo[0][0] - 0.5).abs() < 0.01);
        assert_eq!(swing(&calm[0]), swing(&plain[0]));
    }
}
