//! Hashing and noise that tiles.
//!
//! Every noise here takes its period in lattice cells. A noise with period `(px, py)` repeats exactly
//! every `px` cells along x and every `py` cells along y, so a texture built from it has no seam.
//! Coordinates are in cells: to get features of `size` centimetres on a tile of `tile` centimetres,
//! use `tile / size` cells (see [`cells`]).

/// 32-bit integer hash with good mixing.
#[inline]
pub fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// Hash of a lattice point and a seed.
#[inline]
pub fn hash2(x: i32, y: i32, seed: u32) -> u32 {
    let h = hash(seed ^ 0x9e37_79b9);
    let h = hash(h ^ x as u32);
    hash(h ^ (y as u32).wrapping_mul(0x85eb_ca6b))
}

/// Maps a hash to `[0, 1)`.
#[inline]
pub fn unit(h: u32) -> f32 {
    (h >> 8) as f32 * (1.0 / 16_777_216.0)
}

/// Uniform random number in `[0, 1)` for a lattice point.
#[inline]
pub fn rnd2(x: i32, y: i32, seed: u32) -> f32 {
    unit(hash2(x, y, seed))
}

/// Number of lattice cells for a feature size, never below one.
#[inline]
pub fn cells(tile_cm: f32, feature_cm: f32) -> u32 {
    ((tile_cm / feature_cm + 0.5) as u32).max(1)
}

/// Whole part, rounded down, and what is left of a number.
///
/// The game is built for every 64-bit processor, and there `f32::floor` is a call into the maths
/// library. A texture needs a hundred million of them, so this does it with a comparison.
#[inline]
pub fn split(x: f32) -> (i32, f32) {
    let cut = x as i32;
    let whole = cut - i32::from(x < cut as f32);
    (whole, x - whole as f32)
}

/// A number rounded up, without the call that [`split`] avoids.
#[inline]
pub fn round_up(x: f32) -> i32 {
    -split(-x).0
}

/// Wraps a position into `0..length`. Nearly all of them are inside already or one length too low, and
/// the remainder of a division is slow.
#[inline]
pub fn wrap_to(x: f32, length: f32) -> f32 {
    if (0.0..length).contains(&x) {
        x
    } else if (-length..0.0).contains(&x) {
        x + length
    } else {
        x.rem_euclid(length)
    }
}

/// Wraps a cell number into `0..period`. Nearly all of them are inside already, and a division would
/// cost as much as the rest of a noise lookup.
#[inline]
pub fn wrap(i: i32, period: u32) -> i32 {
    if (i as u32) < period {
        i
    } else {
        i.rem_euclid(period.max(1) as i32)
    }
}

/// The cell after one that is inside of `0..period` already.
#[inline]
fn after(i: i32, period: u32) -> i32 {
    let next = i + 1;
    if (next as u32) < period { next } else { 0 }
}

/// A small deterministic random stream for building layouts (board lengths, strand positions...).
#[derive(Clone, Debug)]
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Self(hash(seed ^ 0xa511_e9b3))
    }

    /// Next integer.
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        hash(self.0)
    }

    /// Uniform in `[0, 1)`.
    #[inline]
    pub fn unit(&mut self) -> f32 {
        unit(self.next_u32())
    }

    /// Uniform in `[lo, hi)`.
    #[inline]
    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    /// Uniform index below `len` (`len` must not be zero).
    #[inline]
    pub fn index(&mut self, len: usize) -> usize {
        self.next_u32() as usize % len
    }

    /// True with the given probability.
    #[inline]
    pub fn chance(&mut self, p: f32) -> bool {
        self.unit() < p
    }

    /// Roughly normal, mean 0, spread 1 (sum of four uniforms).
    pub fn gauss(&mut self) -> f32 {
        (self.unit() + self.unit() + self.unit() + self.unit() - 2.0) * 1.732
    }
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
fn gradient_at(ix: i32, iy: i32, seed: u32, dx: f32, dy: f32) -> f32 {
    let h = hash2(ix, iy, seed);
    // Eight directions are plenty and much cheaper than sine and cosine.
    let (gx, gy) = match h & 7 {
        0 => (1.0, 0.0),
        1 => (-1.0, 0.0),
        2 => (0.0, 1.0),
        3 => (0.0, -1.0),
        4 => (0.707, 0.707),
        5 => (-0.707, 0.707),
        6 => (0.707, -0.707),
        _ => (-0.707, -0.707),
    };
    gx * dx + gy * dy
}

/// Perlin gradient noise, about `[-1, 1]`.
pub fn gradient(x: f32, y: f32, px: u32, py: u32, seed: u32) -> f32 {
    let ((xi, fx), (yi, fy)) = (split(x), split(y));
    let (u, v) = (fade(fx), fade(fy));
    let (x0, y0) = (wrap(xi, px), wrap(yi, py));
    let (x1, y1) = (after(x0, px), after(y0, py));
    let a = gradient_at(x0, y0, seed, fx, fy);
    let b = gradient_at(x1, y0, seed, fx - 1.0, fy);
    let c = gradient_at(x0, y1, seed, fx, fy - 1.0);
    let d = gradient_at(x1, y1, seed, fx - 1.0, fy - 1.0);
    lerp(lerp(a, b, u), lerp(c, d, u), v) * 1.414
}

/// Fractal sum of [`gradient`] noise, about `[-1, 1]`. Every octave doubles the frequency and the
/// period, so the result still tiles.
pub fn fbm(x: f32, y: f32, px: u32, py: u32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    let (mut fx, mut fy) = (1.0, 1.0);
    for o in 0..octaves {
        let (ppx, ppy) = (px << o, py << o);
        sum += amp * gradient(x * fx, y * fy, ppx, ppy, seed.wrapping_add(o * 0x51));
        norm += amp;
        amp *= 0.5;
        fx *= 2.0;
        fy *= 2.0;
    }
    sum / norm
}

/// Result of a cellular noise lookup.
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    /// Distance to the nearest feature point, in cells.
    pub f1: f32,
    /// Distance to the second nearest.
    pub f2: f32,
    /// Random number in `[0, 1)` that belongs to the nearest cell.
    pub id: f32,
    /// Offset from the nearest feature point to the lookup position.
    pub delta: (f32, f32),
}

/// Cellular (Worley) noise with one jittered feature point per cell.
pub fn worley(x: f32, y: f32, px: u32, py: u32, seed: u32) -> Cell {
    let (xi, yi) = (split(x).0, split(y).0);
    // Squares of the distances have the same order, so the roots can wait until the end.
    let (mut first, mut second) = (f32::MAX, f32::MAX);
    let (mut nearest, mut delta) = (0, (0.0, 0.0));
    for j in -1..=1 {
        let cy = yi + j;
        let row = wrap(cy, py);
        for i in -1..=1 {
            let cx = xi + i;
            let h = hash2(wrap(cx, px), row, seed);
            let fx = cx as f32 + 0.15 + 0.7 * unit(h);
            let fy = cy as f32 + 0.15 + 0.7 * unit(hash(h ^ 0x68bc_21eb));
            let (dx, dy) = (x - fx, y - fy);
            let d = dx * dx + dy * dy;
            if d < first {
                second = first;
                first = d;
                nearest = h;
                delta = (dx, dy);
            } else if d < second {
                second = d;
            }
        }
    }
    Cell {
        f1: first.sqrt(),
        f2: second.sqrt(),
        id: unit(hash(nearest ^ 0x02e5_be93)),
        delta,
    }
}

/// `smoothstep` between two edges.
#[inline]
pub fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Linear blend.
#[inline]
pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Blend of two colours.
#[inline]
pub fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// Clamp to `[0, 1]`.
#[inline]
pub fn sat(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn noise_tiles() {
        for (px, py) in [(4, 4), (7, 3), (16, 2)] {
            for i in 0..20 {
                let (x, y) = (i as f32 * 0.37, i as f32 * 0.21);
                let a = gradient(x, y, px, py, 5);
                let b = gradient(x + px as f32, y + py as f32 * 2.0, px, py, 5);
                assert!((a - b).abs() < 1e-4, "gradient {a} {b}");
                let a = fbm(x, y, px, py, 4, 9);
                let b = fbm(x + px as f32, y + py as f32, px, py, 4, 9);
                assert!((a - b).abs() < 1e-3);
                let a = worley(x, y, px, py, 3);
                let b = worley(x + px as f32, y, px, py, 3);
                assert!((a.f1 - b.f1).abs() < 1e-4 && (a.id - b.id).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn splitting_and_wrapping_are_floor_and_remainder() {
        for i in -400..400 {
            let x = i as f32 * 0.25;
            assert_eq!(split(x), (x.floor() as i32, x - x.floor()), "{x}");
            assert_eq!(round_up(x), x.ceil() as i32, "{x}");
            assert_eq!(wrap_to(x, 24.0), x.rem_euclid(24.0), "{x}");
            for period in [1u32, 7, 64] {
                let inside = wrap(i, period);
                assert_eq!(inside, i.rem_euclid(period as i32));
                assert_eq!(after(inside, period), wrap(i + 1, period));
            }
        }
        assert_eq!((cells(64.0, 10.0), cells(1.0, 50.0)), (6, 1));
    }

    #[test]
    fn noise_stays_in_range() {
        let mut lo = f32::MAX;
        let mut hi = f32::MIN;
        for i in 0..20_000 {
            let v = gradient(i as f32 * 0.113, i as f32 * 0.071, 64, 64, 1);
            lo = lo.min(v);
            hi = hi.max(v);
        }
        assert!(lo > -1.3 && hi < 1.3 && lo < -0.5 && hi > 0.5, "{lo} {hi}");
    }

    #[test]
    fn rng_is_deterministic() {
        let mut a = Rng::new(7);
        let mut b = Rng::new(7);
        for _ in 0..10 {
            assert_eq!(a.next_u32(), b.next_u32());
        }
        assert_ne!(Rng::new(8).next_u32(), Rng::new(7).next_u32());
    }
}
