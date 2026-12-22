//! What lights the bench, the way a photographer lights a small car.
//!
//! * The key is the sun. It comes from the right through the one open casement and falls on the
//!   turntable and little else. The air between the camera and the car stays dark, so no lit dust
//!   veils the paint.
//! * The light bar on the right is what the flank of the car mirrors: one long bright line.
//! * The strip under the shelf at the back is mirrored by its upper edges: the rim.
//! * The desk lamp, see [`LAMP_HEAD`](super::LAMP_HEAD), fills the side that is turned away.
//!
//! Everything else is dark on purpose: glossy paint shows what stands round it, and only against the
//! dark is red really red.

use super::Kit;
use super::bench::{NOOK, WALL, slab, tinted};
use super::shapes::{block, rod};
use crate::mesh::{MeshData, rounded_box};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;

/// An opening in the wall to the right.
#[derive(Clone, Copy, Debug)]
pub struct WindowSpec {
    /// Middle of the opening, on the inner side of the wall.
    pub center: Vec3,
    /// Half its size along Z and Y.
    pub half: Vec2,
}

/// Where daylight comes in. Its sill is high: from the car one sees only a narrow piece of sky.
pub const WINDOW: WindowSpec = WindowSpec {
    center: Vec3::new(74.0, 76.0, 17.0),
    half: Vec2::new(39.0, 42.0),
};
/// From the inner side of the wall out to where daylight comes in: outside of the frame, on the
/// room's side of the sky.
pub const WINDOW_OUTSIDE: f32 = WALL + 1.0;
/// Direction from the bench towards the sun: the bedroom's sun, seen from here. It comes from the
/// right and a little from the front.
pub const TO_SUN: Vec3 = Vec3::new(0.7638, 0.62, 0.1689);
/// The two bars that divide the window into three casements. Their shadows fall just behind and just
/// before the turntable.
const BARS: [f32; 2] = [4.0, 30.0];
/// Half the width of a bar.
const BAR: f32 = 1.6;
/// Height of the bar across the window. Its shadow falls far to the left of the car.
const TRANSOM: f32 = 98.0;

/// Slats of the blinds: distance when they hang (about) and when they lie on each other, and half
/// their depth.
const PITCH: f32 = 4.2;
const STACKED: f32 = 0.62;
const SLAT: f32 = 2.4;
/// Turn of the slats of the blind at the back: half of the sun passes, in stripes.
const STRIPES: f32 = 0.35;
/// Turn of a closed blind: the slats overlap.
const SHUT: f32 = -1.13;

/// The glowing face of the light bar: its middle, and half its height and half its length. It looks at
/// the turntable.
const LIGHT_BAR: Vec3 = Vec3::new(47.0, 11.0, 20.0);
const LIGHT_BAR_HALF: Vec2 = Vec2::new(1.8, 25.0);
/// The shelf on the pegboard: both ends along X, its lower side, and Z of its front edge.
const SHELF: (f32, f32) = (-62.0, 38.0);
const SHELF_LOW: f32 = 48.0;
const SHELF_FRONT: f32 = -43.0;
/// Lower edge of the board that hides the strip from the camera.
const SHELF_LIP: f32 = 44.9;
/// The strip below the shelf: Y and Z of its middle, and its width.
const STRIP: Vec2 = Vec2::new(47.2, -48.0);
const STRIP_WIDTH: f32 = 1.6;

pub(super) fn add(kit: &mut Kit) {
    window(kit);
    light_bar(kit);
    shelf(kit);
}

fn white() -> Surface {
    tinted(SurfaceKind::PaintedWood, 244, 242, 236)
}

/// The window stands open, there is no glass in the way of the light.
fn window(kit: &mut Kit) {
    let white = white();
    let (c, h) = (WINDOW.center, WINDOW.half);
    let v = Vec3::new;
    let (z0, z1) = (c.z - h.x, c.z + h.x);
    let (y0, y1) = (c.y - h.y, c.y + h.y);
    let x = c.x;
    // Frame in the opening and a moulding round it on the wall.
    for (low, high) in [
        (
            v(x + 1.0, y0 - 0.5, z0 - 0.5),
            v(x + 5.0, y0 + 4.0, z1 + 0.5),
        ),
        (
            v(x + 1.0, y1 - 4.0, z0 - 0.5),
            v(x + 5.0, y1 + 0.5, z1 + 0.5),
        ),
        (
            v(x + 1.0, y0 - 0.5, z0 - 0.5),
            v(x + 5.0, y1 + 0.5, z0 + 4.0),
        ),
        (
            v(x + 1.0, y0 - 0.5, z1 - 4.0),
            v(x + 5.0, y1 + 0.5, z1 + 0.5),
        ),
        (v(x + 1.8, TRANSOM - 1.2, z0), v(x + 4.2, TRANSOM + 1.2, z1)),
        (v(x - 1.0, y1, z0 - 7.0), v(x + 0.4, y1 + 7.0, z1 + 7.0)),
        (v(x - 0.8, y0 - 1.0, z0 - 6.0), v(x + 0.4, y1 + 1.0, z0)),
        (v(x - 0.8, y0 - 1.0, z1), v(x + 0.4, y1 + 1.0, z1 + 6.0)),
        // The sill reaches into the room.
        (v(x - 13.0, y0 - 2.4, z0 - 9.0), v(x + 2.0, y0, z1 + 9.0)),
    ] {
        slab(kit, low, high, white);
    }
    for bar in BARS {
        slab(
            kit,
            v(x + 1.5, y0, bar - BAR),
            v(x + 4.5, y1, bar + BAR),
            white,
        );
    }
    // Stripes of sun on the jars behind the car, the open casement for the car itself, and shade for
    // everything in front of it.
    blind(kit, z0, BARS[0], Some(STRIPES));
    // The closed one laps over the bar, or a sheet of sun would pass between the two.
    let lap = BARS[1] - BAR;
    blind(kit, BARS[0], lap, None);
    blind(kit, lap, z1, Some(SHUT));
    sky(kit);
}

/// A blind over one casement, from `z0` to `z1`. It hangs down to the sill with its slats turned by
/// `turn` (positive: the edge at the window is the higher one), or is pulled up.
fn blind(kit: &mut Kit, z0: f32, z1: f32, turn: Option<f32>) {
    let white = white();
    let slat = tinted(SurfaceKind::BlindSlat, 255, 255, 255);
    let (low, high) = (
        WINDOW.center.y - WINDOW.half.y,
        WINDOW.center.y + WINDOW.half.y,
    );
    let x = WINDOW.center.x - 3.2;
    let (middle, half) = ((z0 + z1) / 2.0, (z1 - z0) / 2.0 - 0.5);
    slab(
        kit,
        Vec3::new(x - 2.8, high - 2.0, middle - half),
        Vec3::new(x + 2.7, high + 3.0, middle + half),
        white,
    );
    // Let down, the rail closes the gap above the frame.
    let first = high - 2.6;
    let drop = first - (low + 4.4);
    let count = (drop / PITCH) as usize;
    let mesh = rounded_box(Vec3::new(SLAT, 0.09, half - 0.3), 0.05, 1);
    let pitch = if turn.is_some() {
        drop / count as f32
    } else {
        STACKED
    };
    for i in 0..count {
        // No two slats hang quite the same.
        let uneven = (i * 7 % 5) as f32 - 2.0;
        let lean = turn.map_or(0.06 * uneven, |turn| turn + 0.008 * uneven);
        kit.add(
            &mesh,
            slat,
            Transform::from_xyz(x, first - i as f32 * pitch, middle)
                .with_rotation(Quat::from_rotation_z(lean)),
        );
    }
    // The rail at the bottom.
    let end = first - count as f32 * pitch;
    slab(
        kit,
        Vec3::new(x - SLAT, end - 0.45, middle - half + 0.3),
        Vec3::new(x + SLAT, end + 0.45, middle + half - 0.3),
        white,
    );
}

/// The sky is a shaft along the rays of the sun: it fills every view through the window and never
/// stands in the light.
fn sky(kit: &mut Kit) {
    let (c, h) = (WINDOW.center, WINDOW.half);
    let v = Vec3::new;
    let (z0, z1) = (c.z - h.x, c.z + h.x);
    let (y0, y1) = (c.y - h.y, c.y + h.y);
    let (out, far) = (c.x + WINDOW_OUTSIDE + 1.0, 420.0);
    let mut sky = MeshData::default();
    let rim = [
        v(out, y0 - 9.0, z0 - 9.0),
        v(out, y0 - 9.0, z1 + 9.0),
        v(out, y1 + 9.0, z1 + 9.0),
        v(out, y1 + 9.0, z0 - 9.0),
    ];
    let middle = v(out, c.y, c.z);
    for i in 0..4 {
        let (a, b) = (rim[i], rim[(i + 1) % 4]);
        let along = TO_SUN.normalize() * far;
        let inward = (b - a).cross(along).normalize();
        let inward = inward * (middle - a).dot(inward).signum();
        let quad =
            [a, b, b + along, a + along].map(|p| sky.vertex(p, inward, Vec2::new(p.x + p.z, p.y)));
        let front = (b - a).cross(along).dot(inward) > 0.0;
        for t in [[0, 1, 2], [0, 2, 3]] {
            let [p, q, r] = t.map(|k: usize| quad[k]);
            if front {
                sky.triangle(p, q, r);
            } else {
                sky.triangle(p, r, q);
            }
        }
    }
    // As bright as the game's sky over this window, which is darker than the bedroom's.
    kit.add(
        &sky,
        tinted(SurfaceKind::SkyBackdrop, 203, 203, 203),
        Transform::IDENTITY,
    );
}

/// A flat glowing face, `along` and `up` from its middle to its edges. It looks along their cross
/// product.
fn glowing(middle: Vec3, along: Vec3, up: Vec3) -> MeshData {
    let (w, h) = (along.length(), up.length());
    let mut face = MeshData::default();
    face.quad(
        [
            middle - along - up,
            middle + along - up,
            middle + along + up,
            middle - along + up,
        ],
        [
            Vec2::new(-w, -h),
            Vec2::new(w, -h),
            Vec2::new(w, h),
            Vec2::new(-w, h),
        ],
    );
    face
}

/// The surface of a light tube with this colour. Every lamp of the set needs its own: things of one
/// surface become one mesh, and the ray tracer takes a mesh for one lamp.
fn tube(color: [u8; 3]) -> Surface {
    // A bulb at full glow is 60,000 nits of candle light. This turns it down to about 20,000, and as
    // white as the tint says.
    Surface::tinted(SurfaceKind::LampBulb, color)
}

/// A long lamp on two feet, as people use to take pictures of their models. It lights the flank of the
/// car a little; what counts is its mirror image in the paint.
fn light_bar(kit: &mut Kit) {
    let dark = Surface::from(SurfaceKind::BlackPlastic);
    let (at, half) = (LIGHT_BAR, LIGHT_BAR_HALF);
    kit.add(
        &glowing(at, Vec3::Z * half.y, Vec3::Y * half.x),
        tube([156, 178, 219]),
        Transform::IDENTITY,
    );
    let v = Vec3::new;
    let (y0, y1) = (at.y - half.x, at.y + half.x);
    let (z0, z1) = (at.z - half.y, at.z + half.y);
    for (low, high) in [
        // The back, and a rim round the face that keeps its light off the bench and the walls.
        (
            v(at.x + 0.1, y0 - 0.6, z0 - 0.6),
            v(at.x + 2.6, y1 + 0.6, z1 + 0.6),
        ),
        (
            v(at.x - 1.2, y0 - 0.6, z0 - 0.6),
            v(at.x + 0.4, y0 - 0.05, z1 + 0.6),
        ),
        (
            v(at.x - 1.2, y1 + 0.05, z0 - 0.6),
            v(at.x + 0.4, y1 + 0.6, z1 + 0.6),
        ),
        (
            v(at.x - 1.2, y0 - 0.6, z0 - 0.6),
            v(at.x + 0.4, y1 + 0.6, z0 - 0.05),
        ),
        (
            v(at.x - 1.2, y0 - 0.6, z1 + 0.05),
            v(at.x + 0.4, y1 + 0.6, z1 + 0.6),
        ),
    ] {
        slab(kit, low, high, dark);
    }
    for side in [-0.5, 0.5] {
        let foot = v(at.x + 1.3, 0.0, at.z + side * half.y);
        kit.add(
            &block(v(9.0, 0.9, 3.2), 0.3),
            dark,
            Transform::from_translation(foot),
        );
        kit.add(
            &rod(foot + Vec3::Y * 0.5, foot + Vec3::Y * y0, 0.45, 14),
            Surface::from(SurfaceKind::BrushedSteel),
            Transform::IDENTITY,
        );
    }
}

/// A shelf above the tools with a lamp below it. The board in front of the lamp hides it from the
/// camera, not from the car.
fn shelf(kit: &mut Kit) {
    let wood = tinted(SurfaceKind::OakVarnish, 210, 196, 180);
    let v = Vec3::new;
    let ((left, right), back) = (SHELF, NOOK.0.z);
    slab(
        kit,
        v(left, SHELF_LOW, back + 0.5),
        v(right, SHELF_LOW + 1.8, SHELF_FRONT),
        wood,
    );
    slab(
        kit,
        v(left, SHELF_LIP, SHELF_FRONT - 0.9),
        v(right, SHELF_LOW + 0.4, SHELF_FRONT),
        wood,
    );
    for x in [left + 6.0, (left + right) / 2.0, right - 6.0] {
        // A bracket below each end and in the middle, behind the strip.
        slab(
            kit,
            v(x - 0.4, SHELF_LOW - 8.0, back + 0.5),
            v(x + 0.4, SHELF_LOW + 0.2, back + 1.7),
            Surface::from(SurfaceKind::BrushedSteel),
        );
    }
    // The strip looks down and forward, at the turntable.
    let middle = v((left + right) / 2.0, STRIP.x, STRIP.y);
    let up = v(0.0, 0.6, 0.8) * STRIP_WIDTH / 2.0;
    kit.add(
        &glowing(middle, Vec3::X * ((right - left) / 2.0 - 1.0), up),
        tube([156, 162, 170]),
        Transform::IDENTITY,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::look;

    /// Whether anything of the kit is in the way from a point into a direction, up to a distance.
    fn blocked(kit: &Kit, from: Vec3, to: Vec3, reach: f32) -> bool {
        kit.meshes
            .iter()
            .filter(|(surface, _)| look(**surface).emission == 0.0)
            .any(|(_, mesh)| {
                mesh.indices.as_chunks::<3>().0.iter().any(|t| {
                    let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
                    let (ab, ac) = (b - a, c - a);
                    let across = to.cross(ac);
                    let det = ab.dot(across);
                    if det.abs() < 1e-9 {
                        return false;
                    }
                    let off = from - a;
                    let u = off.dot(across) / det;
                    let turned = off.cross(ab);
                    let v = to.dot(turned) / det;
                    let distance = ac.dot(turned) / det;
                    u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (1e-3..reach).contains(&distance)
                })
            })
    }

    /// Whether the sun shines on a point: through the opening, and past everything in it.
    fn sunlit(kit: &Kit, at: Vec3) -> bool {
        let sun = TO_SUN.normalize();
        let through = at + sun * ((WINDOW.center.x + WINDOW_OUTSIDE - at.x) / sun.x);
        let off = through - WINDOW.center;
        off.z.abs() < WINDOW.half.x && off.y.abs() < WINDOW.half.y && !blocked(kit, at, sun, 1e3)
    }

    #[test]
    fn the_sun_lights_the_car_and_not_the_air_in_front_of_it() {
        let mut kit = Kit::default();
        add(&mut kit);
        // A long truck, turned the way the garage shows it: nose to the left and to the front.
        for along in [-8.0, -4.0, 0.0, 4.0, 8.0] {
            for (height, side) in [(2.0, 2.0), (5.0, 0.0), (2.0, -2.0)] {
                let nose = Vec3::new(-0.77, 0.0, 0.64);
                let left = Vec3::new(0.64, 0.0, 0.77);
                let at = nose * along + left * side + Vec3::Y * height;
                assert!(sunlit(&kit, at), "{at} is in the shade");
            }
        }
        // The camera looks down on the car from the front.
        for z in [16.0, 20.0, 26.0, 34.0, 44.0] {
            for y in [2.0, 5.0, 9.0] {
                let at = Vec3::new(0.0, y, z);
                assert!(!sunlit(&kit, at), "lit dust at {at}");
            }
        }
        // Behind the car it comes in stripes.
        let row: Vec<bool> = (0..60)
            .map(|i| sunlit(&kit, Vec3::new(-15.0 + i as f32 * 0.5, 0.1, -22.0)))
            .collect();
        let edges = row.windows(2).filter(|w| w[0] != w[1]).count();
        assert!(edges >= 6, "{edges} edges of light");
        let lit = row.iter().filter(|lit| **lit).count();
        assert!((15..45).contains(&lit), "{lit} of 60 are lit");
    }

    #[test]
    fn the_strip_shines_on_the_car_and_not_into_the_camera() {
        let mut kit = Kit::default();
        add(&mut kit);
        let ray = |from: Vec3, to: Vec3| blocked(&kit, from, (to - from).normalize(), 1e3);
        let up = Vec3::new(0.0, 0.6, 0.8) * (STRIP_WIDTH / 2.0 - 0.05);
        for x in [-30.0, 0.0, 25.0] {
            for edge in [-up, up] {
                let lamp = Vec3::new(x, STRIP.x, STRIP.y) + edge;
                let car = Vec3::new(0.0, 4.0, 0.0);
                assert!(!ray(lamp, car), "no rim light from {x}");
                // Far back and low, where the picture reaches the highest.
                assert!(ray(lamp, Vec3::new(0.0, 6.0, 70.0)), "it dazzles from {x}");
            }
        }
    }

    #[test]
    fn every_light_is_a_mesh_of_its_own() {
        let mut kit = Kit::default();
        add(&mut kit);
        let glowing: Vec<_> = kit
            .meshes
            .iter()
            .filter(|(surface, _)| surface.kind == SurfaceKind::LampBulb)
            .collect();
        assert_eq!(glowing.len(), 2);
        for (surface, mesh) in glowing {
            // The desk lamp has the plain bulb.
            assert_ne!(surface.color, [255; 3]);
            assert_eq!(mesh.triangle_count(), 2);
            let look = look(*surface);
            let nits = look.color.red * look.emission;
            assert!((15_000.0..25_000.0).contains(&nits), "{nits}");
        }
    }
}
