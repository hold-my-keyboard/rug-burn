//! Drawing thin things that wrap around the edges of the tile: fibres, scratches, hairs, specks.
//!
//! The image is cut into bands of rows; every band draws the pieces that touch it, so all cores work
//! without ever writing to the same texel.

use super::fields::wrap;
use super::noise::{round_up, split};
use rayon::prelude::*;

/// A straight piece of a line or fibre. Positions and sizes are in centimetres; positions may lie
/// outside the tile and wrap around.
#[derive(Clone, Copy, Debug, Default)]
pub struct Piece {
    pub a: [f32; 2],
    pub b: [f32; 2],
    /// Height of the centre line at both ends. For flat lines: how strong the line is.
    pub z: [f32; 2],
    /// Half thickness at both ends.
    pub r: [f32; 2],
    /// Distance along the whole strand at both ends.
    pub s: [f32; 2],
    /// Number of the strand.
    pub id: u32,
}

/// The topmost fibre at a texel.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub z: f32,
    /// Number of the strand, [`Hit::NOTHING`] where there is none.
    pub id: u32,
    /// Distance along the strand.
    pub s: f32,
    /// Position across the strand, -1 to 1.
    pub c: f32,
    /// Direction of the strand: x and y of a unit vector.
    pub dir: [f32; 2],
}

impl Hit {
    pub const NOTHING: u32 = u32::MAX;
}

/// Rows per band.
const BAND: usize = 32;

/// Lets every band of rows draw the items that touch it. `rows` gives the range of rows an item
/// covers (it may leave the image on both sides); `draw` gets the item, the first row of the band, the
/// number to add to the item's rows to land in this band, and the texels of the band.
pub fn bands<P: Send, T: Sync>(
    out: &mut [P],
    n: usize,
    items: &[T],
    rows: impl Fn(&T) -> (f32, f32),
    draw: impl Fn(&T, usize, isize, &mut [P]) + Sync,
) {
    let count = n.div_ceil(BAND);
    let mut bins: Vec<Vec<(u32, isize)>> = vec![Vec::new(); count];
    let size = n as isize;
    for (i, item) in items.iter().enumerate() {
        let (lo, hi) = rows(item);
        let (lo, hi) = (lo.floor() as isize, hi.ceil() as isize);
        for turn in lo.div_euclid(size)..=hi.div_euclid(size) {
            let shift = -turn * size;
            let first = (lo + shift).max(0) as usize / BAND;
            let last = (hi + shift).min(size - 1) as usize / BAND;
            for bin in &mut bins[first..=last] {
                bin.push((i as u32, shift));
            }
        }
    }
    out.par_chunks_mut(BAND * n)
        .zip(bins.par_iter())
        .enumerate()
        .for_each(|(band, (texels, bin))| {
            for &(i, shift) in bin {
                draw(&items[i as usize], band * BAND, shift, texels);
            }
        });
}

/// Calls `f(texel in band, position along 0..1, signed distance in texels)` for every texel closer
/// than the thickness plus `margin` texels to the piece.
#[inline]
fn visit(
    p: &Piece,
    px: f32,
    n: usize,
    first_row: usize,
    shift: isize,
    rows: usize,
    margin: f32,
    mut f: impl FnMut(usize, f32, f32),
) {
    let inv = 1.0 / px;
    let (ax, ay) = (p.a[0] * inv - 0.5, p.a[1] * inv - 0.5 + shift as f32);
    let (dx, dy) = ((p.b[0] - p.a[0]) * inv, (p.b[1] - p.a[1]) * inv);
    let len2 = dx * dx + dy * dy;
    let (inv_len2, len) = (if len2 > 1e-9 { 1.0 / len2 } else { 0.0 }, len2.sqrt());
    let reach = p.r[0].max(p.r[1]) * inv + margin;
    let y0 = ((ay.min(ay + dy) - reach).ceil().max(first_row as f32)) as isize;
    let y1 = ((ay.max(ay + dy) + reach).floor()).min((first_row + rows - 1) as f32) as isize;
    let (left, right) = (ax.min(ax + dx) - reach, ax.max(ax + dx) + reach);
    for y in y0..=y1 {
        let ry = y as f32 - ay;
        // Only the part of the row inside the stripe around the line.
        let (mut x0, mut x1) = (left, right);
        if dy.abs() > 1e-3 {
            let middle = ax + ry * dx / dy;
            let half = reach * len / dy.abs();
            x0 = x0.max(middle - half);
            x1 = x1.min(middle + half);
        }
        let row = (y as usize - first_row) * n;
        for x in round_up(x0) as isize..=split(x1).0 as isize {
            let rx = x as f32 - ax;
            let t = ((rx * dx + ry * dy) * inv_len2).clamp(0.0, 1.0);
            let (ex, ey) = (rx - dx * t, ry - dy * t);
            let distance = (ex * ex + ey * ey).sqrt();
            if distance <= reach {
                let side = if dx * ry - dy * rx < 0.0 { -1.0 } else { 1.0 };
                f(row + wrap(x, n), t, distance * side);
            }
        }
    }
}

fn row_range(p: &Piece, px: f32, margin: f32) -> (f32, f32) {
    let reach = p.r[0].max(p.r[1]) / px + margin;
    let (a, b) = (p.a[1] / px - 0.5, p.b[1] / px - 0.5);
    (a.min(b) - reach, a.max(b) + reach)
}

#[inline]
fn lerp(v: [f32; 2], t: f32) -> f32 {
    v[0] + (v[1] - v[0]) * t
}

/// The most that [`strands`] lets a surface rise above the centre line, in units of the radius. A round
/// rod reaches 1, a yarn of several plies a few percent more.
const HIGHEST: f32 = 1.1;

/// Draws fibres as solid rods and keeps the topmost one at every texel. `relief(piece, s, c)` is the
/// height of the rod's surface above its centre line in units of its radius (minus infinity where it has
/// a notch, never more than 1.1); a round rod is
/// `sqrt(1 - c * c)`.
pub fn strands(
    n: usize,
    tile: f32,
    pieces: &[Piece],
    relief: impl Fn(&Piece, f32, f32) -> f32 + Sync,
) -> Vec<Hit> {
    let px = tile / n as f32;
    let empty = Hit {
        z: f32::NEG_INFINITY,
        id: Hit::NOTHING,
        s: 0.0,
        c: 0.0,
        dir: [0.0, 1.0],
    };
    let mut out = vec![empty; n * n];
    bands(
        &mut out,
        n,
        pieces,
        |p| row_range(p, px, 0.0),
        |p, first_row, shift, texels| {
            let rows = texels.len() / n;
            let (dx, dy) = (p.b[0] - p.a[0], p.b[1] - p.a[1]);
            let inv = 1.0 / (dx * dx + dy * dy).sqrt().max(1e-6);
            let dir = [dx * inv, dy * inv];
            visit(p, px, n, first_row, shift, rows, 0.0, |i, t, d| {
                let r = lerp(p.r, t);
                let c = d * px / r;
                if c.abs() >= 1.0 {
                    return;
                }
                let middle = lerp(p.z, t);
                let hit = &mut texels[i];
                // Most of a pile lies under something else; its shape need not be worked out.
                if middle + HIGHEST * r <= hit.z {
                    return;
                }
                let s = lerp(p.s, t);
                let z = middle + r * relief(p, s, c);
                if z > hit.z {
                    *hit = Hit {
                        z,
                        id: p.id,
                        s,
                        c,
                        dir,
                    };
                }
            });
        },
    );
    out
}

/// Draws flat, soft-edged lines; `z` is their strength and the strongest wins. Lines thinner than a
/// texel become fainter instead of broken.
pub fn lines(n: usize, tile: f32, pieces: &[Piece]) -> Vec<f32> {
    let px = tile / n as f32;
    let mut out = vec![0.0f32; n * n];
    bands(
        &mut out,
        n,
        pieces,
        |p| row_range(p, px, 1.0),
        |p, first_row, shift, texels| {
            let rows = texels.len() / n;
            visit(p, px, n, first_row, shift, rows, 1.0, |i, t, d| {
                let r = lerp(p.r, t) / px;
                let shown = r.max(0.5);
                let cover = (shown - d.abs() + 0.5).clamp(0.0, 1.0) * (r / shown);
                texels[i] = texels[i].max(cover * lerp(p.z, t));
            });
        },
    );
    out
}

/// Turns points into connected pieces. `point(i)` returns x, y, z and radius of the i-th point.
pub fn polyline(
    out: &mut Vec<Piece>,
    id: u32,
    count: usize,
    mut point: impl FnMut(usize) -> [f32; 4],
) {
    let mut last = point(0);
    let mut along = 0.0;
    for i in 1..count {
        let next = point(i);
        let step = ((next[0] - last[0]).powi(2) + (next[1] - last[1]).powi(2)).sqrt();
        out.push(Piece {
            a: [last[0], last[1]],
            b: [next[0], next[1]],
            z: [last[2], next[2]],
            r: [last[3], next[3]],
            s: [along, along + step],
            id,
        });
        along += step;
        last = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_across_the_corner_wraps() {
        let n = 64;
        let p = Piece {
            a: [-0.5, -0.5],
            b: [0.5, 0.5],
            z: [1.0; 2],
            r: [0.1; 2],
            ..Piece::default()
        };
        let f = lines(n, 6.4, &[p]);
        assert!(f[0] > 0.9, "{}", f[0]);
        // The part left of and above the corner shows up on the other side.
        assert!(f[(n - 3) * n + n - 3] > 0.9);
        assert!(f[(n / 2) * n + n / 2] == 0.0);
    }

    #[test]
    fn the_upper_strand_wins() {
        let rod = |z: f32, id: u32| Piece {
            a: [0.0, 3.2],
            b: [6.4, 3.2],
            z: [z; 2],
            r: [0.3; 2],
            s: [0.0, 6.4],
            id,
        };
        let hits = strands(64, 6.4, &[rod(0.5, 7), rod(0.1, 8)], |_, _, c| {
            (1.0 - c * c).sqrt()
        });
        let hit = hits[32 * 64 + 20];
        assert_eq!(hit.id, 7);
        assert!((hit.z - 0.8).abs() < 0.03 && (hit.s - 2.0).abs() < 0.1);
        assert_eq!(hits[0].id, Hit::NOTHING);
    }

    #[test]
    fn thin_lines_fade_instead_of_breaking() {
        let p = Piece {
            a: [0.0, 3.2],
            b: [6.4, 3.3],
            z: [1.0; 2],
            r: [0.01; 2],
            ..Piece::default()
        };
        let f = lines(64, 6.4, &[p]);
        for x in 2..62 {
            let column: f32 = (0..64).map(|y| f[y * 64 + x]).sum();
            assert!(column > 0.1 && column < 0.45, "{x}: {column}");
        }
    }
}
