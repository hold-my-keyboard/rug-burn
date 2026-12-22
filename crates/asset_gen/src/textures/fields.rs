//! Whole-image operations on square scalar fields that wrap around at the edges.

use super::noise::split;
use rayon::prelude::*;

/// Wraps an index into `0..n`. Nearly all of them are inside already, so the division is rare.
#[inline]
pub fn wrap(i: isize, n: usize) -> usize {
    if (i as usize) < n {
        i as usize
    } else {
        i.rem_euclid(n as isize) as usize
    }
}

/// Blurs along x with a box of `2 * radius + 1` texels.
fn box_blur_rows(src: &[f32], n: usize, radius: usize) -> Vec<f32> {
    let mut dst = vec![0.0; src.len()];
    let width = 2 * radius + 1;
    let inv = 1.0 / width as f32;
    dst.par_chunks_mut(n)
        .zip(src.par_chunks(n))
        .for_each(|(out, row)| {
            let r = radius as isize;
            let mut sum: f32 = (-r..=r).map(|i| row[wrap(i, n)]).sum();
            for (x, o) in out.iter_mut().enumerate() {
                *o = sum * inv;
                sum += row[wrap(x as isize + r + 1, n)] - row[wrap(x as isize - r, n)];
            }
        });
    dst
}

/// Blurs along y the same way, but adds up whole rows at a time: walking down single columns of a big
/// image misses the processor's cache at every step.
fn box_blur_columns(src: &[f32], n: usize, radius: usize) -> Vec<f32> {
    let mut dst = vec![0.0; src.len()];
    let inv = 1.0 / (2 * radius + 1) as f32;
    let r = radius as isize;
    let row = |y: isize| {
        let start = wrap(y, n) * n;
        &src[start..start + n]
    };
    // Every band of rows starts a sum of its own, so the bands must not be too low.
    let band = (n / 32).max(64);
    dst.par_chunks_mut(n * band)
        .enumerate()
        .for_each(|(index, out)| {
            let first = (index * band) as isize;
            let mut sum = vec![0.0f32; n];
            for y in first - r..=first + r {
                for (s, v) in sum.iter_mut().zip(row(y)) {
                    *s += v;
                }
            }
            for (k, line) in out.chunks_mut(n).enumerate() {
                for (o, s) in line.iter_mut().zip(&sum) {
                    *o = s * inv;
                }
                let y = first + k as isize;
                for ((s, new), old) in sum.iter_mut().zip(row(y + r + 1)).zip(row(y - r)) {
                    *s += new - old;
                }
            }
        });
    dst
}

/// Box blur in both directions, wrapping at the edges. Radius is in texels.
pub fn box_blur(src: &[f32], n: usize, radius: usize) -> Vec<f32> {
    if radius == 0 {
        return src.to_vec();
    }
    let radius = radius.min(n / 2 - 1);
    box_blur_columns(&box_blur_rows(src, n, radius), n, radius)
}

/// Close to a Gaussian: three box blurs. `sigma` is in texels.
pub fn gaussian(src: &[f32], n: usize, sigma: f32) -> Vec<f32> {
    if sigma < 0.4 {
        return src.to_vec();
    }
    // Three boxes of width w have the variance of a Gaussian with sigma^2 = 3 (w^2 - 1) / 12.
    let radius = (((12.0 * sigma * sigma / 3.0 + 1.0).sqrt() - 1.0) / 2.0)
        .round()
        .max(1.0) as usize;
    let a = box_blur(src, n, radius);
    let b = box_blur(&a, n, radius);
    box_blur(&b, n, radius)
}

/// Height differences to the neighbours: `(d/dx, d/dy)` per texel, in height units per texel, with
/// y running down the image.
pub fn slopes(h: &[f32], n: usize) -> Vec<[f32; 2]> {
    let mut out = vec![[0.0; 2]; h.len()];
    out.par_chunks_mut(n).enumerate().for_each(|(y, row)| {
        let (up, down) = (wrap(y as isize - 1, n) * n, wrap(y as isize + 1, n) * n);
        let here = y * n;
        for (x, o) in row.iter_mut().enumerate() {
            let (l, r) = (wrap(x as isize - 1, n), wrap(x as isize + 1, n));
            // A Sobel-like weighting is smoother than plain differences and keeps thin lines visible.
            let dx = (h[here + r] - h[here + l]) * 2.0
                + (h[up + r] - h[up + l])
                + (h[down + r] - h[down + l]);
            let dy = (h[down + x] - h[up + x]) * 2.0
                + (h[down + l] - h[up + l])
                + (h[down + r] - h[up + r]);
            *o = [dx * 0.125, dy * 0.125];
        }
    });
    out
}

/// How far each texel lies below the blurred surface around it (0 on peaks and flat ground).
/// Radius in texels. This is what crevices, pores and gaps look like to ambient light.
pub fn cavity(h: &[f32], n: usize, radius: usize) -> Vec<f32> {
    let blurred = box_blur(h, n, radius);
    blurred
        .par_iter()
        .zip(h.par_iter())
        .map(|(b, h)| (b - h).max(0.0))
        .collect()
}

/// Smallest and largest value.
pub fn range(h: &[f32]) -> (f32, f32) {
    h.iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)))
}

/// Bilinear lookup with wrap-around; `x` and `y` are in texels.
pub fn sample(f: &[f32], n: usize, x: f32, y: f32) -> f32 {
    let ((xi, tx), (yi, ty)) = (split(x), split(y));
    let (x0, y0) = (wrap(xi as isize, n), wrap(yi as isize, n));
    let (x1, y1) = (wrap(xi as isize + 1, n), wrap(yi as isize + 1, n));
    let a = f[y0 * n + x0] * (1.0 - tx) + f[y0 * n + x1] * tx;
    let b = f[y1 * n + x0] * (1.0 - tx) + f[y1 * n + x1] * tx;
    a * (1.0 - ty) + b * ty
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blur_keeps_the_mean_and_wraps() {
        let n = 32;
        let mut f = vec![0.0; n * n];
        f[0] = 1.0;
        let b = box_blur(&f, n, 2);
        let sum: f32 = b.iter().sum();
        assert!((sum - 1.0).abs() < 1e-4);
        // The spot sits in the corner, so the blur must reach the opposite corners.
        assert!(b[n * n - 1] > 0.0 && b[n - 1] > 0.0 && b[(n - 1) * n] > 0.0);
    }

    /// Both directions are written differently, so they are held against each other.
    #[test]
    fn blur_treats_rows_and_columns_alike() {
        let n = 128;
        let value = |x: usize, y: usize| ((x * 7 + y * 13) % 31) as f32;
        let upright: Vec<f32> = (0..n * n).map(|i| value(i % n, i / n)).collect();
        let lying: Vec<f32> = (0..n * n).map(|i| value(i / n, i % n)).collect();
        for radius in [1, 5, 40] {
            let (a, b) = (box_blur(&upright, n, radius), box_blur(&lying, n, radius));
            for (x, y) in [(0, 0), (5, 90), (64, 63), (127, 1), (77, 127)] {
                let (p, q) = (a[y * n + x], b[x * n + y]);
                assert!((p - q).abs() < 1e-2, "{p} {q} at {x} {y}, radius {radius}");
            }
        }
    }

    #[test]
    fn slope_of_a_ramp() {
        let n = 16;
        let f: Vec<f32> = (0..n * n).map(|i| (i % n) as f32).collect();
        let s = slopes(&f, n);
        assert!((s[5 * n + 5][0] - 1.0).abs() < 1e-5);
        assert!(s[5 * n + 5][1].abs() < 1e-5);
    }
}
