//! How far away and how high the camera sits, by the size of the vehicle, and how wide it sees.
//!
//! The room feels huge when the camera is low and close: about as high over the floor as two toy
//! cars stacked. The numbers come from the shell table, so a new shell is framed without tuning.

use super::math::smooth;
use core_sim::prelude::*;

/// Vertical field of view in degrees at rest, unless the player picks another.
pub const FOV: f32 = 46.0;
/// Degrees the view opens at top speed, and on top of that while boosting.
const FOV_SPEED: f32 = 4.0;
const FOV_BOOST: f32 = 8.0;
/// With a wall in the back the camera gets close, and the view opens so that the vehicle stays in
/// the picture: up to this many degrees, making up for this share of the lost distance.
const FOV_SQUEEZED: f32 = 66.0;
const SQUEEZE_SHARE: f32 = 0.75;
/// No picture gets wider than this, in degrees. Only screens wider than 32:9 reach it.
const FOV_WIDEST: f32 = 122.0;

/// Eye to pivot: a fixed part, and what each unit of length, width and height adds.
const DISTANCE: f32 = 4.4;
const DISTANCE_LENGTH: f32 = 0.74;
const DISTANCE_WIDTH: f32 = 0.60;
const DISTANCE_HEIGHT: f32 = 0.40;
/// The rear wheels stand on the ground this far down in the picture, at least: 0 is its middle, 1
/// its edge. A car whose wheels are cut off floats.
const GROUND_LINE: f32 = 0.93;
/// From the back of a truck to the axle of the sentry trailer it tows.
const TRAILER_AXLE: f32 = 2.6;
/// Space between the top of the weapon and the line of sight.
const HEADROOM: f32 = 0.75;
/// How much of a weapon's scale stands above its mount.
const WEAPON_HEIGHT: f32 = 0.95;
/// Looks down by this many radians when driving on the flat.
const PITCH: f32 = -0.085;
/// Top speed pulls the camera back by this share, a boost by the second one.
const SPEED_STRETCH: f32 = 0.10;
const BOOST_STRETCH: f32 = 0.10;

/// Where the camera sits around one shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    /// From the pivot back to the eye, standing still.
    pub distance: f32,
    /// Height of the pivot over the ground under the vehicle. The line of sight passes through it,
    /// just over the weapon on the roof.
    pub height: f32,
    /// Resting pitch in radians, negative looks down.
    pub pitch: f32,
    /// How quickly the camera swings around behind the vehicle, per second.
    pub turn_rate: f32,
}

impl Framing {
    pub fn of(spec: &ShellSpec) -> Self {
        let fitting = DISTANCE
            + spec.size.z * DISTANCE_LENGTH
            + spec.size.x * DISTANCE_WIDTH
            + spec.size.y * DISTANCE_HEIGHT;
        let top = spec
            .size
            .y
            .max(spec.primary_mount.y + WEAPON_HEIGHT * spec.mount_scale);
        let height = top + HEADROOM;
        Self {
            distance: fitting.max(grounded(rear_wheels(spec), height)),
            height,
            pitch: PITCH,
            // Light cars whip the camera around, a big rig drags it.
            turn_rate: 7.6 - 2.4 * smooth(30.0, 220.0, spec.mass),
        }
    }

    /// Further away, so that a trailer in tow is in the picture too.
    pub fn with_trailer(self, spec: &ShellSpec) -> Self {
        let axle = spec.size.z / 2.0 + TRAILER_AXLE;
        Self {
            distance: self.distance.max(grounded(axle, self.height)),
            ..self
        }
    }

    /// Distance at a share of the top speed, with `boost` from 0 to 1.
    pub fn distance_at(&self, speed_share: f32, boost: f32) -> f32 {
        let speed = smooth(0.1, 1.0, speed_share);
        self.distance * (1.0 + SPEED_STRETCH * speed + BOOST_STRETCH * boost.clamp(0.0, 1.0))
    }
}

/// How far behind the middle of the vehicle its last wheels stand.
fn rear_wheels(spec: &ShellSpec) -> f32 {
    let wheels = spec.wheels.iter().map(|w| w.pos.z);
    wheels.reduce(f32::max).unwrap_or(spec.size.z / 2.0)
}

/// A wheel on the ground `rear` units behind the middle, seen from the pivot: units along the line
/// of sight, towards the eye, and units below it.
fn on_ground(rear: f32, height: f32) -> (f32, f32) {
    let (sin, cos) = (-PITCH).sin_cos();
    (rear * cos - height * sin, height * cos + rear * sin)
}

/// The distance from which that wheel is seen on [`GROUND_LINE`].
fn grounded(rear: f32, height: f32) -> f32 {
    let (nearer, below) = on_ground(rear, height);
    nearer + below / (GROUND_LINE * (FOV.to_radians() / 2.0).tan())
}

/// What the field of view depends on.
#[derive(Clone, Copy, Debug)]
pub struct Zoom {
    /// Share of the top speed.
    pub speed: f32,
    /// 0 to 1.
    pub boost: f32,
    /// Distance to the vehicle as a share of what the camera would like to have.
    pub room: f32,
}

#[cfg(test)]
impl Zoom {
    pub const RESTING: Self = Self {
        speed: 0.0,
        boost: 0.0,
        room: 1.0,
    };
}

/// Vertical field of view in radians. The vertical angle is what stays fixed: a wider window shows
/// more of the room to the sides instead of zooming, and 32:9 stays free of the stretched edges
/// that a wide vertical angle would give.
pub fn field_of_view(zoom: Zoom, aspect: f32) -> f32 {
    let opened =
        FOV + FOV_SPEED * smooth(0.3, 1.0, zoom.speed) + FOV_BOOST * zoom.boost.clamp(0.0, 1.0);
    let half = (opened.to_radians() / 2.0).tan();
    let squeezed = half / zoom.room.clamp(0.1, 1.0).powf(SQUEEZE_SHARE);
    let limit = (FOV_SQUEEZED.to_radians() / 2.0).tan().max(half);
    let widest = (FOV_WIDEST.to_radians() / 2.0).tan() / aspect.max(0.1);
    2.0 * squeezed.min(limit).min(widest).atan()
}

/// The angle from edge to edge that goes with a vertical field of view.
#[cfg(test)]
fn horizontal(vertical: f32, aspect: f32) -> f32 {
    2.0 * ((vertical / 2.0).tan() * aspect).atan()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_fills_a_good_part_of_the_screen() {
        let half_view = (FOV.to_radians() / 2.0).tan();
        for shell in Shell::ALL {
            let spec = shell.spec();
            let frame = Framing::of(spec);
            let to_bumper = frame.distance * frame.pitch.cos() - spec.size.z / 2.0;
            assert!(
                to_bumper > 5.5,
                "{}: {to_bumper} from the bumper",
                spec.name
            );
            // Share of the screen height that the back of the vehicle takes.
            let share = spec.size.y / (2.0 * half_view * to_bumper);
            println!(
                "{:11} distance {:4.1} height {:3.1} bumper {:4.1} away, {:2.0} % of the height",
                spec.name,
                frame.distance,
                frame.height,
                to_bumper,
                share * 100.0
            );
            assert!((0.2..0.62).contains(&share), "{}: {share}", spec.name);
            // The eye stays low, and well under the bed (26 units).
            let eye = frame.height - frame.pitch.sin() * frame.distance;
            assert!((4.0..9.5).contains(&eye), "{}: eye at {eye}", spec.name);
            // It stands on the ground, and the picture shows it.
            let (nearer, below) = on_ground(rear_wheels(spec), frame.height);
            let line = below / (frame.distance - nearer) / half_view;
            assert!(line < GROUND_LINE + 0.01, "{}: wheels at {line}", spec.name);
            // Nothing on the roof reaches into the line of sight.
            assert!(frame.height > spec.primary_mount.y + 0.9 * spec.mount_scale);
        }
    }

    #[test]
    fn a_trailer_is_in_the_picture_but_the_truck_stays_big() {
        for shell in [Shell::Longhaul, Shell::Slabside] {
            let spec = shell.spec();
            let alone = Framing::of(spec);
            let towing = alone.with_trailer(spec);
            println!(
                "{:11} {:4.1} to {:4.1}",
                spec.name, alone.distance, towing.distance
            );
            assert!(towing.distance > alone.distance + 1.0);
            assert!(towing.distance < alone.distance * 1.3);
        }
    }

    #[test]
    fn wide_screens_see_more_without_fish_eye() {
        let wide = |aspect| {
            let vertical = field_of_view(Zoom::RESTING, aspect);
            (
                vertical.to_degrees(),
                horizontal(vertical, aspect).to_degrees(),
            )
        };
        let (tall, hd) = wide(16.0 / 9.0);
        let (same, ultra) = wide(32.0 / 9.0);
        assert!((tall - same).abs() < 1e-3, "the vertical angle is fixed");
        assert!(ultra > hd + 30.0 && ultra < 115.0, "{ultra}");
        // Boosting on three screens in a row is still not a fish-eye.
        let fast = Zoom {
            speed: 1.0,
            boost: 1.0,
            room: 0.3,
        };
        let vertical = field_of_view(fast, 48.0 / 9.0);
        assert!(horizontal(vertical, 48.0 / 9.0).to_degrees() <= FOV_WIDEST + 0.01);
    }

    #[test]
    fn speed_and_boost_open_the_view() {
        let frame = Framing::of(Shell::Brickhouse.spec());
        assert!(frame.distance_at(1.0, 0.0) > frame.distance_at(0.0, 0.0));
        assert!(frame.distance_at(1.0, 1.0) > frame.distance_at(1.0, 0.0));
        let at = |speed, boost, room| field_of_view(Zoom { speed, boost, room }, 1.78);
        assert!(at(1.0, 0.0, 1.0) > at(0.0, 0.0, 1.0) && at(1.0, 1.0, 1.0) > at(1.0, 0.0, 1.0));
        // Against a wall, too, but not without end.
        assert!(at(0.0, 0.0, 0.6) > at(0.0, 0.0, 0.8));
        assert!((at(0.0, 0.0, 0.1).to_degrees() - FOV_SQUEEZED).abs() < 0.01);
        assert!((at(0.0, 0.0, 1.0).to_degrees() - FOV).abs() < 0.01);
    }
}
