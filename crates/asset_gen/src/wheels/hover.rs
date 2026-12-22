//! Hover pads: a painted shroud with a fan in it, a rubber skirt, and light in the gap between them.
//!
//! Drawn like wheels around the `X` axis and then stood up, so `+X` in here is up on the vehicle.

use super::gear::Corner;
use super::kit::{Profile, cylinder, finish, pattern, slab};
use super::rim::bolt;
use super::store::shape;
use super::style::RimStyle;
use super::{GearPart, Turn, When};
use crate::mesh::MeshData;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

const BLADES: u32 = 7;
const STRUTS: u32 = 5;
/// Fingers around the skirt.
const PLEATS: u32 = 16;
/// Turning speed of the fan in radians per second. Slow enough that one sees blades, not a shimmer.
const FAN_RATE: f32 = 23.0;
/// How much lower a pad hangs with a torn skirt, as a share of its radius.
const TORN: f32 = 0.22;

/// A pad by its outer radius. Heights are measured from the wheel centre of the shell table.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pad {
    radius: f32,
}

/// How much lower a pad sits when it is popped.
pub fn drop(radius: f32) -> f32 {
    radius * TORN
}

fn upright() -> Transform {
    Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2))
}

impl Pad {
    fn shroud(&self) -> MeshData {
        let r = self.radius;
        let mut out = Profile::new()
            .corner(r * 0.80, -r * 0.34)
            .corner(r * 0.93, -r * 0.34)
            .to(r * 0.95, -r * 0.31)
            .to(r * 0.985, -r * 0.20)
            .corner(r * 0.985, -r * 0.13)
            .corner(r * 0.955, -r * 0.115)
            .corner(r * 0.955, -r * 0.085)
            .corner(r * 0.985, -r * 0.07)
            .to(r * 0.985, r * 0.04)
            .arc(r * 0.905, r * 0.05, r * 0.08, 0.0, 180.0, 8)
            .to(r * 0.795, -r * 0.04)
            .to(r * 0.775, -r * 0.14)
            .to(r * 0.785, -r * 0.28)
            .close()
            .revolve(64);
        // Clamps over the seam.
        let clamp = [
            Vec2::new(r * 0.93, -r * 0.055),
            Vec2::new(r * 1.015, -r * 0.045),
            Vec2::new(r * 1.015, r * 0.045),
            Vec2::new(r * 0.93, r * 0.055),
        ];
        let clamp = finish(&slab(&clamp, -r * 0.20, r * 0.02, r * 0.018, 1), 30.0);
        out.append(&pattern(&clamp, 6, 0.0), Transform::IDENTITY);
        out.transformed(upright())
    }

    /// The motor under the fan and the vanes that hold it.
    fn motor(&self) -> MeshData {
        let r = self.radius;
        let mut out = Profile::new()
            .corner(0.0, -r * 0.40)
            .to(r * 0.10, -r * 0.39)
            .to(r * 0.17, -r * 0.35)
            .to(r * 0.19, -r * 0.28)
            .corner(r * 0.19, -r * 0.14)
            .corner(0.0, -r * 0.14)
            .close()
            .revolve(28);
        let vane = [
            Vec2::new(r * 0.15, -r * 0.022),
            Vec2::new(r * 0.80, -r * 0.022),
            Vec2::new(r * 0.80, r * 0.022),
            Vec2::new(r * 0.15, r * 0.022),
        ];
        let vane = finish(&slab(&vane, -r * 0.33, -r * 0.18, r * 0.010, 1), 30.0);
        out.append(&pattern(&vane, STRUTS, 0.3), Transform::IDENTITY);
        out.transformed(upright())
    }

    /// Wire guard over the fan.
    fn guard(&self) -> MeshData {
        let r = self.radius;
        let wire = (r * 0.020).max(0.016);
        let mut out = MeshData::default();
        for at in [0.30, 0.55] {
            let ring = Profile::new()
                .arc(r * at, r * 0.075, wire, 0.0, 360.0, 6)
                .close()
                .revolve(36);
            out.append(&ring, Transform::IDENTITY);
        }
        let rod = cylinder(wire, 0.0, r * 0.86, 6).transformed(
            Transform::from_xyz(r * 0.075, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
        );
        out.append(&pattern(&rod, 6, 0.26), Transform::IDENTITY);
        let head = bolt(r * 0.03).transformed(Transform::from_xyz(r * 0.02, r * 0.965, 0.0));
        out.append(&pattern(&head, 6, 0.0), Transform::IDENTITY);
        out.transformed(upright())
    }

    /// Twisted blades on a spinner.
    fn fan(&self) -> MeshData {
        const SPAN: u32 = 6;
        const CHORD: u32 = 5;
        let r = self.radius;
        let mut blade = MeshData::default();
        // Around the blade: along the upper face and back along the lower one.
        let ring = CHORD * 2;
        for i in 0..=SPAN {
            let t = i as f32 / SPAN as f32;
            let at = r * (0.13 + 0.625 * t);
            let pitch = 0.95 - 0.50 * t;
            let chord = r * (0.20 + 0.13 * (t * 2.6).min(1.0) - 0.08 * t * t);
            for k in 0..ring {
                let (c, side) = if k <= CHORD {
                    (k as f32 / CHORD as f32, 1.0)
                } else {
                    ((ring - k) as f32 / CHORD as f32, -1.0)
                };
                let thick = r * 0.020 * (4.0 * c * (1.0 - c)).max(0.10).sqrt();
                let camber = r * 0.030 * 4.0 * c * (1.0 - c);
                let flat = Vec2::new((c - 0.5) * chord, camber + side * thick);
                let turned = Vec2::from_angle(pitch).rotate(flat);
                // Swept back a little towards the tip.
                let sweep = -r * 0.10 * t * t;
                let p = Vec3::new(turned.y - r * 0.05, at, turned.x + sweep);
                blade.vertex(p, Vec3::X, Vec2::new(at, c * chord));
            }
        }
        for i in 0..SPAN {
            for k in 0..ring {
                let (a, b) = (i * ring + k, i * ring + (k + 1) % ring);
                blade.triangle(a, a + ring, b + ring);
                blade.triangle(a, b + ring, b);
            }
        }
        for k in 1..ring - 1 {
            blade.triangle(0, k, k + 1);
            let end = SPAN * ring;
            blade.triangle(end, end + k + 1, end + k);
        }
        let blade = finish(&blade, 40.0);
        let mut out = pattern(&blade, BLADES, 0.0);
        let spinner = Profile::new()
            .corner(0.0, -r * 0.13)
            .corner(r * 0.165, -r * 0.13)
            .to(r * 0.170, -r * 0.05)
            .to(r * 0.150, r * 0.02)
            .to(r * 0.090, r * 0.055)
            .corner(0.0, r * 0.068)
            .close()
            .revolve(24);
        out.append(&spinner, Transform::IDENTITY);
        out.transformed(upright())
    }

    /// The rubber skirt: round fingers side by side, blown up. The torn one hangs down and has lost a
    /// piece.
    fn skirt(&self, torn: bool) -> MeshData {
        let r = self.radius;
        let sag = if torn { 0.10 } else { 0.0 };
        let mut mesh = Profile::new()
            .corner(r * 0.95, -r * 0.36)
            .corner(r * 0.83, -r * 0.36)
            .to(r * (0.92 - sag), -r * 0.44)
            .to(r * (0.95 - sag), -r * 0.52)
            .to(r * (0.92 - sag), -r * (0.62 + sag * 0.4))
            .to(r * 0.86, -r * (0.72 + sag))
            .to(r * 0.93, -r * (0.72 + sag))
            .to(r * (1.02 - sag), -r * (0.64 + sag * 0.4))
            .to(r * (1.05 - sag), -r * 0.52)
            .to(r * (1.02 - sag), -r * 0.42)
            .close()
            .revolve(PLEATS * 8);
        for p in &mut mesh.positions {
            let angle = p.z.atan2(p.y);
            let down = ((-p.x / r - 0.36) / 0.36).clamp(0.0, 1.2);
            // Round in the middle of a finger, a sharp crease where two of them meet.
            // The small number keeps both ends of the seam together, where the root is steep.
            let finger = ((angle * PLEATS as f32 * 0.5).sin().powi(2) + 1e-4).powf(0.25);
            let mut out = 1.0 - 0.085 * (1.0 - finger) * down;
            if torn {
                // One side is ripped open: the edge is drawn up in rags there.
                let rip = (1.0 - ((angle - 0.9) / 0.75).abs()).max(0.0);
                let rags = 0.6 + 0.4 * (angle * 23.0).sin();
                p.x += r * 0.30 * rip.sqrt() * down * rags;
                out -= 0.10 * down * (angle * 5.0).sin().abs();
            }
            p.y *= out;
            p.z *= out;
        }
        finish(&mesh, 48.0).transformed(upright())
    }

    /// What shines: a line in the gap over the skirt and a ring on the underside.
    fn glow(&self) -> MeshData {
        let r = self.radius;
        let mut out = Profile::new()
            .corner(r * 0.84, -r * 0.365)
            .corner(r * 0.955, -r * 0.365)
            .corner(r * 0.955, -r * 0.335)
            .corner(r * 0.84, -r * 0.335)
            .close()
            .revolve(48);
        let under = Profile::new()
            .corner(r * 0.52, -r * 0.40)
            .corner(r * 0.74, -r * 0.40)
            .corner(r * 0.74, -r * 0.36)
            .corner(r * 0.52, -r * 0.36)
            .close()
            .revolve(48);
        out.append(&under, Transform::IDENTITY);
        out.transformed(upright())
    }

    /// The arm to the vehicle, for a pad on the right side.
    fn arm(&self) -> MeshData {
        let r = self.radius;
        let arm = [
            Vec2::new(-r * 0.10, -r * 0.20),
            Vec2::new(r * 0.10, -r * 0.20),
            Vec2::new(r * 0.07, r * 0.20),
            Vec2::new(-r * 0.07, r * 0.20),
        ];
        // `slab` stands along X: from inside the shroud towards the vehicle.
        let mut out = finish(&slab(&arm, -r * 1.42, -r * 0.90, r * 0.03, 1), 30.0);
        for p in &mut out.positions {
            p.y -= r * 0.10;
        }
        let flange = cylinder(r * 0.27, -r * 1.46, -r * 1.36, 20);
        out.append(&flange, Transform::from_xyz(0.0, -r * 0.10, 0.0));
        out
    }
}

/// The parts of one pad. `radius` is that of the skirt.
pub fn pad(mut corner: Corner, radius: f32, arm: bool, style: RimStyle) -> Vec<GearPart> {
    let pad = Pad { radius };
    let key = format!("{radius:.3}");
    let gunmetal: Surface = SurfaceKind::Gunmetal.into();
    let rubber: Surface = SurfaceKind::TireRubber.into();
    let glow: Surface = SurfaceKind::EnergyGlow.into();
    corner.fixed(
        "pad_shroud",
        When::Always,
        style.finish.painted(),
        shape(format!("pad_shroud:{key}"), || pad.shroud()),
    );
    corner.fixed(
        "pad_motor",
        When::Always,
        gunmetal,
        shape(format!("pad_motor:{key}"), || pad.motor()),
    );
    corner.fixed(
        "pad_guard",
        When::Always,
        style.finish.hardware(),
        shape(format!("pad_guard:{key}"), || pad.guard()),
    );
    corner.fixed(
        "pad_glow",
        When::Always,
        glow,
        shape(format!("pad_glow:{key}"), || pad.glow()),
    );
    corner.fixed(
        "pad_skirt",
        When::Inflated,
        rubber,
        shape(format!("pad_skirt:{key}"), || pad.skirt(false)),
    );
    corner.fixed(
        "pad_torn_skirt",
        When::Popped,
        rubber,
        shape(format!("pad_torn_skirt:{key}"), || pad.skirt(true)),
    );
    if arm {
        corner.fixed(
            "pad_arm",
            When::Always,
            SurfaceKind::ZincAlloy.into(),
            shape(format!("pad_arm:{key}"), || pad.arm()),
        );
    }
    let fan = shape(format!("pad_fan:{key}"), || pad.fan());
    let mut parts = corner.parts;
    parts.push(GearPart {
        name: "pad_fan",
        anchor: corner.anchor,
        center: corner.center,
        rest: Quat::IDENTITY,
        turn: Turn::Fan { rate: FAN_RATE },
        when: When::Always,
        surface: SurfaceKind::BlackPlastic.into(),
        shapes: vec![fan],
    });
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wheels::kit::{open_edges, signed_volume};

    #[test]
    fn pads_are_closed_and_as_wide_as_they_should_be() {
        let pad = Pad { radius: 0.55 };
        for (name, mesh) in [
            ("shroud", pad.shroud()),
            ("motor", pad.motor()),
            ("guard", pad.guard()),
            ("fan", pad.fan()),
            ("skirt", pad.skirt(false)),
            ("torn", pad.skirt(true)),
            ("glow", pad.glow()),
            ("arm", pad.arm()),
        ] {
            assert_eq!(open_edges(&mesh), 0, "{name} leaks");
            assert!(signed_volume(&mesh) > 0.0, "{name} is inside out");
        }
        let (lo, hi) = pad.skirt(false).bounds().expect("vertices");
        assert!((hi.x - lo.x) < 1.1 * 1.09, "{}", hi.x - lo.x);
    }
}
