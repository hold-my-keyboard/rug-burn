//! Soft shapes: balls and tapered limbs that melt into each other, turned into one closed skin. For animals and
//! moulded plastic figures, whose parts would show hard seams if they were only pushed into each other.

use crate::mesh::MeshData;
use bevy::prelude::*;
use std::collections::HashMap;

/// One ingredient of a [`Blob`].
#[derive(Clone, Copy, Debug)]
enum Lump {
    /// A ball stretched by three radii, turned.
    Egg {
        center: Vec3,
        radii: Vec3,
        turn: Quat,
    },
    /// A limb with round ends of different thickness.
    Limb {
        from: Vec3,
        to: Vec3,
        thick: f32,
        thin: f32,
    },
}

impl Lump {
    fn distance(&self, p: Vec3) -> f32 {
        match *self {
            Self::Egg {
                center,
                radii,
                turn,
            } => {
                let q = turn.inverse() * (p - center);
                // Close to exact near the surface, which is where it counts.
                let a = (q / radii).length();
                let b = (q / (radii * radii)).length();
                if b < 1e-6 {
                    -radii.min_element()
                } else {
                    a * (a - 1.0) / b
                }
            }
            Self::Limb {
                from,
                to,
                thick,
                thin,
            } => {
                let axis = to - from;
                let t = ((p - from).dot(axis) / axis.length_squared().max(1e-9)).clamp(0.0, 1.0);
                p.distance(from + axis * t) - thick - (thin - thick) * t
            }
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        match *self {
            Self::Egg { center, radii, .. } => {
                let r = Vec3::splat(radii.max_element());
                (center - r, center + r)
            }
            Self::Limb {
                from,
                to,
                thick,
                thin,
            } => {
                let r = Vec3::splat(thick.max(thin));
                (from.min(to) - r, from.max(to) + r)
            }
        }
    }
}

/// A sum of soft lumps. `melt` is how wide the joint between two of them is.
#[derive(Clone, Debug)]
pub struct Blob {
    lumps: Vec<(Lump, f32)>,
    /// Shapes cut out: eye sockets, mouths, flat feet.
    cuts: Vec<(Lump, f32)>,
    floor: Option<f32>,
}

impl Default for Blob {
    fn default() -> Self {
        Self::new()
    }
}

impl Blob {
    pub fn new() -> Self {
        Self {
            lumps: Vec::new(),
            cuts: Vec::new(),
            floor: None,
        }
    }

    pub fn egg(mut self, center: Vec3, radii: Vec3, turn: Quat, melt: f32) -> Self {
        let lump = Lump::Egg {
            center,
            radii,
            turn,
        };
        self.lumps.push((lump, melt));
        self
    }

    pub fn limb(mut self, from: Vec3, to: Vec3, thick: f32, thin: f32, melt: f32) -> Self {
        let lump = Lump::Limb {
            from,
            to,
            thick,
            thin,
        };
        self.lumps.push((lump, melt));
        self
    }

    /// A limb through several points, each with its radius.
    pub fn chain(mut self, points: &[(Vec3, f32)], melt: f32) -> Self {
        for pair in points.windows(2) {
            self = self.limb(pair[0].0, pair[1].0, pair[0].1, pair[1].1, melt);
        }
        self
    }

    /// Takes a ball-like hollow out, with an edge rounded by `soft`.
    pub fn hollow(mut self, center: Vec3, radii: Vec3, turn: Quat, soft: f32) -> Self {
        let lump = Lump::Egg {
            center,
            radii,
            turn,
        };
        self.cuts.push((lump, soft));
        self
    }

    /// Cuts everything off below this height, so that it stands.
    pub fn flat_below(mut self, height: f32) -> Self {
        self.floor = Some(height);
        self
    }

    pub fn distance(&self, p: Vec3) -> f32 {
        let mut d = f32::MAX;
        for (lump, melt) in &self.lumps {
            let e = lump.distance(p);
            d = if d == f32::MAX {
                e
            } else {
                melt_min(d, e, *melt)
            };
        }
        for (lump, soft) in &self.cuts {
            d = -melt_min(-d, lump.distance(p), *soft);
        }
        if let Some(floor) = self.floor {
            d = -melt_min(-d, p.y - floor, 0.12);
        }
        d
    }

    /// Direction in which the distance grows: the normal of the skin.
    fn normal(&self, p: Vec3, step: f32) -> Vec3 {
        let e = |axis: Vec3| self.distance(p + axis * step) - self.distance(p - axis * step);
        Vec3::new(e(Vec3::X), e(Vec3::Y), e(Vec3::Z)).normalize_or(Vec3::Y)
    }

    /// The skin, sampled on a grid with this cell size. UVs wrap around the vertical axis.
    pub fn mesh(&self, cell: f32) -> MeshData {
        let mut out = MeshData::default();
        let bounds = self.lumps.iter().map(|(lump, _)| lump.bounds());
        let Some((lo, hi)) = bounds.reduce(|(a, b), (c, d)| (a.min(c), b.max(d))) else {
            return out;
        };
        let origin = lo - cell * 2.5;
        let count = ((hi - lo) / cell + 5.0).ceil().as_uvec3() + 1;
        let index = |x: u32, y: u32, z: u32| (x + count.x * (y + count.y * z)) as usize;
        let at = |x: u32, y: u32, z: u32| origin + Vec3::new(x as f32, y as f32, z as f32) * cell;
        let mut field = vec![0.0f32; (count.x * count.y * count.z) as usize];
        for z in 0..count.z {
            for y in 0..count.y {
                for x in 0..count.x {
                    field[index(x, y, z)] = self.distance(at(x, y, z));
                }
            }
        }
        // One vertex in every cell that the skin passes, where it lies best on the skin.
        let mut vertex_of: HashMap<usize, u32> = HashMap::new();
        for z in 0..count.z - 1 {
            for y in 0..count.y - 1 {
                for x in 0..count.x - 1 {
                    let mut sum = Vec3::ZERO;
                    let mut crossings = 0;
                    for (a, b) in CELL_EDGES {
                        let corner = |c: u32| (x + (c & 1), y + (c >> 1 & 1), z + (c >> 2));
                        let ((ax, ay, az), (bx, by, bz)) = (corner(a), corner(b));
                        let (da, db) = (field[index(ax, ay, az)], field[index(bx, by, bz)]);
                        if (da < 0.0) != (db < 0.0) {
                            sum += at(ax, ay, az).lerp(at(bx, by, bz), da / (da - db));
                            crossings += 1;
                        }
                    }
                    if crossings == 0 {
                        continue;
                    }
                    let mut p = sum / crossings as f32;
                    // Two small steps along the normal put it exactly on the skin.
                    for _ in 0..2 {
                        let n = self.normal(p, cell * 0.1);
                        p -= n * self.distance(p).clamp(-cell * 0.5, cell * 0.5);
                    }
                    let n = self.normal(p, cell * 0.15);
                    let around = p.z.atan2(p.x) * Vec2::new(p.x, p.z).length().max(1.0);
                    let id = out.vertex(p, n, Vec2::new(around, p.y));
                    vertex_of.insert(index(x, y, z), id);
                }
            }
        }
        // One quad for every grid edge that the skin crosses.
        for z in 1..count.z - 1 {
            for y in 1..count.y - 1 {
                for x in 1..count.x - 1 {
                    let here = field[index(x, y, z)];
                    for (next, u, v) in [
                        ((1, 0, 0), (0, 1, 0), (0, 0, 1)),
                        ((0, 1, 0), (0, 0, 1), (1, 0, 0)),
                        ((0, 0, 1), (1, 0, 0), (0, 1, 0)),
                    ] {
                        let there = field[index(x + next.0, y + next.1, z + next.2)];
                        if (here < 0.0) == (there < 0.0) {
                            continue;
                        }
                        let cell_at = |du: u32, dv: u32| {
                            let (cx, cy, cz) = (
                                x - du * u.0 - dv * v.0,
                                y - du * u.1 - dv * v.1,
                                z - du * u.2 - dv * v.2,
                            );
                            vertex_of.get(&index(cx, cy, cz)).copied()
                        };
                        let quad = [cell_at(0, 0), cell_at(1, 0), cell_at(1, 1), cell_at(0, 1)];
                        let [Some(a), Some(b), Some(c), Some(d)] = quad else {
                            continue;
                        };
                        if here < 0.0 {
                            quad_of(&mut out, [a, b, c, d]);
                        } else {
                            quad_of(&mut out, [a, d, c, b]);
                        }
                    }
                }
            }
        }
        out
    }
}

/// Splits a quad along its shorter diagonal.
fn quad_of(out: &mut MeshData, [a, b, c, d]: [u32; 4]) {
    let p = |i: u32| out.positions[i as usize];
    if p(a).distance_squared(p(c)) <= p(b).distance_squared(p(d)) {
        out.triangle(a, b, c);
        out.triangle(a, c, d);
    } else {
        out.triangle(b, c, d);
        out.triangle(b, d, a);
    }
}

/// The smaller of two distances, rounded where they are nearly equal.
fn melt_min(a: f32, b: f32, width: f32) -> f32 {
    if width <= 1e-4 {
        return a.min(b);
    }
    let h = (width - (a - b).abs()).max(0.0) / width;
    a.min(b) - h * h * h * width / 6.0
}

/// Corners are numbered by their bits: x, y, z.
const CELL_EDGES: [(u32, u32); 12] = [
    (0, 1),
    (2, 3),
    (4, 5),
    (6, 7),
    (0, 2),
    (1, 3),
    (4, 6),
    (5, 7),
    (0, 4),
    (1, 5),
    (2, 6),
    (3, 7),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;

    #[test]
    fn a_ball_is_round_closed_and_faces_outward() {
        let blob = Blob::new().egg(
            Vec3::new(1.0, 2.0, 3.0),
            Vec3::splat(2.0),
            Quat::IDENTITY,
            0.0,
        );
        let mesh = blob.mesh(0.3);
        let report = analyze(&mesh);
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!((report.volume / 33.5 - 1.0).abs() < 0.03, "{report:?}");
        for p in &mesh.positions {
            assert!((p.distance(Vec3::new(1.0, 2.0, 3.0)) - 2.0).abs() < 0.01);
        }
    }

    #[test]
    fn limbs_melt_together_and_stand_flat() {
        let blob = Blob::new()
            .chain(
                &[
                    (Vec3::new(-3.0, 3.0, 0.0), 1.0),
                    (Vec3::new(0.0, 4.0, 0.0), 1.4),
                    (Vec3::new(4.0, 3.0, 0.0), 0.5),
                ],
                0.6,
            )
            .limb(Vec3::new(0.0, 4.0, 0.0), Vec3::ZERO, 0.8, 0.7, 0.8)
            .flat_below(0.0);
        let report = analyze(&blob.mesh(0.25));
        assert_eq!((report.open_edges, report.flipped), (0, 0), "{report:?}");
        assert!(report.min.y.abs() < 0.06, "{report:?}");
    }
}
