//! How far away and how high the camera sits, by the size of the vehicle, and how wide it sees.
//!
//! The room feels huge when the camera is low and close, but a driver needs to see the road: the
//! eye sits just high enough to look over the car at the ground a car length or so ahead of its
//! nose. Two directions start there. The *aim line* meets the floor further on; the guns, the
//! marks and the crosshair go by it. The *picture* is tilted down against it, so that the car and
//! the road fill the screen and the crosshair stands above the middle. All of it comes from the
//! shell table, so a new shell is framed without tuning.

use super::math::smooth;
use client_base::prefs::DrivePrefs;
use core_sim::prelude::*;

/// Vertical field of view in degrees at rest, unless the player picks another.
pub const FOV: f32 = 48.0;
/// Degrees the view opens at top speed, and on top of that while boosting. Little: a picture that
/// stretches makes it hard to line up with a track.
const FOV_SPEED: f32 = 3.0;
const FOV_BOOST: f32 = 5.0;
/// With a wall in the back the camera gets close, and the view opens so that the vehicle stays in
/// the picture: up to this many degrees, making up for this share of the lost distance.
const FOV_SQUEEZED: f32 = 68.0;
const SQUEEZE_SHARE: f32 = 0.75;
/// No picture gets wider than this, in degrees. Only screens wider than 32:9 reach it.
const FOV_WIDEST: f32 = 122.0;

/// Eye to pivot: a fixed part, and what each unit of length, width and height adds.
const DISTANCE: f32 = 5.0;
const DISTANCE_LENGTH: f32 = 0.90;
const DISTANCE_WIDTH: f32 = 0.70;
const DISTANCE_HEIGHT: f32 = 0.45;
/// The driver sees the ground from this many car lengths ahead of the nose, at the latest.
const GROUND_AHEAD: f32 = 1.65;
/// The eye sits at least this much higher around the pivot than the aim line asks for, radians.
const LIFT: f32 = 0.12;
/// On the flat the aim line meets the floor this many units ahead of the vehicle.
const AIM_REACH: f32 = 80.0;
/// The picture looks down by this much more than the aim line, radians. Tall trucks and trailers
/// may take a little more, before the camera has to move back for their wheels.
const DIP: f32 = 0.12;
const DIP_TALL: f32 = 0.14;
const DIP_TOWING: f32 = 0.17;
/// The rear wheels stand on the ground this far down in the picture, at most: 0 is its middle, 1
/// its edge. A car whose wheels are cut off floats.
const GROUND_LINE: f32 = 0.93;
/// From the back of a truck to the axle of the sentry trailer it tows.
const TRAILER_AXLE: f32 = 2.6;
/// Space between the top of the weapon and the pivot.
const HEADROOM: f32 = 0.75;
/// How much of a weapon's scale stands above its mount.
const WEAPON_HEIGHT: f32 = 0.95;
/// Top speed pulls the camera back by this share, a boost by the second one.
const SPEED_STRETCH: f32 = 0.05;
const BOOST_STRETCH: f32 = 0.04;
/// Height, distance and the two angles depend on each other. After this many rounds they agree.
const ROUNDS: usize = 12;

/// What the player likes, as shares of the designed picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taste {
    /// How far the eye is lifted over the aim line.
    pub height: f32,
    pub distance: f32,
}

impl Default for Taste {
    fn default() -> Self {
        Self {
            height: 1.0,
            distance: 1.0,
        }
    }
}

impl From<&DrivePrefs> for Taste {
    fn from(prefs: &DrivePrefs) -> Self {
        Self {
            height: prefs.camera_height,
            distance: prefs.camera_distance,
        }
    }
}

/// Where the camera sits around one shell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Framing {
    /// From the pivot back to the eye, standing still.
    pub distance: f32,
    /// Height of the pivot over the ground under the vehicle, just over the weapon on the roof.
    pub height: f32,
    /// Resting pitch of the aim line in radians, negative looks down.
    pub pitch: f32,
    /// The eye sits higher around the pivot than straight behind the aim line, by this angle.
    pub lift: f32,
    /// The picture looks further down than the aim line, by this angle.
    pub dip: f32,
    /// How quickly the camera swings around behind the vehicle, per second.
    pub turn_rate: f32,
}

impl Framing {
    /// Around a shell, with a sentry trailer in tow or without.
    pub fn of(spec: &ShellSpec, trailer: bool, taste: Taste) -> Self {
        let fitting = DISTANCE
            + spec.size.z * DISTANCE_LENGTH
            + spec.size.x * DISTANCE_WIDTH
            + spec.size.y * DISTANCE_HEIGHT;
        let weapon = spec.primary_mount.y + WEAPON_HEIGHT * spec.mount_scale;
        // The last wheels that have to be in the picture.
        let (rear, lowest) = if trailer {
            (spec.size.z / 2.0 + TRAILER_AXLE, DIP_TOWING)
        } else {
            (rear_wheels(spec), DIP_TALL)
        };
        let mut frame = Self {
            distance: fitting,
            height: spec.size.y.max(weapon) + HEADROOM,
            pitch: -0.08,
            lift: LIFT,
            dip: DIP,
            // Light cars whip the camera around, a big rig drags it.
            turn_rate: 7.6 - 2.4 * smooth(30.0, 220.0, spec.mass),
        };
        for _ in 0..ROUNDS {
            let (back, _) = frame.eye();
            let over = (over_roof(spec, back) - frame.height) / frame.distance;
            frame.lift = (over.clamp(0.0, 0.9).asin() + frame.pitch).max(LIFT);
            frame.settle(fitting, rear, lowest);
        }
        if taste != Taste::default() {
            let wanted = frame.distance * taste.distance;
            frame.lift *= taste.height;
            frame.distance = wanted;
            for _ in 0..ROUNDS {
                frame.settle(wanted, rear, lowest);
            }
        }
        frame
    }

    /// Where the eye rests on the flat: how far behind the middle of the vehicle, and how high over
    /// the ground.
    pub fn eye(&self) -> (f32, f32) {
        let (sin, cos) = (self.lift - self.pitch).sin_cos();
        (self.distance * cos, self.height + self.distance * sin)
    }

    /// Points the aim line and the picture to where they belong from here. Then `wanted` is the
    /// distance, or as much more as it takes to have the wheels `rear` units behind the middle in a
    /// picture that dips by no more than `lowest`.
    fn settle(&mut self, wanted: f32, rear: f32, lowest: f32) {
        let (back, eye) = self.eye();
        self.pitch = -(eye / (back + AIM_REACH)).atan();
        let edge = (GROUND_LINE * (FOV.to_radians() / 2.0).tan()).atan();
        let wheels = (eye / (back - rear).max(1.0)).atan();
        self.dip = (wheels - edge + self.pitch).clamp(DIP, lowest);
        let least = rear + eye / (edge + self.dip - self.pitch).tan();
        self.distance = wanted.max(least.hypot(eye - self.height));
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

/// Height and front edge of all that is in the way of a look over the vehicle: the boxes of its
/// body, as tall as the model is, and the weapon on its mount.
fn outline(spec: &ShellSpec) -> impl Iterator<Item = (f32, f32)> {
    let boxes = spec.hull.iter();
    let boxes = boxes.map(|b| (b.center.y + b.half.y, b.center.z - b.half.z));
    let highest = boxes.clone().map(|(top, _)| top).fold(0.1, f32::max);
    let drawn = spec.size.y / highest;
    let mount = spec.primary_mount;
    let weapon = (mount.y + WEAPON_HEIGHT * spec.mount_scale, mount.z);
    boxes
        .map(move |(top, front)| (top * drawn, front))
        .chain([weapon])
}

/// How high an eye `back` units behind the middle has to be to see the ground [`GROUND_AHEAD`].
fn over_roof(spec: &ShellSpec, back: f32) -> f32 {
    let ground = spec.size.z * (0.5 + GROUND_AHEAD);
    outline(spec)
        .map(|(top, front)| top * (back + ground) / (ground + front))
        .fold(0.0, f32::max)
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

    /// Half of the picture's height, at one unit from the eye.
    fn half_view() -> f32 {
        (FOV.to_radians() / 2.0).tan()
    }

    /// Where the ground under wheels `rear` units behind the middle is in the picture: 0 is the
    /// middle, 1 the lower edge.
    fn wheels_at(frame: &Framing, rear: f32) -> f32 {
        let (back, eye) = frame.eye();
        ((eye / (back - rear)).atan() + frame.pitch - frame.dip).tan() / half_view()
    }

    #[test]
    fn every_shell_fills_a_good_part_of_the_screen() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let frame = Framing::of(spec, false, Taste::default());
            let (back, eye) = frame.eye();
            let to_bumper = back - spec.size.z / 2.0;
            assert!(
                to_bumper > 5.5,
                "{}: {to_bumper} from the bumper",
                spec.name
            );
            // Share of the screen height that the back of the vehicle takes.
            let share = spec.size.y / (2.0 * half_view() * to_bumper);
            println!(
                "{:11} distance {:4.1} eye {:4.1} pitch {:.3} lift {:.3} dip {:.3}, {:2.0} % of the height",
                spec.name,
                frame.distance,
                eye,
                frame.pitch,
                frame.lift,
                frame.dip,
                share * 100.0
            );
            assert!((0.2..0.5).contains(&share), "{}: {share}", spec.name);
            // The eye stays well under the bed (26 units).
            assert!((5.0..15.0).contains(&eye), "{}: eye at {eye}", spec.name);
            // It stands on the ground, and the picture shows it.
            let line = wheels_at(&frame, rear_wheels(spec));
            assert!(line < GROUND_LINE + 0.01, "{}: wheels at {line}", spec.name);
            // Nothing on the roof reaches up to the pivot.
            assert!(frame.height > spec.primary_mount.y + 0.9 * spec.mount_scale);
        }
    }

    #[test]
    fn the_ground_ahead_of_every_car_is_in_sight() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let frame = Framing::of(spec, false, Taste::default());
            let (back, eye) = frame.eye();
            // Past every edge of the car the eye sees the ground from here on, ahead of the nose.
            let hidden = outline(spec)
                .map(|(top, front)| (back - front) * eye / (eye - top) - back)
                .fold(0.0, f32::max)
                - spec.size.z / 2.0;
            let lengths = hidden / spec.size.z;
            // The aim line comes down further on, and is above the middle of the picture.
            let floor = eye / (-frame.pitch).tan() - back;
            let crosshair = frame.dip.tan() / half_view();
            let horizon = (frame.dip - frame.pitch).tan() / half_view();
            println!(
                "{:11} sees the ground {hidden:4.1} ahead ({lengths:.2} lengths), aims {floor:3.0} ahead, \
                 crosshair {crosshair:.2} up, horizon {horizon:.2} up",
                spec.name
            );
            assert!(lengths < 1.7, "{}: {lengths} lengths hidden", spec.name);
            assert!((70.0..100.0).contains(&floor), "{}: {floor}", spec.name);
            assert!((0.2..0.4).contains(&crosshair), "{}", spec.name);
            assert!(horizon < 0.75, "{}: no room over the horizon", spec.name);
        }
    }

    #[test]
    fn a_trailer_is_in_the_picture_but_the_truck_stays_big() {
        for shell in [Shell::Longhaul, Shell::Slabside] {
            let spec = shell.spec();
            let alone = Framing::of(spec, false, Taste::default());
            let towing = Framing::of(spec, true, Taste::default());
            println!(
                "{:11} {:4.1} to {:4.1}",
                spec.name, alone.distance, towing.distance
            );
            assert!(towing.distance > alone.distance + 1.0);
            assert!(towing.distance < alone.distance * 1.3);
            let line = wheels_at(&towing, spec.size.z / 2.0 + TRAILER_AXLE);
            assert!(line < GROUND_LINE + 0.01, "{}: axle at {line}", spec.name);
        }
    }

    #[test]
    fn the_player_may_sit_lower_higher_nearer_or_further_back() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let at = |height, distance| Framing::of(spec, false, Taste { height, distance });
            let usual = at(1.0, 1.0);
            let eye = |frame: Framing| frame.eye().1;
            assert!(eye(at(0.5, 1.0)) < eye(usual) - 0.5, "{}", spec.name);
            assert!(eye(at(1.6, 1.0)) > eye(usual) + 0.5, "{}", spec.name);
            assert!(at(1.0, 1.5).distance > usual.distance * 1.45);
            assert!(at(1.0, 0.7).distance < usual.distance * 1.01);
            // Whatever they pick, the wheels stay in the picture.
            for (height, distance) in [(0.5, 0.7), (0.5, 1.5), (1.6, 0.7), (1.6, 1.5)] {
                let line = wheels_at(&at(height, distance), rear_wheels(spec));
                assert!(line < 1.0, "{} {height} {distance}: {line}", spec.name);
            }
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
        assert!(ultra > hd + 30.0 && ultra < 118.0, "{ultra}");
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
        let frame = Framing::of(Shell::Brickhouse.spec(), false, Taste::default());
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
