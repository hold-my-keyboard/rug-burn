//! Everything a vehicle stands on: tyres, rims, brakes, tank tracks, track pods, roller wheels and hover
//! pads, built to the sizes in the shell table. Arms, shocks and shafts belong to the vehicle models.
//!
//! [`running_gear`] returns a flat list of parts for one shell with one drivetrain. A part hangs on an
//! [`Anchor`] (a wheel centre, or a whole tank track) and knows how it moves there ([`Turn`]). The two
//! small functions that turn simulation state into transforms are here too, so everybody who shows a
//! vehicle moves it the same way:
//!
//! ```text
//! on the vehicle  = gear.anchor_pose(part.anchor, &wheels, popped)
//! on the anchor   = part.pose(travel, seconds)
//! mesh to show    = part.shapes[part.shape_at(travel)].lods
//! ```
//!
//! `travel` is how many units the anchor has rolled: add up `spin_speed * radius * dt` of the wheel,
//! or the mean of its side for a track.

mod font;
mod gear;
mod hover;
mod hub;
mod kit;
mod mecanum;
mod plate;
mod preview;
mod rim;
mod section;
mod stamp;
mod store;
mod style;
mod track;
mod tyre;

pub use gear::{running_gear, tyre_spec};
pub use preview::{preview, same_name};
pub use store::Shape;
pub use style::{RimDesign, RimFinish, RimStyle, rim_style};

use crate::surface::Surface;
use bevy::prelude::*;
use core_sim::loadout::Drivetrain;
use core_sim::shells::{DriveKind, Shell};
use core_sim::vehicle::Wheels;
use std::f32::consts::TAU;

/// Meshes in a [`GearPart`] whose [`Turn`] is a belt: the belt moved on by this fraction of a link
/// each. Ray tracing cannot scroll a texture, so the motion is in the shapes.
pub const BELT_PHASES: usize = 8;

/// How far a tank track may follow its road wheels up and down on the hull.
const TRACK_RIDE: (f32, f32) = (-0.14, 0.16);
/// How far a road wheel may leave the straight line of the lower run of the belt.
const ROAD_WHEEL_PLAY: (f32, f32) = (-0.02, 0.07);

/// Which side of the vehicle something is on, which is also which way its outer face points.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    /// `+1` for the right side, where the outer face points along `+X`; `-1` for the left.
    pub fn sign(self) -> f32 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }

    /// The side of something at this `x` position.
    pub fn of(x: f32) -> Self {
        if x < 0.0 { Self::Left } else { Self::Right }
    }
}

/// What a part hangs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Anchor {
    /// The centre of wheel `i` of [`ShellSpec::wheels`](core_sim::shells::ShellSpec::wheels). Moves
    /// with the suspension and steers.
    Wheel(usize),
    /// One tank track with its sprocket, idler and return rollers. Its origin is on the ground under
    /// the middle of the vehicle, so parts are placed in vehicle coordinates.
    Track(Side),
}

/// How a part moves on its anchor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    /// Not at all: brake calipers, pod frames, hover pads.
    Still,
    /// Rolls around its X axis like a wheel of this radius.
    Roll { radius: f32 },
    /// A belt. `pitch` is the length of one link; there are [`BELT_PHASES`] shapes to swap.
    Belt { pitch: f32 },
    /// Spins all the time around its Y axis, radians per second.
    Fan { rate: f32 },
}

/// When a part is there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    Always,
    /// Gone when the tyre of its wheel is popped.
    Inflated,
    /// Only there when the tyre of its wheel is popped.
    Popped,
}

/// One mesh with one material.
#[derive(Clone, Debug)]
pub struct GearPart {
    pub name: &'static str,
    pub anchor: Anchor,
    /// Where it sits and what it turns around, relative to the anchor.
    pub center: Vec3,
    /// How the shape is turned at rest. Left wheels are right wheels turned round.
    pub rest: Quat,
    pub turn: Turn,
    pub when: When,
    /// `BodyPaint` and `TrimPaint` take their look from the paint job.
    pub surface: Surface,
    /// One, or [`BELT_PHASES`] for a belt.
    pub shapes: Vec<Shape>,
}

impl GearPart {
    /// Place and rotation relative to the anchor.
    pub fn pose(&self, travel: f32, seconds: f32) -> Transform {
        let turn = match self.turn {
            Turn::Still | Turn::Belt { .. } => Quat::IDENTITY,
            Turn::Roll { radius } => Quat::from_rotation_x(-(travel / radius) % TAU),
            Turn::Fan { rate } => Quat::from_rotation_y((rate * seconds) % TAU),
        };
        Transform::from_translation(self.center).with_rotation(turn * self.rest)
    }

    /// Which of the shapes to show.
    pub fn shape_at(&self, travel: f32) -> usize {
        match self.turn {
            // The nearest one: the pins are never more than half a step off the teeth of the sprocket.
            Turn::Belt { pitch } => {
                let count = self.shapes.len().max(1);
                let steps = (travel / pitch).rem_euclid(1.0) * count as f32;
                steps.round() as usize % count
            }
            _ => 0,
        }
    }

    /// Whether the part shows with this wheel's tyre popped or not.
    pub fn shows(&self, popped: bool) -> bool {
        match self.when {
            When::Always => true,
            When::Inflated => !popped,
            When::Popped => popped,
        }
    }
}

/// Everything under one vehicle.
#[derive(Clone, Debug)]
pub struct RunningGear {
    pub shell: Shell,
    pub drivetrain: Drivetrain,
    pub parts: Vec<GearPart>,
    /// How far each wheel drops when its tyre is popped.
    pub drop: Vec<f32>,
}

impl RunningGear {
    /// Place and rotation of an anchor on the vehicle. `popped` has a bit per wheel, as in
    /// [`Status::popped`](core_sim::combat::Status).
    pub fn anchor_pose(&self, anchor: Anchor, wheels: &Wheels, popped: u16) -> Transform {
        let spec = self.shell.spec();
        match anchor {
            Anchor::Wheel(index) => {
                let (Some(wheel), Some(now)) = (spec.wheels.get(index), wheels.each.get(index))
                else {
                    return Transform::IDENTITY;
                };
                let mut lift = now.compression;
                if spec.drive == DriveKind::Tracked {
                    let (ride, slope) = self.track_ride(Side::of(wheel.pos.x), wheels);
                    let belt = ride + slope * wheel.pos.z;
                    lift = belt + (lift - belt).clamp(ROAD_WHEEL_PLAY.0, ROAD_WHEEL_PLAY.1);
                }
                if popped & (1 << index as u16) != 0 {
                    lift -= self.drop.get(index).copied().unwrap_or(0.0);
                }
                Transform::from_translation(wheel.pos + Vec3::Y * lift)
                    .with_rotation(Quat::from_rotation_y(now.steer))
            }
            Anchor::Track(side) => {
                let (ride, slope) = self.track_ride(side, wheels);
                Transform::from_translation(Vec3::Y * ride)
                    .with_rotation(Quat::from_rotation_x(-slope.atan()))
            }
        }
    }

    /// The straight line through the road wheels of one side: height at the middle and rise per unit
    /// towards the rear.
    fn track_ride(&self, side: Side, wheels: &Wheels) -> (f32, f32) {
        let spec = self.shell.spec();
        let (mut n, mut z, mut y, mut zz, mut zy) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (wheel, now) in spec.wheels.iter().zip(&wheels.each) {
            if Side::of(wheel.pos.x) != side {
                continue;
            }
            n += 1.0;
            z += wheel.pos.z;
            y += now.compression;
            zz += wheel.pos.z * wheel.pos.z;
            zy += wheel.pos.z * now.compression;
        }
        let spread: f32 = n * zz - z * z;
        if spread < 1e-3 {
            return (0.0, 0.0);
        }
        let slope = (n * zy - z * y) / spread;
        let ride = (y - slope * z) / n;
        let reach = spec.size.z * 0.5;
        // The ends of the track stay within the range too, or they would hit the fenders.
        let steepest = (TRACK_RIDE.1 - TRACK_RIDE.0) * 0.5 / reach;
        (
            ride.clamp(TRACK_RIDE.0, TRACK_RIDE.1),
            slope.clamp(-steepest, steepest),
        )
    }

    /// Triangles on screen when everything shows level `lod`.
    pub fn triangle_count(&self, lod: usize) -> usize {
        self.parts
            .iter()
            .filter(|p| p.shows(false))
            .filter_map(|p| p.shapes.first()?.lods.get(lod))
            .map(|m| m.triangle_count())
            .sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceKind;
    use std::sync::Arc;

    #[test]
    fn a_belt_shows_the_nearest_of_its_shapes() {
        let shape = |k: usize| Shape {
            key: k.to_string(),
            lods: Arc::default(),
        };
        let belt = GearPart {
            name: "belt",
            anchor: Anchor::Track(Side::Left),
            center: Vec3::ZERO,
            rest: Quat::IDENTITY,
            turn: Turn::Belt { pitch: 0.4 },
            when: When::Always,
            surface: SurfaceKind::ZincAlloy.into(),
            shapes: (0..BELT_PHASES).map(shape).collect(),
        };
        for (travel, wanted) in [
            (0.0, 0),
            (0.02, 0),
            (0.03, 1),
            (0.21, 4),
            (0.39, 0),
            (-0.05, 7),
        ] {
            assert_eq!(belt.shape_at(travel), wanted, "after {travel}");
        }
    }
}
