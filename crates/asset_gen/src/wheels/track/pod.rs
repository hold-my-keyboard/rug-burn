//! Track pods: what a wheeled shell wears instead of wheels when it goes on treads. A big driven
//! sprocket on the hub, two idlers and a row of rollers on the ground, and an A-frame that holds them.

use super::belt::{Belt, Sprocket};
use super::link::{BAND_SKIN, BeltSpec, LinkKind};
use super::path::Support;
use super::running::{SprocketWheel, TwinWheel, WheelKind, roller};
use super::twin_wheel;
use crate::mesh::MeshData;
use crate::surface::{Surface, SurfaceKind};
use crate::wheels::gear::Corner;
use crate::wheels::kit::{Profile, finish, slab};
use crate::wheels::rim::bolt;
use crate::wheels::store::shape;
use crate::wheels::style::RimStyle;
use crate::wheels::{Anchor, GearPart, Side, Turn, When};
use bevy::prelude::*;
use core_sim::shells::{ShellSpec, WheelSpec};
use std::f32::consts::{PI, TAU};

/// Shares of the wheel radius: size of the sprocket, the idlers and the rollers, and half the length
/// of the ground run.
const SPROCKET: f32 = 0.56;
const IDLER: f32 = 0.215;
const ROLLER: f32 = 0.145;
const LENGTH: f32 = 1.24;
/// Rollers between the two idlers.
const ROLLERS: u32 = 3;
/// Gap between two pods on one side.
const APART: f32 = 0.04;

/// One pod, measured from the wheel centre in side view: `x` towards the rear, `y` up.
struct PodPlan {
    belt: BeltSpec,
    teeth: u32,
    idlers: [Vec2; 2],
    idler_radius: f32,
    rollers: Vec<Vec2>,
    roller_radius: f32,
    /// Radius of the wheel it replaces, and half its width.
    radius: f32,
    half_width: f32,
}

impl PodPlan {
    fn new(wheel: &WheelSpec, room: f32) -> Self {
        let r = wheel.radius;
        let pitch = (r * 0.155 + 0.035).clamp(0.10, 0.26);
        let thick = r * 0.095 + 0.022;
        let belt = BeltSpec {
            kind: LinkKind::Band,
            half_width: wheel.width * 0.47,
            pitch,
            thick,
            pin: thick * 0.70,
            horn: r * 0.055,
        };
        let inside = belt.thick - belt.pin;
        let idler_radius = r * IDLER;
        let half = (r * LENGTH).min(room - APART);
        let at = half - idler_radius - inside - belt.pin;
        let floor = -r + belt.thick;
        let roller_radius = r * ROLLER;
        let count = ROLLERS + 1;
        Self {
            belt,
            teeth: (TAU * r * SPROCKET / pitch).round().max(8.0) as u32,
            idlers: [-1.0, 1.0].map(|s| Vec2::new(s * at, floor + idler_radius)),
            idler_radius,
            rollers: (1..count)
                .map(|i| {
                    let t = i as f32 / count as f32 * 2.0 - 1.0;
                    Vec2::new(t * at, floor + roller_radius)
                })
                .collect(),
            roller_radius,
            radius: r,
            half_width: wheel.width * 0.5,
        }
    }

    fn belt(&self) -> Belt {
        let inside = self.belt.thick - self.belt.pin;
        let sag = self.radius * 0.02;
        let ground = |center: Vec2, radius: f32, sag: f32| Support {
            center,
            radius: radius + inside,
            sag,
        };
        let mut supports = vec![ground(self.idlers[0], self.idler_radius, 0.0)];
        supports.extend(
            self.rollers
                .iter()
                .map(|&c| ground(c, self.roller_radius, 0.0)),
        );
        supports.push(ground(self.idlers[1], self.idler_radius, sag));
        let sprocket = Sprocket {
            index: supports.len(),
            teeth: self.teeth,
        };
        supports.push(Support {
            center: Vec2::ZERO,
            radius: self.radius * SPROCKET,
            sag,
        });
        Belt::new(self.belt, &supports, sprocket)
    }

    /// The driven wheel. Its teeth reach into the rubber band, but not through it.
    fn drive(&self, belt: &Belt) -> SprocketWheel {
        SprocketWheel {
            teeth: self.teeth,
            radius: belt.sprocket_radius(self.teeth),
            pin: self.belt.thick * 0.75,
            grip: 0.0,
            rise: self.belt.thick * BAND_SKIN * 0.5,
            ring: self.half_width * 0.52,
            thick: self.half_width * 0.16,
        }
    }

    /// The frame: two legs and a beam on the outer side, the same inside, and the tube over the axle.
    fn frame(&self) -> MeshData {
        let (w, r) = (self.half_width, self.radius);
        let [front, rear] = self.idlers;
        let hub = Vec2::new(0.0, 0.0);
        let mut raw = MeshData::default();
        for (x0, x1) in [(w * 0.76, w * 0.92), (-w * 0.92, -w * 0.76)] {
            let bevel = (w * 0.05).min(0.02);
            for (a, b, thick) in [
                (hub, front, r * 0.085),
                (hub, rear, r * 0.085),
                (front, rear, r * 0.075),
            ] {
                // Beams overlap in the joints. A hair of difference in depth keeps their faces apart.
                let shy = if a == front {
                    0.012
                } else if b == rear {
                    0.006
                } else {
                    0.0
                };
                raw.append(
                    &slab(&beam(a, b, thick), x0 + shy, x1 - shy, bevel, 1),
                    Transform::IDENTITY,
                );
            }
        }
        let mut out = finish(&raw, 32.0);
        let tube = Profile::new()
            .corner(0.0, -w * 1.02)
            .corner(r * 0.15, -w * 1.02)
            .to(r * 0.17, -w * 0.96)
            .to(r * 0.17, w * 0.90)
            .to(r * 0.15, w * 0.97)
            .corner(r * 0.10, w * 0.99)
            .corner(0.0, w * 0.99)
            .close()
            .revolve(24);
        out.append(&tube, Transform::IDENTITY);
        for center in self.idlers {
            let boss = Profile::new()
                .corner(0.0, -w * 0.95)
                .corner(r * 0.075, -w * 0.95)
                .corner(r * 0.075, w * 0.95)
                .to(r * 0.060, w * 0.98)
                .corner(0.0, w * 0.98)
                .close()
                .revolve(16);
            out.append(&boss, Transform::from_xyz(0.0, center.y, center.x));
        }
        out
    }

    /// Bolts on the outer joints of the frame.
    fn bolts(&self) -> MeshData {
        let (w, r) = (self.half_width, self.radius);
        let mut out = MeshData::default();
        let head = bolt(r * 0.026);
        for k in 0..6 {
            let turn = Vec2::from_angle(k as f32 / 6.0 * TAU) * r * 0.125;
            out.append(&head, Transform::from_xyz(w * 0.985, turn.x, turn.y));
        }
        for center in self.idlers.iter().chain(&self.rollers) {
            let big = bolt(r * 0.034);
            out.append(&big, Transform::from_xyz(w * 0.975, center.y, center.x));
        }
        out
    }
}

/// A bar with round ends from `a` to `b`, as an outline in the wheel plane (up, towards the rear).
fn beam(a: Vec2, b: Vec2, half: f32) -> Vec<Vec2> {
    const STEPS: u32 = 5;
    let flip = |p: Vec2| Vec2::new(p.y, p.x);
    let (a, b) = (flip(a), flip(b));
    let along = (b - a).normalize_or(Vec2::X).to_angle();
    let mut out = Vec::new();
    for (center, from) in [(b, along - PI * 0.5), (a, along + PI * 0.5)] {
        for k in 0..=STEPS {
            let turn = from + PI * k as f32 / STEPS as f32;
            out.push(center + Vec2::from_angle(turn) * half);
        }
    }
    out
}

/// The parts of the pod that replaces one wheel.
pub fn pod(spec: &ShellSpec, index: usize, style: RimStyle) -> Vec<GearPart> {
    let Some(wheel) = spec.wheels.get(index) else {
        return Vec::new();
    };
    let side = Side::of(wheel.pos.x);
    // Half the way to the next wheel on this side.
    let room = spec
        .wheels
        .iter()
        .filter(|w| Side::of(w.pos.x) == side)
        .map(|w| (w.pos.z - wheel.pos.z).abs())
        .filter(|gap| *gap > 0.01)
        .fold(f32::MAX, f32::min)
        * 0.5;
    let plan = PodPlan::new(wheel, room);
    let belt = plan.belt();
    let anchor = Anchor::Wheel(index);
    let key = format!(
        "{:.3}:{:.3}:{:.3}",
        wheel.radius, wheel.width, plan.idlers[1].x
    );
    let metal = style.finish.painted();
    let hardware = style.finish.hardware();
    let rubber: Surface = SurfaceKind::TireRubber.into();
    let [steel_shapes, rubber_shapes] = belt.shapes(&format!("pod:{key}"));
    let mut parts: Vec<GearPart> = [
        ("belt_steel", SurfaceKind::ZincAlloy.into(), steel_shapes),
        ("belt_rubber", rubber, rubber_shapes),
    ]
    .into_iter()
    .map(|(name, surface, shapes)| GearPart {
        name,
        anchor,
        center: Vec3::ZERO,
        rest: Quat::IDENTITY,
        turn: Turn::Belt { pitch: belt.pitch },
        when: When::Always,
        surface,
        shapes,
    })
    .collect();

    let w = plan.half_width;
    let drive = plan.drive(&belt);
    let sprocket_key = drive.key();
    let mut corner = Corner::new(anchor, side, drive.radius);
    corner.rolling(
        "sprocket",
        When::Always,
        metal,
        shape(format!("sprocket:{sprocket_key}"), || drive.build().metal),
    );
    corner.roll = plan.idler_radius;
    let idler = TwinWheel {
        radius: plan.idler_radius,
        slot: w * 0.17,
        edge: w * 0.70,
        holes: 6,
        kind: WheelKind::Idler,
    };
    for center in plan.idlers {
        corner.center = Vec3::new(0.0, center.y, center.x);
        twin_wheel(&mut corner, "idler", &idler, [rubber, metal, hardware]);
    }
    corner.roll = plan.roller_radius;
    let r = plan.roller_radius;
    for center in &plan.rollers {
        corner.center = Vec3::new(0.0, center.y, center.x);
        corner.rolling(
            "roller",
            When::Always,
            SurfaceKind::Gunmetal.into(),
            shape(format!("roller:{r:.3}:{w:.3}"), || {
                roller(r, w * 0.17, w * 0.66, w * 0.72)
            }),
        );
    }
    corner.center = Vec3::ZERO;
    corner.fixed(
        "pod_frame",
        When::Always,
        SurfaceKind::Gunmetal.into(),
        shape(format!("pod_frame:{key}"), || plan.frame()),
    );
    corner.fixed(
        "pod_bolts",
        When::Always,
        hardware,
        shape(format!("pod_bolts:{key}"), || plan.bolts()),
    );
    parts.extend(corner.parts);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::shells::{DriveKind, SHELLS};

    #[test]
    fn pods_stand_on_the_ground_and_fit_side_by_side() {
        for spec in SHELLS.iter().filter(|s| s.drive == DriveKind::Wheeled) {
            for wheel in spec.wheels.iter().filter(|w| w.pos.x > 0.0) {
                let plan = PodPlan::new(wheel, 9.0);
                let (lo, hi) = plan.belt().reach();
                let name = format!("{} z {}", spec.slug, wheel.pos.z);
                assert!((lo.y + wheel.radius).abs() < 0.015, "{name}: {}", lo.y);
                assert!(hi.y < wheel.radius, "{name}: {}", hi.y);
                assert!((hi.z + lo.z).abs() < 0.1, "{name}: {} {}", lo.z, hi.z);
                assert!(hi.z > wheel.radius, "{name} is longer than a wheel");
            }
        }
    }

    #[test]
    fn teeth_do_not_come_through_the_rubber() {
        for spec in SHELLS.iter().filter(|s| s.drive == DriveKind::Wheeled) {
            let plan = PodPlan::new(&spec.wheels[0], 9.0);
            let drive = plan.drive(&plan.belt());
            let teeth = drive.build().metal;
            let tip = teeth.positions.iter().map(|p| p.yz().length());
            let tip = tip.fold(0.0, f32::max);
            // A tooth stands in the middle of a link, where the band is nearest to the axle.
            let middle = drive.radius * (PI / drive.teeth as f32).cos();
            let skin = middle + plan.belt.thick * BAND_SKIN;
            assert!(tip > drive.radius && tip < skin, "{}: {tip}", spec.slug);
        }
    }
}
