//! Mecanum wheels: a ring of slanted barrel rollers, which let the forklift drive sideways.

use super::gear::Corner;
use super::kit::{Profile, finish, pattern, slab};
use super::rim::{bolt, nut};
use super::stamp::{self, half_window};
use super::store::shape;
use super::style::RimStyle;
use super::{GearPart, When};
use crate::mesh::MeshData;
use crate::surface::SurfaceKind;
use bevy::prelude::*;
use core_sim::shells::WheelSpec;
use std::f32::consts::{FRAC_PI_4, PI, TAU};

/// Which way the rollers lean. Front left and rear right are alike, the other two are their mirror
/// image: seen from above the axles of the rollers form an X.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    pub fn of(wheel: &WheelSpec) -> Self {
        if (wheel.pos.x < 0.0) == (wheel.pos.z < 0.0) {
            Self::Left
        } else {
            Self::Right
        }
    }
}

const ROLLERS: u32 = 9;
/// Thickest part of a roller, as a share of the wheel radius.
const THICK: f32 = 0.185;
/// How much lower the wheel sits when the rubber is gone from its rollers, same share.
const BARE: f32 = 0.10;
/// How far the axle stands out of the hub towards the vehicle, same share. The body has an upright slot
/// there in which it rides up and down, so this is all the suspension one sees.
const STUB: f32 = 0.10;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mecanum {
    radius: f32,
    half_width: f32,
    hand: Hand,
    /// Ribs around the rollers instead of smooth rubber.
    ribbed: bool,
}

/// How much lower a mecanum wheel sits when it is popped.
pub fn drop(wheel: &WheelSpec) -> f32 {
    wheel.radius * BARE
}

impl Mecanum {
    fn key(&self) -> String {
        format!(
            "{:.3}:{:.3}:{:?}:{}",
            self.radius, self.half_width, self.hand, self.ribbed
        )
    }

    /// Distance of the roller axles from the wheel axle.
    fn ring(&self) -> f32 {
        self.radius * (1.0 - THICK)
    }

    /// Half the length of a roller: its ends stay between the side plates.
    fn half_length(&self) -> f32 {
        (self.half_width - self.radius * 0.075) / FRAC_PI_4.cos()
    }

    /// Thickness of a roller at `u` along its axle. Together all rollers make a round wheel.
    fn thickness(&self, u: f32) -> f32 {
        let out = u * FRAC_PI_4.sin();
        self.radius - self.ring().hypot(out)
    }

    /// Something drawn along `X`, turned to lie like the roller at the top.
    fn slanted(&self) -> Transform {
        let lean = match self.hand {
            Hand::Left => FRAC_PI_4,
            Hand::Right => -FRAC_PI_4,
        };
        Transform::from_xyz(0.0, self.ring(), 0.0).with_rotation(Quat::from_rotation_y(lean))
    }

    /// The rubber barrels. A popped wheel has lost most of them.
    fn rollers(&self, popped: bool) -> MeshData {
        let half = self.half_length();
        let ribs = if self.ribbed { 7 } else { 0 };
        let steps = if self.ribbed { ribs * 4 } else { 10 };
        let mut profile = Profile::new()
            .corner(0.0, -half)
            .corner(self.thickness(half) * 0.8, -half);
        for i in 0..=steps {
            let u = (i as f32 / steps as f32 * 2.0 - 1.0) * half * 0.985;
            // Every rib is a flat ring with a groove behind it.
            let deep = if self.ribbed && i % 4 >= 2 {
                0.028
            } else {
                0.0
            };
            profile = profile.to(self.thickness(u) - deep * self.radius, u);
        }
        let barrel = profile
            .corner(self.thickness(half) * 0.8, half)
            .corner(0.0, half)
            .close()
            .revolve(16);
        let barrel = if self.ribbed {
            finish(&barrel, 30.0)
        } else {
            barrel
        };
        if !popped {
            return pattern(&barrel.transformed(self.slanted()), ROLLERS, 0.0);
        }
        // Halves of barrels hang on a few axles, the rest of the axles are bare.
        let mut stump = barrel;
        for p in &mut stump.positions {
            let slack = 1.0 - 0.22 * (p.x / half * 2.2).sin().abs();
            p.y *= slack;
            p.z *= slack;
        }
        let stump = finish(&stump, 50.0);
        let mut out = MeshData::default();
        for i in [0u32, 2, 3, 6] {
            let turn = Quat::from_rotation_x(i as f32 / ROLLERS as f32 * TAU);
            let at = Transform::from_rotation(turn) * self.slanted();
            out.append(&stump, at.with_scale(Vec3::new(0.62, 1.0, 1.0)));
        }
        out
    }

    /// End of the roller at the top on one side, `past` units further out along its axle.
    fn roller_end(&self, side: f32, past: f32) -> Vec3 {
        let out = side * (self.half_length() + past);
        self.slanted().transform_point(Vec3::X * out)
    }

    /// Two side plates with spokes, a twisted finger at both ends of every roller, and the hub.
    fn frame(&self) -> MeshData {
        let r = self.radius;
        let w = self.half_width;
        let metal = r * 0.050;
        let half = PI / ROLLERS as f32;
        let mut out = MeshData::default();
        for side in [1.0f32, -1.0] {
            let end = self.roller_end(side, r * 0.030);
            let phase = end.z.atan2(end.y);
            // The rim of the plate swells a little towards every finger.
            let outer: Vec<Vec2> = (0..=10)
                .map(|k| {
                    let angle = half * (k as f32 / 5.0 - 1.0);
                    let swell = (angle / half * PI).cos();
                    Vec2::from_angle(angle) * r * (0.665 + 0.025 * swell)
                })
                .collect();
            let window = half_window(
                half,
                r * 0.570,
                r * 0.375,
                (r * 0.050, r * 0.046),
                r * 0.035,
            );
            let x = side * (w - metal * 0.5);
            let plate = stamp::stamp(
                &stamp::sector(half, &outer, &[window], r * 0.20, 3),
                ROLLERS,
                x - metal * 0.5,
                x + metal * 0.5,
                metal * 0.28,
                1,
            );
            let turn = Transform::from_rotation(Quat::from_rotation_x(phase));
            out.append(&plate, turn);
            let finger = self.finger(end, x, metal);
            out.append(&pattern(&finger, ROLLERS, 0.0), Transform::IDENTITY);
            // A raised rib on every spoke, up to the cap.
            let rib = [
                Vec2::new(r * 0.16, -r * 0.030),
                Vec2::new(r * 0.62, -r * 0.018),
                Vec2::new(r * 0.62, r * 0.018),
                Vec2::new(r * 0.16, r * 0.030),
            ];
            let (low, high) = (w - metal * 0.6, w + r * 0.022);
            let (x0, x1) = if side > 0.0 {
                (low, high)
            } else {
                (-high, -low)
            };
            let rib = finish(&slab(&rib, x0, x1, r * 0.012, 1), 30.0);
            out.append(&pattern(&rib, ROLLERS, phase), Transform::IDENTITY);
        }
        let hub = Profile::new()
            .corner(0.0, -w - r * STUB)
            .corner(r * 0.145, -w - r * STUB)
            .corner(r * 0.145, -w - r * 0.030)
            .corner(r * 0.17, -w - r * 0.030)
            .to(r * 0.19, -w - r * 0.010)
            .corner(r * 0.24, -w + metal * 0.3)
            .corner(r * 0.33, -w + metal * 0.9)
            .to(r * 0.27, -w * 0.72)
            .to(r * 0.27, w * 0.72)
            .corner(r * 0.33, w - metal * 0.9)
            .corner(r * 0.24, w - metal * 0.3)
            .corner(0.0, w - metal * 0.3)
            .close()
            .revolve(32);
        out.append(&hub, Transform::IDENTITY);
        out
    }

    /// The finger that holds a roller's axle: it leaves the plate at `x` lying flat and twists until it
    /// faces along the axle, which ends at `end`.
    fn finger(&self, end: Vec3, x: f32, metal: f32) -> MeshData {
        let r = self.radius;
        let radial = Vec3::new(0.0, end.y, end.z).normalize();
        let reach = end.dot(radial);
        let axle = self.slanted().rotation * Vec3::X;
        let frame = |normal: Vec3, up: Vec3| {
            Quat::from_mat3(&Mat3::from_cols(normal, up, normal.cross(up)))
        };
        let up = (radial - axle * radial.dot(axle)).normalize();
        let (flat, facing) = (frame(Vec3::X, radial), frame(axle, up));
        // Height from the axle of the wheel, how far it is twisted, half its breadth.
        let sections = [
            (r * 0.600, 0.0, r * 0.085),
            (r * 0.655, 0.0, r * 0.085),
            (r * 0.695, 0.17, r * 0.084),
            (r * 0.740, 0.50, r * 0.081),
            (r * 0.785, 0.83, r * 0.079),
            (r * 0.825, 1.0, r * 0.078),
            (reach + r * 0.006, 1.0, r * 0.076),
            (reach + r * 0.028, 1.0, r * 0.058),
            (reach + r * 0.042, 1.0, r * 0.030),
        ];
        let thick = metal * 0.46;
        let c = metal * 0.13;
        let mut raw = MeshData::default();
        let mut rings: Vec<[Vec3; 8]> = Vec::new();
        for (height, twist, broad) in sections {
            let on_plate = radial * height + Vec3::X * x;
            let on_axle = end + up * (height - reach);
            let middle = on_plate.lerp(on_axle, twist);
            let turn = flat.slerp(facing, twist);
            let corners = [
                (thick, -broad + c),
                (thick, broad - c),
                (thick - c, broad),
                (-thick + c, broad),
                (-thick, broad - c),
                (-thick, -broad + c),
                (-thick + c, -broad),
                (thick - c, -broad),
            ];
            rings.push(corners.map(|(a, b)| middle + turn * Vec3::new(a, 0.0, b)));
        }
        for w in rings.windows(2) {
            for i in 0..8 {
                let j = (i + 1) % 8;
                let corners = [w[0][i], w[0][j], w[1][j], w[1][i]];
                raw.quad(corners, corners.map(|p| Vec2::new(p.z + p.x, p.y)));
            }
        }
        let last = rings.len() - 1;
        for i in 1..7 {
            let top = [rings[last][0], rings[last][i], rings[last][i + 1]];
            let low = [rings[0][0], rings[0][i + 1], rings[0][i]];
            for face in [top, low] {
                let base = raw.positions.len() as u32;
                for p in face {
                    raw.vertex(p, Vec3::Y, Vec2::new(p.x, p.z));
                }
                raw.triangle(base, base + 1, base + 2);
            }
        }
        finish(&raw, 44.0)
    }

    /// Axles with a nut on both ends, and the cap.
    fn hardware(&self) -> MeshData {
        let r = self.radius;
        let half = self.half_length();
        let pin = half + r * 0.030;
        let axle = Profile::new()
            .corner(0.0, -pin)
            .corner(r * 0.034, -pin)
            .corner(r * 0.034, pin)
            .corner(0.0, pin)
            .close()
            .revolve(8);
        let mut one = axle;
        let head = bolt(r * 0.052);
        one.append(&head, Transform::from_xyz(half + r * 0.056, 0.0, 0.0));
        let far = Transform::from_xyz(-half - r * 0.056, 0.0, 0.0);
        one.append(&head, far.with_rotation(Quat::from_rotation_y(PI)));
        let mut out = pattern(&one.transformed(self.slanted()), ROLLERS, 0.0);
        let w = self.half_width;
        let cap = Profile::new()
            .corner(0.0, w - r * 0.03)
            .corner(r * 0.22, w - r * 0.03)
            .to(r * 0.22, w + r * 0.045)
            .to(r * 0.20, w + r * 0.075)
            .corner(r * 0.13, w + r * 0.075)
            .to(r * 0.12, w + r * 0.105)
            .corner(0.0, w + r * 0.115)
            .close()
            .revolve(28);
        out.append(&cap, Transform::IDENTITY);
        let ring = nut(r * 0.030).transformed(Transform::from_xyz(w + r * 0.073, r * 0.165, 0.0));
        out.append(&pattern(&ring, 6, 0.0), Transform::IDENTITY);
        out
    }
}

/// The parts of one mecanum wheel.
pub fn mecanum(
    mut corner: Corner,
    wheel: &WheelSpec,
    ribbed: bool,
    style: RimStyle,
) -> Vec<GearPart> {
    let spec = Mecanum {
        radius: wheel.radius,
        half_width: wheel.width * 0.5,
        // Turning a wheel round for the other side does not change the lean of its rollers.
        hand: Hand::of(wheel),
        ribbed,
    };
    let key = spec.key();
    for (name, when, popped) in [
        ("rollers", When::Inflated, false),
        ("torn_rollers", When::Popped, true),
    ] {
        corner.rolling(
            name,
            when,
            SurfaceKind::TireRubber.into(),
            shape(format!("{name}:{key}"), || spec.rollers(popped)),
        );
    }
    corner.rolling(
        "rim_face",
        When::Always,
        style.finish.painted(),
        shape(format!("mecanum_frame:{key}"), || spec.frame()),
    );
    corner.rolling(
        "rim_hardware",
        When::Always,
        style.finish.hardware(),
        shape(format!("mecanum_hardware:{key}"), || spec.hardware()),
    );
    corner.parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::kit::{open_edges, signed_volume};
    use core_sim::shells::Shell;

    #[test]
    fn rollers_make_a_round_wheel_of_the_right_size() {
        let wheel = &Shell::Forkful.spec().wheels[1];
        for ribbed in [false, true] {
            let spec = Mecanum {
                radius: wheel.radius,
                half_width: wheel.width * 0.5,
                hand: Hand::of(wheel),
                ribbed,
            };
            for (name, mesh) in [
                ("rollers", spec.rollers(false)),
                ("torn", spec.rollers(true)),
                ("frame", spec.frame()),
                ("hardware", spec.hardware()),
            ] {
                assert_eq!(open_edges(&mesh), 0, "{name} leaks");
                assert!(signed_volume(&mesh) > 0.0, "{name} is inside out");
            }
            // Wherever it stands, some roller touches the ground.
            let rollers = spec.rollers(false);
            for turn in 0..24 {
                let turn = Quat::from_rotation_x(turn as f32 / 24.0 * TAU / ROLLERS as f32);
                let low = rollers
                    .positions
                    .iter()
                    .map(|p| (turn * *p).y)
                    .fold(f32::MAX, f32::min);
                assert!((low + wheel.radius).abs() < 0.02, "{ribbed}: {low}");
            }
        }
    }

    #[test]
    fn diagonal_wheels_are_alike() {
        let hands: Vec<Hand> = Shell::Forkful.spec().wheels.iter().map(Hand::of).collect();
        assert_eq!(hands, [Hand::Left, Hand::Right, Hand::Right, Hand::Left]);
    }
}
