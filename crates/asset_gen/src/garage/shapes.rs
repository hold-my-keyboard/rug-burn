//! Shapes the things on the bench are made of: bent tubes, cut-out plates, drips of paint.

use crate::mesh::{MeshData, lathe, rounded_box};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

/// A solid cylinder standing on `y = 0`, with a small rounded edge at both ends.
pub fn cylinder(radius: f32, height: f32, edge: f32, segments: u32) -> MeshData {
    let e = edge.min(radius * 0.9).min(height * 0.45);
    turned(
        &[
            (0.0, 0.0),
            (radius - e, 0.0),
            (radius - e * 0.3, e * 0.3),
            (radius, e),
            (radius, height - e),
            (radius - e * 0.3, height - e * 0.3),
            (radius - e, height),
            (0.0, height),
        ],
        segments,
    )
}

/// [`lathe`] with crisp corners: a profile point listed twice makes a hard edge. The axis is closed
/// when the profile starts and ends at radius 0.
pub fn turned(profile: &[(f32, f32)], segments: u32) -> MeshData {
    let mut out = MeshData::default();
    let points: Vec<Vec2> = profile.iter().map(|p| Vec2::new(p.0, p.1)).collect();
    // Runs between hard corners are turned one by one, so their normals do not mix.
    let mut run: Vec<Vec2> = Vec::new();
    for (i, point) in points.iter().enumerate() {
        run.push(*point);
        let corner = i > 0 && i + 1 < points.len() && {
            let before = (*point - points[i - 1]).normalize_or_zero();
            let after = (points[i + 1] - *point).normalize_or_zero();
            before.dot(after) < 0.6
        };
        if corner {
            out.append(&lathe(&run, segments), Transform::IDENTITY);
            run = vec![*point];
        }
    }
    if run.len() > 1 {
        out.append(&lathe(&run, segments), Transform::IDENTITY);
    }
    out
}

/// A round bar along a path, with round ends. `radius` gives the thickness at each point.
pub fn sweep(path: &[Vec3], radius: impl Fn(usize) -> f32, segments: u32) -> MeshData {
    let mut out = MeshData::default();
    if path.len() < 2 {
        return out;
    }
    let along = |i: usize| {
        let before = path[i.saturating_sub(1)];
        let after = path[(i + 1).min(path.len() - 1)];
        (after - before).normalize_or(Vec3::Y)
    };
    // The frame is carried along the path, so the tube does not twist.
    let mut side = along(0).any_orthonormal_vector();
    let mut rings: Vec<(Vec3, Vec3, Vec3, f32, f32, Vec3)> = Vec::new();
    let mut length = 0.0;
    const CAP: usize = 3;
    for i in 0..path.len() {
        let forward = along(i);
        side = (side - forward * side.dot(forward)).normalize_or(forward.any_orthonormal_vector());
        let up = forward.cross(side);
        let r = radius(i);
        if i > 0 {
            length += path[i].distance(path[i - 1]);
        }
        if i == 0 {
            for c in 0..CAP {
                let a = FRAC_PI_2 * (1.0 - c as f32 / CAP as f32);
                let center = path[0] - forward * r * a.sin();
                rings.push((center, side, up, r * a.cos(), length, -forward * a.sin()));
            }
        }
        rings.push((path[i], side, up, r, length, Vec3::ZERO));
        if i + 1 == path.len() {
            for c in 1..=CAP {
                let a = FRAC_PI_2 * c as f32 / CAP as f32;
                let center = path[i] + forward * r * a.sin();
                rings.push((center, side, up, r * a.cos(), length, forward * a.sin()));
            }
        }
    }
    for (center, side, up, r, v, lean) in &rings {
        for s in 0..=segments {
            let (sin, cos) = (s as f32 / segments as f32 * TAU).sin_cos();
            let out_ward = *side * cos + *up * sin;
            let flat = (1.0 - lean.length_squared()).max(0.0).sqrt();
            let u = s as f32 / segments as f32 * TAU * r.max(0.05);
            out.vertex(
                *center + out_ward * *r,
                (out_ward * flat + *lean).normalize_or(out_ward),
                Vec2::new(u, *v),
            );
        }
    }
    let row = segments + 1;
    for ring in 0..rings.len() as u32 - 1 {
        for s in 0..segments {
            let a = ring * row + s;
            out.triangle(a, a + 1, a + row + 1);
            out.triangle(a, a + row + 1, a + row);
        }
    }
    out
}

/// A straight round bar.
pub fn rod(from: Vec3, to: Vec3, radius: f32, segments: u32) -> MeshData {
    sweep(&[from, to], |_| radius, segments)
}

/// Points on a circle arc in the XZ plane, both ends included.
pub fn arc(center: Vec2, radius: f32, from: f32, to: f32, steps: usize) -> Vec<Vec2> {
    (0..=steps)
        .map(|i| {
            let a = from + (to - from) * i as f32 / steps as f32;
            center + Vec2::new(a.cos(), a.sin()) * radius
        })
        .collect()
}

/// A flat plate cut to an outline (x to the right, y to the back, counter-clockwise), lying on
/// `y = 0`, `height` thick, with a chamfer round the top.
pub fn plate(outline: &[Vec2], height: f32, bevel: f32) -> MeshData {
    let mut out = MeshData::default();
    let count = outline.len();
    if count < 3 {
        return out;
    }
    let area: f32 = (0..count)
        .map(|i| outline[i].perp_dot(outline[(i + 1) % count]))
        .sum();
    let ccw: Vec<Vec2> = if area < 0.0 {
        outline.iter().rev().copied().collect()
    } else {
        outline.to_vec()
    };
    // Outline moved inwards by the chamfer, along the corner bisectors.
    let inner: Vec<Vec2> = (0..count)
        .map(|i| {
            let a = (ccw[i] - ccw[(i + count - 1) % count]).normalize_or_zero();
            let b = (ccw[(i + 1) % count] - ccw[i]).normalize_or_zero();
            let (na, nb) = (Vec2::new(-a.y, a.x), Vec2::new(-b.y, b.x));
            let bisector = (na + nb).normalize_or(na);
            ccw[i] + bisector * bevel / bisector.dot(na).max(0.35)
        })
        .collect();
    // y of the outline points to the back, which is -Z.
    let at = |p: Vec2, y: f32| Vec3::new(p.x, y, -p.y);
    let top: Vec<u32> = inner
        .iter()
        .map(|p| out.vertex(at(*p, height), Vec3::Y, *p))
        .collect();
    let bottom: Vec<u32> = ccw
        .iter()
        .map(|p| out.vertex(at(*p, 0.0), Vec3::NEG_Y, *p))
        .collect();
    for [a, b, c] in triangulate(&inner) {
        out.triangle(top[a], top[b], top[c]);
    }
    for [a, b, c] in triangulate(&ccw) {
        out.triangle(bottom[a], bottom[c], bottom[b]);
    }
    let mut run = 0.0;
    for i in 0..count {
        let j = (i + 1) % count;
        let edge = (ccw[j] - ccw[i]).normalize_or_zero();
        let outward = at(Vec2::new(edge.y, -edge.x), 0.0);
        let step = ccw[i].distance(ccw[j]);
        let band = |out: &mut MeshData, p: [Vec3; 4], normal: Vec3, low: f32, high: f32| {
            let uv = [
                (run, low),
                (run + step, low),
                (run + step, high),
                (run, high),
            ];
            let v: Vec<u32> = p
                .iter()
                .zip(uv)
                .map(|(p, uv)| out.vertex(*p, normal, Vec2::new(uv.0, uv.1)))
                .collect();
            out.triangle(v[0], v[1], v[2]);
            out.triangle(v[0], v[2], v[3]);
        };
        let wall = height - bevel;
        band(
            &mut out,
            [
                at(ccw[i], 0.0),
                at(ccw[j], 0.0),
                at(ccw[j], wall),
                at(ccw[i], wall),
            ],
            outward,
            0.0,
            wall,
        );
        if bevel > 0.0 {
            band(
                &mut out,
                [
                    at(ccw[i], wall),
                    at(ccw[j], wall),
                    at(inner[j], height),
                    at(inner[i], height),
                ],
                (outward + Vec3::Y).normalize(),
                wall,
                height,
            );
        }
        run += step;
    }
    out
}

/// Ear clipping. The outline is counter-clockwise and does not cross itself.
fn triangulate(outline: &[Vec2]) -> Vec<[usize; 3]> {
    let mut left: Vec<usize> = (0..outline.len()).collect();
    let mut triangles = Vec::with_capacity(outline.len().saturating_sub(2));
    while left.len() > 3 {
        let n = left.len();
        let ear = (0..n).find(|&i| {
            let [a, b, c] = [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
            let (pa, pb, pc) = (outline[a], outline[b], outline[c]);
            let turn = (pb - pa).perp_dot(pc - pb);
            turn > 0.0
                && !left.iter().any(|&p| {
                    p != a && p != b && p != c && {
                        let q = outline[p];
                        (pb - pa).perp_dot(q - pa) >= 0.0
                            && (pc - pb).perp_dot(q - pb) >= 0.0
                            && (pa - pc).perp_dot(q - pc) >= 0.0
                    }
                })
        });
        // A sliver of an outline may have no proper ear: cut any corner rather than never end.
        let i = ear.unwrap_or(0);
        triangles.push([left[(i + n - 1) % n], left[i], left[(i + 1) % n]]);
        left.remove(i);
    }
    triangles.push([left[0], left[1], left[2]]);
    triangles
}

/// Small repeatable random numbers for placing things.
pub struct Dice(u32);

impl Dice {
    pub fn new(seed: u32) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9) | 1)
    }

    /// 0 to 1.
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.roll()
    }
}

/// A dried drop of paint: an irregular, flat dome on `y = 0`.
pub fn splat(radius: f32, height: f32, dice: &mut Dice) -> MeshData {
    let mut out = MeshData::default();
    const SPOKES: u32 = 26;
    const RINGS: u32 = 4;
    let waves: Vec<(f32, f32, f32)> = (2..6)
        .map(|n| (n as f32, dice.between(0.02, 0.16), dice.between(0.0, TAU)))
        .collect();
    let reach = |a: f32| {
        radius
            * (1.0
                + waves
                    .iter()
                    .map(|(n, w, p)| w * (a * n + p).sin())
                    .sum::<f32>())
    };
    let middle = out.vertex(Vec3::Y * height, Vec3::Y, Vec2::ZERO);
    for ring in 1..=RINGS {
        let t = ring as f32 / RINGS as f32;
        for s in 0..=SPOKES {
            let a = s as f32 / SPOKES as f32 * TAU;
            let (sin, cos) = a.sin_cos();
            let r = reach(a) * t;
            // Flat on top, steep at the rim: that is how a drop dries.
            let y = height * (1.0 - t.powi(4));
            let lean = 4.0 * height * t.powi(3) / radius;
            out.vertex(
                Vec3::new(cos * r, y, -sin * r),
                Vec3::new(cos * lean, 1.0, -sin * lean).normalize(),
                Vec2::new(cos * r, sin * r),
            );
        }
    }
    let row = SPOKES + 1;
    for s in 0..SPOKES {
        out.triangle(middle, 1 + s, 2 + s);
        for ring in 0..RINGS - 1 {
            let a = 1 + ring * row + s;
            out.triangle(a, a + row, a + row + 1);
            out.triangle(a, a + row + 1, a + 1);
        }
    }
    out
}

/// A box standing on `y = 0`, with rounded edges.
pub fn block(size: Vec3, edge: f32) -> MeshData {
    rounded_box(size / 2.0, edge, 3)
        .transformed(Transform::from_translation(Vec3::Y * size.y / 2.0))
}

/// Digits and a few letters as thin raised strokes lying on `y = 0`, `size` tall, starting at the
/// origin and reading along `+X`. Used for scales and labels.
pub fn lettering(text: &str, size: f32, stroke: f32, height: f32) -> MeshData {
    // Seven segments: top, upper right, lower right, bottom, lower left, upper left, middle.
    let segments = |c: char| -> u8 {
        match c {
            '0' => 0b011_1111,
            '1' => 0b000_0110,
            '2' => 0b101_1011,
            '3' => 0b100_1111,
            '4' => 0b110_0110,
            '5' => 0b110_1101,
            '6' => 0b111_1101,
            '7' => 0b000_0111,
            '8' => 0b111_1111,
            '9' => 0b110_1111,
            '-' => 0b100_0000,
            _ => 0,
        }
    };
    let (w, h) = (size * 0.52, size);
    let mut out = MeshData::default();
    let mut x = 0.0;
    for c in text.chars() {
        let on = segments(c);
        let ends = [
            ((0.0, h), (w, h)),
            ((w, h), (w, h / 2.0)),
            ((w, h / 2.0), (w, 0.0)),
            ((0.0, 0.0), (w, 0.0)),
            ((0.0, h / 2.0), (0.0, 0.0)),
            ((0.0, h), (0.0, h / 2.0)),
            ((0.0, h / 2.0), (w, h / 2.0)),
        ];
        for (bit, (a, b)) in ends.into_iter().enumerate() {
            if on & (1 << bit) != 0 {
                let (a, b) = (Vec2::from(a), Vec2::from(b));
                let long = (b - a).length() + stroke;
                let flat = a.y == b.y;
                let half = if flat {
                    Vec3::new(long / 2.0, height / 2.0, stroke / 2.0)
                } else {
                    Vec3::new(stroke / 2.0, height / 2.0, long / 2.0)
                };
                let middle = (a + b) / 2.0;
                out.append(
                    &rounded_box(half, 0.0, 1),
                    Transform::from_xyz(x + middle.x, height / 2.0, -middle.y),
                );
            }
        }
        x += if c == ' ' { w * 0.7 } else { w + size * 0.22 };
    }
    out
}

#[cfg(test)]
pub(super) fn assert_outward(name: &str, mesh: &MeshData) {
    let mut wrong = 0;
    for t in mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| mesh.positions[i as usize]);
        let face = (b - a).cross(c - a);
        let normal: Vec3 = t.iter().map(|i| mesh.normals[*i as usize]).sum();
        if face.length() > 1e-6 && face.dot(normal) < 0.0 {
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0, "{name}: {wrong} inside-out triangles");
    assert!(
        mesh.normals.iter().all(|n| (n.length() - 1.0).abs() < 1e-2),
        "{name}: normals are not unit length"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_face_outward() {
        assert_outward("cylinder", &cylinder(2.0, 5.0, 0.2, 24));
        assert_outward("splat", &splat(1.0, 0.05, &mut Dice::new(3)));
        assert_outward("lettering", &lettering("0123456789", 1.0, 0.1, 0.05));
        let bent = [
            Vec3::ZERO,
            Vec3::Y,
            Vec3::new(1.0, 2.0, 0.5),
            Vec3::new(3.0, 2.0, 1.0),
        ];
        assert_outward("sweep", &sweep(&bent, |i| 0.2 + i as f32 * 0.05, 12));
        // An L: a corner that points inwards must not be filled.
        let l = [
            (0.0, 0.0),
            (3.0, 0.0),
            (3.0, 1.0),
            (1.0, 1.0),
            (1.0, 3.0),
            (0.0, 3.0),
        ]
        .map(|(x, y)| Vec2::new(x, y));
        let plate = plate(&l, 0.5, 0.05);
        assert_outward("plate", &plate);
        let top: f32 = triangulate(&l)
            .iter()
            .map(|[a, b, c]| (l[*b] - l[*a]).perp_dot(l[*c] - l[*a]) / 2.0)
            .sum();
        assert!((top - 5.0).abs() < 1e-4, "{top}");
    }

    #[test]
    fn a_clockwise_outline_works_too() {
        let square = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)].map(|(x, y)| Vec2::new(x, y));
        assert_outward("plate", &plate(&square, 0.2, 0.02));
    }
}
