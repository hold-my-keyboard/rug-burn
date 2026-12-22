//! Drawings of cars and parts for the cards of the garage. The processor draws the real models like a
//! comic: thick outline, three flat tones per colour, sharp highlights and a shadow on the ground. So
//! a card always shows what will stand on the turntable, without a second set of artwork.

pub mod cast;

use crate::look::{BaseLook, look};
use crate::mesh::MeshData;
use crate::model::ModelData;
use crate::piece::Piece;
use crate::surface::{Surface, SurfaceKind};
use bevy::math::Affine3A;
use bevy::prelude::*;

/// Samples per pixel in each direction.
const FINE: usize = 3;
/// How far away the eye is, in radii of the subject: a long lens, nearly no distortion.
const EYE: f32 = 7.0;
/// Free border round the drawing, as a share of its height.
const MARGIN: f32 = 0.07;
/// Width of the outer line and of the lines inside, as a share of the height.
const OUTLINE: f32 = 0.022;
const INNER_LINE: f32 = 0.0065;
/// A step in depth larger than this share of the radius gets a line.
const STEP: f32 = 0.05;
/// The ink of the interface (`ui::color::INK`), sRGB.
const INK: Vec3 = Vec3::new(0.106, 0.078, 0.149);
/// How dark the shadow on the ground is.
const SHADOW: f32 = 0.26;

/// One mesh of the subject.
#[derive(Clone, Debug)]
pub struct Sitter {
    pub mesh: MeshData,
    pub place: Affine3A,
    pub surface: Surface,
}

/// Everything in one drawing.
#[derive(Clone, Debug, Default)]
pub struct Subject {
    sitters: Vec<Sitter>,
}

impl Subject {
    pub fn add(&mut self, mesh: &MeshData, place: Transform, surface: Surface) {
        if !mesh.is_empty() {
            self.sitters.push(Sitter {
                mesh: mesh.clone(),
                place: place.compute_affine(),
                surface,
            });
        }
    }

    /// Every node that `shown` lets through, at a middle level of detail.
    pub fn add_model(&mut self, model: &ModelData, place: Transform, shown: impl Fn(&str) -> bool) {
        for (index, node) in model.nodes.iter().enumerate() {
            if !shown(&node.name) {
                continue;
            }
            let Some(level) = node.lods.get(1).or(node.lods.first()) else {
                continue;
            };
            for primitive in level {
                self.add(
                    &primitive.mesh,
                    place * model.global(index),
                    primitive.surface,
                );
            }
        }
    }

    pub fn add_piece(&mut self, piece: &Piece) {
        for part in &piece.parts {
            self.add(&part.mesh, part.transform, part.surface);
        }
    }

    /// Gives the painted parts the colours of a paint job.
    pub fn painted(mut self, base: [u8; 3], accent: [u8; 3]) -> Self {
        for sitter in &mut self.sitters {
            match sitter.surface.kind {
                SurfaceKind::BodyPaint => sitter.surface.color = base,
                SurfaceKind::TrimPaint => sitter.surface.color = accent,
                _ => {}
            }
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.sitters.is_empty()
    }
}

/// Where the eye is: `yaw` 0 looks at the nose of a car, a quarter turn at its right side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Angle {
    pub yaw: f32,
    /// Above the horizon.
    pub pitch: f32,
}

/// A finished drawing with a transparent background, sRGB with straight alpha.
#[derive(Clone, Debug, PartialEq)]
pub struct Portrait {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

/// What a sample of the drawing hit.
#[derive(Clone, Copy)]
struct Hit {
    depth: f32,
    normal: Vec3,
    sitter: u32,
}

const NOTHING: Hit = Hit {
    depth: f32::NEG_INFINITY,
    normal: Vec3::Z,
    sitter: u32::MAX,
};

/// Draws a subject.
pub fn draw(subject: &Subject, angle: Angle, width: usize, height: usize) -> Portrait {
    let (w, h) = (width * FINE, height * FINE);
    let stage = Stage::new(subject, angle, w, h);
    let mut hits = vec![NOTHING; w * h];
    let mut shade = vec![false; w * h];
    for (index, sitter) in subject.sitters.iter().enumerate() {
        let to_view = Affine3A::from_quat(stage.turn) * sitter.place;
        // Normals follow scaling the other way round.
        let normals = to_view.matrix3.inverse().transpose();
        let flat: Vec<Vec3> = sitter
            .mesh
            .positions
            .iter()
            .map(|p| stage.screen(to_view.transform_point3(*p)))
            .collect();
        let dropped: Vec<Vec3> = sitter
            .mesh
            .positions
            .iter()
            .map(|p| stage.screen(stage.shadow(sitter.place.transform_point3(*p))))
            .collect();
        let turned: Vec<Vec3> = sitter
            .mesh
            .normals
            .iter()
            .map(|n| (normals * *n).normalize_or(Vec3::Z))
            .collect();
        for corner in sitter.mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = corner.map(|i| i as usize);
            fill([flat[a], flat[b], flat[c]], w, h, |at, share, depth| {
                if depth > hits[at].depth {
                    let normal = turned[a] * share.x + turned[b] * share.y + turned[c] * share.z;
                    hits[at] = Hit {
                        depth,
                        // Thin sheets are seen from both sides.
                        normal: if normal.z < 0.0 { -normal } else { normal },
                        sitter: index as u32,
                    };
                }
            });
            fill([dropped[a], dropped[b], dropped[c]], w, h, |at, _, _| {
                shade[at] = true;
            });
        }
    }
    let looks: Vec<BaseLook> = subject.sitters.iter().map(|s| look(s.surface)).collect();
    let samples = ink(&hits, &shade, &looks, stage.radius * stage.scale, w, h);
    shrink(&samples, width, height)
}

/// Where everything is on the picture.
struct Stage {
    /// World to view: x right, y up, z towards the eye.
    turn: Quat,
    radius: f32,
    scale: f32,
    /// Middle of the picture minus the middle of the subject.
    shift: Vec2,
    middle: Vec3,
    ground: f32,
}

impl Stage {
    fn new(subject: &Subject, angle: Angle, w: usize, h: usize) -> Self {
        let mut low = Vec3::INFINITY;
        let mut high = Vec3::NEG_INFINITY;
        for sitter in &subject.sitters {
            for p in &sitter.mesh.positions {
                let p = sitter.place.transform_point3(*p);
                low = low.min(p);
                high = high.max(p);
            }
        }
        if !low.is_finite() || !high.is_finite() {
            (low, high) = (Vec3::ZERO, Vec3::ONE);
        }
        let middle = (low + high) / 2.0;
        // Noses point along -Z, the eye is at +Z.
        let turn = Quat::from_rotation_x(angle.pitch)
            * Quat::from_rotation_y(angle.yaw + std::f32::consts::PI);
        let mut stage = Self {
            turn,
            radius: ((high - low).length() / 2.0).max(1e-3),
            scale: 1.0,
            shift: Vec2::ZERO,
            middle,
            ground: low.y,
        };
        let mut from = Vec2::INFINITY;
        let mut to = Vec2::NEG_INFINITY;
        for sitter in &subject.sitters {
            for p in &sitter.mesh.positions {
                let at = stage.flat(turn * sitter.place.transform_point3(*p));
                from = from.min(at);
                to = to.max(at);
            }
        }
        if !from.is_finite() || !to.is_finite() {
            (from, to) = (Vec2::NEG_ONE, Vec2::ONE);
        }
        let room = Vec2::new(w as f32, h as f32) - 2.0 * MARGIN * h as f32;
        let extent = (to - from).max(Vec2::splat(1e-3));
        stage.scale = (room / extent).min_element();
        stage.shift = Vec2::new(w as f32, h as f32) / 2.0
            - (from + to) / 2.0 * Vec2::new(stage.scale, -stage.scale);
        stage
    }

    /// View space to the plane of the picture, before scaling.
    fn flat(&self, p: Vec3) -> Vec2 {
        let p = p - self.turn * self.middle;
        p.truncate() / (1.0 - p.z / (EYE * self.radius)).max(0.1)
    }

    /// Sample position and depth; larger depth is nearer.
    fn screen(&self, p: Vec3) -> Vec3 {
        let at = self.flat(p) * Vec2::new(self.scale, -self.scale) + self.shift;
        let depth = (p - self.turn * self.middle).z * self.scale;
        at.extend(depth)
    }

    /// A world position moved along the light down to the ground, in view space.
    fn shadow(&self, p: Vec3) -> Vec3 {
        // The light comes from the upper left of the picture, whatever the angle.
        let light = self.turn.inverse() * Vec3::new(0.55, -1.0, -0.25);
        let light = light.with_y(light.y.min(-0.4));
        let way = (p.y - self.ground).max(0.0) / -light.y;
        self.turn * (p + light * way).with_y(self.ground)
    }
}

/// Calls `paint(index, barycentric shares, depth)` for every sample inside a triangle.
fn fill(corners: [Vec3; 3], w: usize, h: usize, mut paint: impl FnMut(usize, Vec3, f32)) {
    let [a, b, c] = corners;
    let area = (b - a).truncate().perp_dot((c - a).truncate());
    if area.abs() < 1e-6 || !area.is_finite() {
        return;
    }
    let low = a.min(b).min(c).truncate().max(Vec2::ZERO).floor();
    let high = a
        .max(b)
        .max(c)
        .truncate()
        .min(Vec2::new(w as f32, h as f32) - 1.0)
        .ceil();
    let mut y = low.y as usize;
    while (y as f32) <= high.y {
        let mut x = low.x as usize;
        while (x as f32) <= high.x {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let u = (c - b).truncate().perp_dot(p - b.truncate()) / area;
            let v = (a - c).truncate().perp_dot(p - c.truncate()) / area;
            let t = 1.0 - u - v;
            if u >= 0.0 && v >= 0.0 && t >= 0.0 && x < w && y < h {
                paint(y * w + x, Vec3::new(u, v, t), u * a.z + v * b.z + t * c.z);
            }
            x += 1;
        }
        y += 1;
    }
}

/// Distance of every sample to the nearest seed, by two sweeps over the picture.
fn distance(mut field: Vec<f32>, w: usize, h: usize) -> Vec<f32> {
    const SLANT: f32 = std::f32::consts::SQRT_2;
    let mut relax = |x: usize, y: usize, steps: [(isize, isize, f32); 4]| {
        let mut best = field[y * w + x];
        for (dx, dy, cost) in steps {
            let (nx, ny) = (x.wrapping_add_signed(dx), y.wrapping_add_signed(dy));
            if nx < w && ny < h {
                best = best.min(field[ny * w + nx] + cost);
            }
        }
        field[y * w + x] = best;
    };
    for y in 0..h {
        for x in 0..w {
            relax(
                x,
                y,
                [(-1, 0, 1.0), (0, -1, 1.0), (-1, -1, SLANT), (1, -1, SLANT)],
            );
        }
    }
    for y in (0..h).rev() {
        for x in (0..w).rev() {
            relax(
                x,
                y,
                [(1, 0, 1.0), (0, 1, 1.0), (1, 1, SLANT), (-1, 1, SLANT)],
            );
        }
    }
    field
}

/// Colours every sample: sRGB and opacity.
fn ink(
    hits: &[Hit],
    shade: &[bool],
    looks: &[BaseLook],
    radius: f32,
    w: usize,
    h: usize,
) -> Vec<Vec4> {
    let far = (w + h) as f32;
    let solid = |i: usize| hits[i].sitter != u32::MAX;
    let outside = distance(
        (0..w * h)
            .map(|i| if solid(i) { 0.0 } else { far })
            .collect(),
        w,
        h,
    );
    // A line where something stands in front of something else.
    let edges = (0..w * h)
        .map(|i| {
            let here = hits[i];
            let step = |other: usize| {
                let there = hits[other];
                let gap = (here.depth - there.depth).abs();
                // Surfaces seen at a flat angle change depth quickly without any step.
                let slope = 1.5 / here.normal.z.min(there.normal.z).max(0.08);
                gap > STEP * radius + slope
            };
            let (x, y) = (i % w, i / w);
            let edge = solid(i)
                && ((x + 1 < w && solid(i + 1) && step(i + 1))
                    || (y + 1 < h && solid(i + w) && step(i + w)));
            if edge { 0.0 } else { far }
        })
        .collect();
    let inside = distance(edges, w, h);
    let (outline, inner) = (OUTLINE * h as f32, INNER_LINE * h as f32);
    (0..w * h)
        .map(|i| {
            if !solid(i) {
                return if outside[i] < outline {
                    INK.extend(1.0)
                } else if shade[i] {
                    INK.extend(SHADOW)
                } else {
                    Vec4::ZERO
                };
            }
            if inside[i] < inner {
                return INK.extend(1.0);
            }
            let hit = hits[i];
            tone(
                &looks[hit.sitter as usize],
                hit.normal.normalize_or(Vec3::Z),
            )
            .extend(1.0)
        })
        .collect()
}

/// The comic version of a material, sRGB.
fn tone(look: &BaseLook, normal: Vec3) -> Vec3 {
    let color = Vec3::new(look.color.red, look.color.green, look.color.blue);
    let light = Vec3::new(-0.48, 0.74, 0.47);
    let facing = normal.dot(light);
    let mut out = if look.emission > 0.0 {
        color * 1.15
    } else if look.metallic > 0.6 {
        // Metal shows the room: bright above, a dark horizon, a warm table below.
        let up = 2.0 * normal.z * normal.y;
        let room = if up > 0.62 {
            1.25
        } else if up > 0.12 {
            0.80
        } else if up > -0.16 {
            0.16
        } else {
            0.46
        };
        color * room + Vec3::splat(0.015)
    } else {
        // Black things need some light of their own, or they are one blot with the outline.
        let color = color * 0.96 + Vec3::splat(0.022);
        if facing > 0.60 {
            color * 1.12
        } else if facing > 0.12 {
            color * 0.74
        } else {
            color * Vec3::new(0.36, 0.33, 0.44)
        }
    };
    let gloss = look.clearcoat.max(1.0 - look.roughness);
    let halfway = (light + Vec3::Z).normalize();
    if look.emission == 0.0 && gloss > 0.55 && normal.dot(halfway) > 0.975 {
        out = out.lerp(Vec3::ONE, 0.72);
    }
    let encoded = LinearRgba::rgb(
        out.x.clamp(0.0, 1.0),
        out.y.clamp(0.0, 1.0),
        out.z.clamp(0.0, 1.0),
    );
    let srgb = Srgba::from(encoded);
    Vec3::new(srgb.red, srgb.green, srgb.blue)
}

/// Averages the samples of every pixel.
fn shrink(samples: &[Vec4], width: usize, height: usize) -> Portrait {
    let wide = width * FINE;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let mut sum = Vec4::ZERO;
            for k in 0..FINE * FINE {
                let s = samples[(y * FINE + k / FINE) * wide + x * FINE + k % FINE];
                sum += (s.truncate() * s.w).extend(s.w);
            }
            let color = sum.truncate() / sum.w.max(1e-4);
            let alpha = sum.w / (FINE * FINE) as f32;
            rgba.extend([color.x, color.y, color.z, alpha].map(|v| (v * 255.0).round() as u8));
        }
    }
    Portrait {
        width,
        height,
        rgba,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::rounded_box;

    fn cube(color: [u8; 3]) -> Subject {
        let mut subject = Subject::default();
        subject.add(
            &rounded_box(Vec3::new(4.0, 2.0, 6.0), 0.1, 1),
            Transform::from_xyz(0.0, 1.0, 0.0),
            Surface::tinted(SurfaceKind::ColorPlastic, color),
        );
        subject
    }

    const ANGLE: Angle = Angle {
        yaw: 0.7,
        pitch: 0.3,
    };

    #[test]
    fn the_subject_fills_the_picture_and_the_corners_stay_free() {
        let picture = draw(&cube([200, 40, 30]), ANGLE, 96, 64);
        assert_eq!(picture.rgba.len(), 96 * 64 * 4);
        let alpha = |x: usize, y: usize| picture.rgba[(y * 96 + x) * 4 + 3];
        assert_eq!(alpha(48, 32), 255);
        assert_eq!(alpha(0, 0), 0);
        assert_eq!(alpha(95, 0), 0);
        let covered = (0..96 * 64)
            .filter(|i| picture.rgba[i * 4 + 3] > 128)
            .count();
        assert!(covered > 96 * 64 / 3, "{covered}");
        // The outline is ink, the middle is red.
        let at = (32 * 96 + 48) * 4;
        assert!(picture.rgba[at] > 2 * picture.rgba[at + 1]);
        let ink = (0..96 * 64)
            .filter(|i| picture.rgba[i * 4 + 3] == 255 && picture.rgba[i * 4] < 40)
            .count();
        assert!(ink > 100, "{ink}");
    }

    #[test]
    fn sides_have_different_tones() {
        let picture = draw(&cube([120, 160, 220]), ANGLE, 96, 64);
        let tones: std::collections::HashSet<[u8; 3]> = picture
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[3] == 255)
            .map(|p| [p[0], p[1], p[2]])
            .collect();
        assert!(tones.len() > 4, "{}", tones.len());
    }

    #[test]
    fn nothing_to_draw_is_an_empty_picture() {
        let picture = draw(&Subject::default(), ANGLE, 8, 8);
        assert!(picture.rgba.iter().all(|b| *b == 0));
        assert!(Subject::default().is_empty());
    }
}
