//! Pictures of the room taken in all directions from a few places, blurred step by step: what
//! shiny things reflect when nothing better is known.

use super::trace::{Tracer, parallel};
use super::volume::{LightVolume, outgoing};
use bevy::math::{Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Pixels along the edge of a cube face, sharpest level.
pub const FACE: usize = 128;
/// Levels from sharp (roughness 0) to fully rough (roughness 1): 128, 64, 32, 16, 8, 4.
pub const LEVELS: usize = 6;
/// How many places at most. The shader has room for this many.
pub const MAX_PROBES: usize = 8;
/// Free space a probe wants around it, in units.
const ELBOW_ROOM: f32 = 7.0;
/// Rays per blurred pixel.
const BLUR_RAYS: usize = 64;

/// One probe: six faces, each with all levels, sharpest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Probe {
    pub position: Vec3,
    pub faces: Vec<Vec<Vec3>>,
}

/// Number of pixels of one face with all levels.
pub const fn face_len() -> usize {
    let mut sum = 0;
    let mut level = 0;
    while level < LEVELS {
        sum += (FACE >> level) * (FACE >> level);
        level += 1;
    }
    sum
}

/// World direction of a pixel. Cube maps are left-handed, so z is mirrored, as in Bevy.
fn direction(face: usize, at: Vec2) -> Vec3 {
    let (u, v) = (at.x, at.y);
    let d = match face {
        0 => Vec3::new(1.0, -v, -u),
        1 => Vec3::new(-1.0, -v, u),
        2 => Vec3::new(u, 1.0, v),
        3 => Vec3::new(u, -1.0, -v),
        4 => Vec3::new(u, -v, 1.0),
        _ => Vec3::new(-u, -v, -1.0),
    };
    (d * Vec3::new(1.0, 1.0, -1.0)).normalize()
}

/// The face and the place on it (-1 to 1) for a world direction.
fn place(direction: Vec3) -> (usize, Vec2) {
    let d = direction * Vec3::new(1.0, 1.0, -1.0);
    let a = d.abs();
    if a.x >= a.y && a.x >= a.z {
        if d.x > 0.0 {
            (0, Vec2::new(-d.z, -d.y) / a.x)
        } else {
            (1, Vec2::new(d.z, -d.y) / a.x)
        }
    } else if a.y >= a.z {
        if d.y > 0.0 {
            (2, Vec2::new(d.x, d.z) / a.y)
        } else {
            (3, Vec2::new(d.x, -d.z) / a.y)
        }
    } else if d.z > 0.0 {
        (4, Vec2::new(d.x, -d.y) / a.z)
    } else {
        (5, Vec2::new(-d.x, -d.y) / a.z)
    }
}

/// One level of a cube map.
struct Level {
    size: usize,
    faces: Vec<Vec<Vec3>>,
}

impl Level {
    fn fetch(&self, direction: Vec3) -> Vec3 {
        let (face, at) = place(direction);
        let at = (at * 0.5 + 0.5) * self.size as f32 - 0.5;
        let base = at.floor();
        let part = at - base;
        let last = self.size as f32 - 1.0;
        let pixel = |dx: f32, dy: f32| {
            let x = (base.x + dx).clamp(0.0, last) as usize;
            let y = (base.y + dy).clamp(0.0, last) as usize;
            self.faces[face][y * self.size + x]
        };
        let top = pixel(0.0, 0.0).lerp(pixel(1.0, 0.0), part.x);
        let bottom = pixel(0.0, 1.0).lerp(pixel(1.0, 1.0), part.x);
        top.lerp(bottom, part.y)
    }

    fn halved(&self) -> Self {
        let size = self.size / 2;
        let faces = self
            .faces
            .iter()
            .map(|face| {
                (0..size * size)
                    .map(|i| {
                        let (x, y) = (i % size * 2, i / size * 2);
                        let at = |x, y| face[y * self.size + x];
                        (at(x, y) + at(x + 1, y) + at(x, y + 1) + at(x + 1, y + 1)) / 4.0
                    })
                    .collect()
            })
            .collect();
        Self { size, faces }
    }
}

fn pixel_direction(face: usize, size: usize, index: usize) -> Vec3 {
    let at = Vec2::new((index % size) as f32 + 0.5, (index / size) as f32 + 0.5);
    direction(face, at / size as f32 * 2.0 - 1.0)
}

/// Where to take the pictures: spread out, in the open, and mostly low where the cars are.
pub fn places(volume: &LightVolume) -> Vec<Vec3> {
    let elbow = volume
        .cell
        .map(|cell| ELBOW_ROOM / (cell * super::volume::REACH_CELLS) * 255.0);
    let height = volume.cell.y * volume.size.y as f32;
    let free: Vec<Vec3> = (0..volume.light.len())
        .filter(|&i| {
            let r = volume.reach[i];
            !volume.solid[i] && (0..6).all(|face| f32::from(r[face]) >= elbow[face / 2].min(200.0))
        })
        .map(|i| volume.center(volume.coordinate(i)))
        .filter(|p| p.y - volume.min.y < height * 0.75)
        .collect();
    let middle = volume.min + volume.cell * volume.size.as_vec3() * Vec3::new(0.5, 0.2, 0.5);
    let Some(first) = free
        .iter()
        .min_by(|a, b| a.distance(middle).total_cmp(&b.distance(middle)))
    else {
        return vec![middle];
    };
    let mut chosen = vec![*first];
    // Farthest point first: every new probe goes where the others are far away. Height counts
    // more, since shelves and beds cut the room into floors.
    let gap = |a: Vec3, b: Vec3| ((a - b) * Vec3::new(1.0, 1.8, 1.0)).length();
    while chosen.len() < MAX_PROBES {
        let Some((distance, next)) = free
            .iter()
            .map(|p| {
                let nearest = chosen.iter().map(|c| gap(*c, *p)).fold(f32::MAX, f32::min);
                (nearest, *p)
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))
        else {
            break;
        };
        if distance < 6.0 * volume.cell.max_element() {
            break;
        }
        chosen.push(next);
    }
    chosen
}

/// Takes the pictures.
pub fn capture(tracer: &Tracer, volume: &LightVolume, places: &[Vec3]) -> Vec<Probe> {
    places
        .iter()
        .map(|&position| {
            let rows = parallel(6 * FACE, |row| {
                let (face, y) = (row / FACE, row % FACE);
                (0..FACE)
                    .map(|x| {
                        let direction = pixel_direction(face, FACE, y * FACE + x);
                        outgoing(tracer, volume, position, direction, true)
                    })
                    .collect::<Vec<_>>()
            });
            let sharp = Level {
                size: FACE,
                faces: rows.chunks(FACE).map(<[_]>::concat).collect(),
            };
            Probe {
                position,
                faces: blurred(sharp),
            }
        })
        .collect()
}

/// Every level of a cube map, blurred like a surface of that roughness reflects it.
fn blurred(sharp: Level) -> Vec<Vec<Vec3>> {
    let mut chain = vec![sharp];
    while chain.len() < LEVELS {
        let next = chain[chain.len() - 1].halved();
        chain.push(next);
    }
    let mut faces: Vec<Vec<Vec3>> = chain[0].faces.clone();
    for level in 1..LEVELS {
        let size = FACE >> level;
        let roughness = level as f32 / (LEVELS - 1) as f32;
        let lobe = lobe(roughness);
        let rows = parallel(6 * size, |row| {
            let (face, y) = (row / size, row % size);
            (0..size)
                .map(|x| blur(&chain, &lobe, pixel_direction(face, size, y * size + x)))
                .collect::<Vec<_>>()
        });
        for (face, rows) in faces.iter_mut().zip(rows.chunks(size)) {
            for row in rows {
                face.extend(row);
            }
        }
    }
    faces
}

/// A ray of the reflection of a rough surface seen head-on: direction around +Z, share, and the
/// level of the picture that matches how many rays there are.
type LobeRay = (Vec3, f32, usize);

fn lobe(roughness: f32) -> Vec<LobeRay> {
    let alpha2 = roughness.powi(4);
    let pixel = 4.0 * PI / (6 * FACE * FACE) as f32;
    (0..BLUR_RAYS)
        .filter_map(|i| {
            let u = (i as f32 + 0.5) / BLUR_RAYS as f32;
            let v = (i as u32).reverse_bits() as f32 / 2f32.powi(32);
            // Microfacet normals of the GGX distribution.
            let cos2 = (1.0 - u) / (1.0 + (alpha2 - 1.0) * u);
            let (cos, sin) = (cos2.sqrt(), (1.0 - cos2).max(0.0).sqrt());
            let half = Vec3::new(sin * (TAU * v).cos(), sin * (TAU * v).sin(), cos);
            let light = 2.0 * half.z * half - Vec3::Z;
            if light.z <= 0.0 {
                return None;
            }
            let d = cos2 * (alpha2 - 1.0) + 1.0;
            let pdf = alpha2 / (PI * d * d) / 4.0;
            let covers = 1.0 / (BLUR_RAYS as f32 * pdf.max(1e-6));
            let level = (0.5 * (covers / pixel).log2() + 0.5).max(0.0) as usize;
            Some((light, light.z, level.min(LEVELS - 1)))
        })
        .collect()
}

fn blur(chain: &[Level], lobe: &[LobeRay], towards: Vec3) -> Vec3 {
    let (tangent, bitangent) = towards.any_orthonormal_pair();
    let mut sum = Vec3::ZERO;
    let mut total = 0.0;
    for (ray, share, level) in lobe {
        let direction = tangent * ray.x + bitangent * ray.y + towards * ray.z;
        sum += chain[*level].fetch(direction) * *share;
        total += share;
    }
    sum / f32::max(total, 1e-6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_direction_finds_its_own_pixel() {
        for face in 0..6 {
            for (u, v) in [(0.3, -0.7), (-0.9, 0.2), (0.0, 0.0), (0.95, 0.95)] {
                let at = Vec2::new(u, v);
                let (found, back) = place(direction(face, at));
                assert_eq!(found, face);
                assert!(back.distance(at) < 1e-4, "{at} came back as {back}");
            }
        }
        // The table of the graphics API, with z mirrored.
        assert!(direction(4, Vec2::ZERO).distance(Vec3::NEG_Z) < 1e-6);
        assert!(direction(2, Vec2::ZERO).distance(Vec3::Y) < 1e-6);
    }

    #[test]
    fn blurring_keeps_an_even_brightness_and_spreads_a_spot() {
        let even = Level {
            size: FACE,
            faces: vec![vec![Vec3::splat(3.0); FACE * FACE]; 6],
        };
        for face in blurred(even) {
            assert_eq!(face.len(), face_len());
            assert!(face.iter().all(|p| (p.x - 3.0).abs() < 1e-3));
        }
        let mut spot = vec![vec![Vec3::ZERO; FACE * FACE]; 6];
        for y in 56..72 {
            for x in 56..72 {
                spot[0][y * FACE + x] = Vec3::splat(100.0);
            }
        }
        let faces = blurred(Level {
            size: FACE,
            faces: spot,
        });
        let start = |level: usize| -> usize {
            (0..level).map(|l| (FACE >> l) * (FACE >> l)).sum::<usize>()
        };
        let middle = |level: usize| {
            let size = FACE >> level;
            faces[0][start(level) + size / 2 * size + size / 2].x
        };
        assert!(middle(0) > middle(2) && middle(2) > middle(4));
        // The back of a fully rough picture still sees next to nothing of it.
        assert!(faces[1][start(5)].x < middle(5) * 0.2);
    }
}
