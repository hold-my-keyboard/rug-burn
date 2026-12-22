//! Tank tracks: belts of real links with the wheels they run around.

mod belt;
mod link;
mod path;
mod pod;
mod running;

pub use pod::pod;

use super::gear::Corner;
use super::store::shape;
use super::style::RimStyle;
use super::{Anchor, GearPart, Side, Turn, When};
use crate::surface::{Surface, SurfaceKind};
use belt::{Belt, Sprocket};
use bevy::prelude::*;
use core_sim::shells::{Shell, ShellSpec};
use link::{BeltSpec, LinkKind};
use path::Support;
use running::{SprocketWheel, TwinWheel, WheelKind, roller};

/// The layout of one tank's running gear. Places are (towards the rear, up) from the point on the
/// ground under the middle of the tank.
struct TankPlan {
    belt: BeltSpec,
    teeth: u32,
    sprocket: Vec2,
    idler: Vec2,
    /// Radius of the pins around the idler.
    idler_radius: f32,
    /// Return rollers from the rear to the front, and their height.
    rollers: [f32; 3],
    roller_y: f32,
    roller_radius: f32,
    /// How far the belt hangs between two supports of the upper run, and on the two slopes.
    sag: f32,
    slope_sag: f32,
    road_holes: u32,
    idler_spokes: u32,
}

/// The slot between the two halves of a road wheel, for the guide horns, as a share of the half width.
const SLOT: f32 = 0.17;
/// Outer edge of the road wheels, same share.
const ROAD_EDGE: f32 = 0.76;

fn plan(spec: &ShellSpec) -> TankPlan {
    let half_width = spec.wheels.first().map_or(0.4, |w| w.width * 0.5);
    if spec.shell == Shell::Thimble {
        TankPlan {
            belt: BeltSpec {
                kind: LinkKind::Cast,
                half_width,
                pitch: 0.30,
                thick: 0.15,
                pin: 0.085,
                horn: 0.13,
            },
            teeth: 9,
            sprocket: Vec2::new(3.02, 0.98),
            idler: Vec2::new(-3.02, 0.98),
            idler_radius: 0.42,
            rollers: [1.95, 0.0, -1.95],
            roller_y: 1.24,
            roller_radius: 0.098,
            sag: 0.05,
            slope_sag: 0.03,
            road_holes: 6,
            idler_spokes: 6,
        }
    } else {
        TankPlan {
            belt: BeltSpec {
                kind: LinkKind::Twin,
                half_width,
                pitch: 0.27,
                thick: 0.155,
                pin: 0.09,
                horn: 0.14,
            },
            teeth: 10,
            sprocket: Vec2::new(3.72, 1.05),
            idler: Vec2::new(-3.72, 1.05),
            idler_radius: 0.42,
            rollers: [2.4, 0.0, -2.4],
            roller_y: 1.30,
            roller_radius: 0.105,
            sag: 0.05,
            slope_sag: 0.03,
            road_holes: 10,
            idler_spokes: 8,
        }
    }
}

impl TankPlan {
    /// From the face the wheels run on to the pins.
    fn inside(&self) -> f32 {
        self.belt.thick - self.belt.pin
    }

    /// Everything the belt touches, along the ground to the rear, up and back on top.
    fn supports(&self, spec: &ShellSpec) -> (Vec<Support>, Sprocket) {
        let mut road: Vec<Vec3> = spec
            .wheels
            .iter()
            .filter(|w| w.pos.x > 0.0)
            .map(|w| w.pos)
            .collect();
        road.sort_by(|a, b| a.z.total_cmp(&b.z));
        let last = road.len().saturating_sub(1);
        let mut out: Vec<Support> = road
            .iter()
            .enumerate()
            .map(|(i, pos)| Support {
                center: Vec2::new(pos.z, pos.y),
                radius: pos.y - self.belt.pin,
                sag: if i == last { self.slope_sag } else { 0.0 },
            })
            .collect();
        let index = out.len();
        out.push(Support {
            center: self.sprocket,
            radius: self.belt.pitch,
            sag: self.sag * 0.4,
        });
        out.extend(self.rollers.iter().map(|&z| Support {
            center: Vec2::new(z, self.roller_y),
            radius: self.roller_radius + self.inside(),
            sag: self.sag,
        }));
        if let Some(front) = out.last_mut() {
            front.sag = self.sag * 0.4;
        }
        out.push(Support {
            center: self.idler,
            radius: self.idler_radius,
            sag: self.slope_sag,
        });
        let sprocket = Sprocket {
            index,
            teeth: self.teeth,
        };
        (out, sprocket)
    }
}

/// Both tracks of a tank, with everything that turns inside them.
pub fn tank(spec: &ShellSpec, style: RimStyle) -> Vec<GearPart> {
    let plan = plan(spec);
    let (supports, sprocket) = plan.supports(spec);
    let belt = Belt::new(plan.belt, &supports, sprocket);
    let steel: Surface = SurfaceKind::ZincAlloy.into();
    let rubber: Surface = SurfaceKind::TireRubber.into();
    let metal = style.finish.painted();
    let hardware = style.finish.hardware();
    let w = plan.belt.half_width;
    let [belt_steel, belt_rubber] = belt.shapes(spec.slug);
    let mut parts = Vec::new();

    // Road wheels hang on their own anchors, because every one has its own suspension.
    let radius = |y: f32| y - plan.belt.thick;
    for (index, wheel) in spec.wheels.iter().enumerate() {
        let road = TwinWheel {
            radius: radius(wheel.pos.y),
            slot: w * SLOT,
            edge: w * ROAD_EDGE,
            holes: plan.road_holes,
            kind: WheelKind::Road,
        };
        let side = Side::of(wheel.pos.x);
        let mut corner = Corner::new(Anchor::Wheel(index), side, road.radius);
        twin_wheel(&mut corner, "road_wheel", &road, [rubber, metal, hardware]);
        parts.extend(corner.parts);
    }

    let x = spec.wheels.iter().map(|w| w.pos.x.abs()).sum::<f32>() / spec.wheels.len() as f32;
    for side in Side::BOTH {
        let anchor = Anchor::Track(side);
        let at = |p: Vec2| Vec3::new(side.sign() * x, p.y, p.x);
        // Links look the same from both sides, so left and right share the eight shapes.
        for (name, surface, shapes) in [
            ("belt_steel", steel, &belt_steel),
            ("belt_rubber", rubber, &belt_rubber),
        ] {
            parts.push(GearPart {
                name,
                anchor,
                center: Vec3::X * side.sign() * x,
                rest: Quat::IDENTITY,
                turn: Turn::Belt { pitch: belt.pitch },
                when: When::Always,
                surface,
                shapes: shapes.clone(),
            });
        }

        let pin = plan.belt.thick * 0.58;
        let drive = SprocketWheel {
            teeth: plan.teeth,
            radius: belt.sprocket_radius(plan.teeth),
            pin,
            grip: plan.belt.grip(belt.pitch),
            rise: pin * 0.62,
            ring: w * 0.93,
            thick: w * 0.11,
        };
        let key = drive.key();
        let mut corner = Corner::new(anchor, side, drive.radius);
        corner.center = at(plan.sprocket);
        corner.rolling(
            "sprocket",
            When::Always,
            metal,
            shape(format!("sprocket:{key}"), || drive.build().metal),
        );
        corner.rolling(
            "sprocket_cover",
            When::Always,
            hardware,
            shape(format!("sprocket_cover:{key}"), || drive.build().hardware),
        );
        parts.extend(corner.parts);

        let idler = TwinWheel {
            radius: plan.idler_radius - plan.inside(),
            slot: w * SLOT,
            edge: w * ROAD_EDGE,
            holes: plan.idler_spokes,
            kind: WheelKind::Idler,
        };
        // It turns with the pins, not with its own rim: the belt lies on it without sliding.
        let mut corner = Corner::new(anchor, side, plan.idler_radius);
        corner.center = at(plan.idler);
        twin_wheel(&mut corner, "idler", &idler, [rubber, metal, hardware]);
        parts.extend(corner.parts);

        for z in plan.rollers {
            let mut corner = Corner::new(anchor, side, plan.roller_radius);
            corner.center = at(Vec2::new(z, plan.roller_y));
            let (r, reach) = (plan.roller_radius, w * 1.05);
            corner.rolling(
                "roller",
                When::Always,
                SurfaceKind::Gunmetal.into(),
                shape(format!("roller:{r:.3}:{w:.3}"), || {
                    roller(r, w * SLOT, w * 0.55, reach)
                }),
            );
            parts.extend(corner.parts);
        }
    }
    parts
}

/// Adds the parts of a road wheel or an idler: rubber, metal and hardware.
fn twin_wheel(corner: &mut Corner, name: &'static str, wheel: &TwinWheel, surfaces: [Surface; 3]) {
    let key = wheel.key();
    let [rubber, metal, hardware] = surfaces;
    if wheel.kind == WheelKind::Road {
        corner.rolling(
            "road_tyre",
            When::Always,
            rubber,
            shape(format!("road_tyre:{key}"), || wheel.build().rubber),
        );
    }
    corner.rolling(
        name,
        When::Always,
        metal,
        shape(format!("twin_wheel:{key}"), || wheel.build().metal),
    );
    corner.rolling(
        "wheel_hub",
        When::Always,
        hardware,
        shape(format!("wheel_hub:{key}"), || wheel.build().hardware),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The room the hulls leave for the running gear: top of the belt, and its ends.
    fn room(shell: Shell) -> (f32, f32) {
        if shell == Shell::Thimble {
            (1.52, 3.56)
        } else {
            (1.60, 4.26)
        }
    }

    #[test]
    fn belts_lie_on_the_ground_and_stay_in_the_room_of_the_hull() {
        for shell in [Shell::Thimble, Shell::Bulwark] {
            let plan = plan(shell.spec());
            let (supports, sprocket) = plan.supports(shell.spec());
            let belt = Belt::new(plan.belt, &supports, sprocket);
            let (lo, hi) = belt.reach();
            let (top, end) = room(shell);
            assert!(lo.y.abs() < 0.012, "{shell:?} stands at {}", lo.y);
            assert!(hi.y <= top, "{shell:?} top {}", hi.y);
            assert!(hi.z <= end && lo.z >= -end, "{shell:?} {} {}", lo.z, hi.z);
            let off = (belt.pitch / plan.belt.pitch - 1.0).abs();
            assert!(off < 0.015, "{shell:?} links are {off} off");
            assert!(belt.links > 40, "{shell:?} {} links", belt.links);
        }
    }
}
