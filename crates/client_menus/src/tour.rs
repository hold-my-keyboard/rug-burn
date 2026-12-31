//! The title screen: all twelve cars stand around the room, and the camera visits them in time with the title song.
//!
//! The song has 96 bars and twelve parts, and some are named after places: under the bed, on top of the dresser. Every
//! [`Shot`] begins on a bar line, so the picture changes when the music does. Without that song (the music is off, or
//! somebody has a recording of their own) a clock of the same length keeps the time.

use super::stage::{PILE, Pose};
use bevy::prelude::*;
use client_cars::vehicles::Headlights;
use core_sim::prelude::*;

const BARS: f32 = client_base::music::TITLE_BARS;
/// Seconds of a bar: 96 beats a minute.
pub const BAR: f32 = 2.5;
/// Seconds in which the picture goes dark before a cut and comes back after it.
const CLOSE: f32 = 0.45;
pub const OPEN: f32 = 0.7;

/// Where a car waits. `at` is near the ground, [`stand_on`] finds it.
pub struct Stop {
    pub shell: Shell,
    pub at: Vec3,
    /// In degrees, 0 looks north and 90 west.
    pub heading: f32,
}

const fn stop(shell: Shell, x: f32, y: f32, z: f32, heading: f32) -> Stop {
    Stop {
        shell,
        at: Vec3::new(x, y, z),
        heading,
    }
}

/// The place of the player's own car, whatever it is. The car that would stand here then takes the place of its double.
pub const OWN: usize = 0;
const LANE: usize = 1;
const MAT: usize = 2;
const CLOSET: usize = 3;
const DRAWERS: usize = 4;
const QUILT: usize = 5;
const SHELF: usize = 6;
const DUST: usize = 7;
const DEEP: usize = 8;
const DESK: usize = 9;
const DRESSER: usize = 10;
const EDGE: usize = 11;

pub const STOPS: [Stop; Shell::ALL.len()] = [
    stop(Shell::Brickhouse, 9.0, 0.0, -66.0, -9.0),
    stop(Shell::Nightshift, -110.0, 0.0, 82.0, 200.0),
    stop(Shell::Zipline, 10.0, 0.0, 150.0, 40.0),
    stop(Shell::Forkful, 75.0, 0.0, 226.0, 177.0),
    stop(Shell::Slabside, 140.0, 0.0, -90.0, 160.0),
    stop(Shell::Ridgeback, -183.0, 50.3, 22.0, -60.0),
    stop(Shell::Skiff, -46.0, 75.0, -187.0, -110.0),
    stop(Shell::Dustmite, -176.0, 0.0, -22.0, 25.0),
    stop(Shell::Thimble, -190.0, 0.0, -56.0, 200.0),
    stop(Shell::Longhaul, 74.0, 75.0, -160.0, 80.0),
    stop(Shell::Bulwark, 214.0, 84.0, 12.0, 60.0),
    stop(Shell::BigGulch, 212.0, 84.0, -36.0, 110.0),
];

/// What the camera moves around.
#[derive(Clone, Copy, Debug, PartialEq)]
enum About {
    Car(usize),
    /// A point of the room, for a look at all of it.
    Room(Vec3),
}

/// A slow move of the camera on a circle: every pair is its beginning and its end.
struct Shot {
    /// The bar on which it begins. It ends where the next one begins.
    from: f32,
    about: About,
    /// Degrees around the car, 0 is in front of it and 90 at its left side. In the room 0 is south.
    angle: [f32; 2],
    distance: [f32; 2],
    height: [f32; 2],
    fov: f32,
    /// The picture goes dark before it. Otherwise it goes on from where the last one ends.
    cut: bool,
}

const fn shot(
    from: f32,
    about: About,
    angle: [f32; 2],
    distance: [f32; 2],
    height: [f32; 2],
) -> Shot {
    Shot {
        from,
        about,
        angle,
        distance,
        height,
        fov: 32.0,
        cut: true,
    }
}

const fn wide(shot: Shot, fov: f32) -> Shot {
    Shot { fov, ..shot }
}

const MIDDLE: Vec3 = Vec3::new(10.0, 14.0, 0.0);

const SHOTS: [Shot; 17] = [
    // Lights Out. It goes on from the end of the last one.
    Shot {
        cut: false,
        ..shot(0.0, About::Car(OWN), [40.0, 4.0], [27.0, 25.0], [5.2, 4.0])
    },
    // Prowl.
    shot(
        8.0,
        About::Car(LANE),
        [-40.0, -14.0],
        [24.0, 21.0],
        [3.0, 2.4],
    ),
    shot(
        12.0,
        About::Car(MAT),
        [38.0, 14.0],
        [22.0, 20.0],
        [2.6, 4.0],
    ),
    shot(
        16.0,
        About::Car(CLOSET),
        [-32.0, 14.0],
        [26.0, 24.0],
        [3.0, 4.0],
    ),
    shot(
        20.0,
        About::Car(DRAWERS),
        [40.0, 18.0],
        [30.0, 27.0],
        [2.4, 3.4],
    ),
    // Open Floor.
    wide(
        shot(
            24.0,
            About::Room(MIDDLE),
            [30.0, 62.0],
            [150.0, 125.0],
            [105.0, 80.0],
        ),
        50.0,
    ),
    shot(
        32.0,
        About::Car(QUILT),
        [52.0, 22.0],
        [27.0, 24.0],
        [6.0, 8.0],
    ),
    shot(
        36.0,
        About::Car(SHELF),
        [30.0, 5.0],
        [24.0, 22.0],
        [3.0, 5.0],
    ),
    // Under the Bed.
    shot(
        40.0,
        About::Car(DUST),
        [52.0, 26.0],
        [22.0, 18.0],
        [3.0, 2.4],
    ),
    shot(
        48.0,
        About::Car(DEEP),
        [-52.0, -26.0],
        [25.0, 20.0],
        [3.4, 2.4],
    ),
    // Return.
    shot(
        56.0,
        About::Car(OWN),
        [-2.0, 26.0],
        [23.0, 25.0],
        [2.4, 4.4],
    ),
    shot(
        64.0,
        About::Car(DESK),
        [-28.0, -6.0],
        [32.0, 29.0],
        [6.0, 4.0],
    ),
    shot(
        68.0,
        About::Car(DESK),
        [30.0, 50.0],
        [27.0, 30.0],
        [2.6, 5.0],
    ),
    // Dresser Top.
    shot(
        72.0,
        About::Car(DRESSER),
        [-28.0, 6.0],
        [28.0, 25.0],
        [3.0, 5.0],
    ),
    shot(
        80.0,
        About::Car(EDGE),
        [35.0, 12.0],
        [25.0, 27.0],
        [2.8, 5.0],
    ),
    wide(
        shot(
            84.0,
            About::Room(MIDDLE),
            [80.0, 96.0],
            [150.0, 190.0],
            [96.0, 130.0],
        ),
        50.0,
    ),
    // Embers: back to the player's car, and on into the first bar.
    shot(
        88.0,
        About::Car(OWN),
        [62.0, 40.0],
        [40.0, 27.0],
        [12.0, 5.2],
    ),
];

/// What the tour shows at some moment of the song.
pub struct Look {
    /// Which shot it is.
    pub shot: usize,
    /// The car it is about.
    pub car: Option<usize>,
    /// How dark the picture is, 0..1.
    pub shade: f32,
    pub pose: Pose,
}

/// The tour at a bar of the song, counted from 0. `cars` are the places of [`STOPS`] on the ground.
pub fn look(bar: f32, cars: &[Transform]) -> Look {
    let bar = bar.rem_euclid(BARS);
    let shot = SHOTS.iter().rposition(|s| s.from <= bar).unwrap_or(0);
    let now = &SHOTS[shot];
    let (until, cut_after) = SHOTS
        .get(shot + 1)
        .map_or((BARS, SHOTS[0].cut), |next| (next.from, next.cut));
    let (age, left) = ((bar - now.from) * BAR, (until - bar) * BAR);
    let along = (bar - now.from) / (until - now.from);
    let opening = if now.cut { 1.0 - age / OPEN } else { 0.0 };
    let closing = if cut_after { 1.0 - left / CLOSE } else { 0.0 };
    let shade = opening.max(closing).clamp(0.0, 1.0);
    let car = match now.about {
        About::Car(car) => Some(car),
        About::Room(_) => None,
    };
    Look {
        shot,
        car,
        shade: shade * shade * (3.0 - 2.0 * shade),
        pose: now.pose(along, cars),
    }
}

impl Shot {
    fn pose(&self, along: f32, cars: &[Transform]) -> Pose {
        let at = |pair: [f32; 2]| pair[0].lerp(pair[1], along);
        let angle = at(self.angle).to_radians();
        let (target, turn) = match self.about {
            About::Car(car) => {
                let place = cars.get(car).copied().unwrap_or_default();
                let ahead = place.forward();
                (place.translation + Vec3::Y * 2.6, ahead.x.atan2(ahead.z))
            }
            About::Room(point) => (point, 0.0),
        };
        let (side, front) = (turn + angle).sin_cos();
        let distance = at(self.distance);
        let far = matches!(self.about, About::Room(_));
        Pose {
            eye: target + Vec3::new(side * distance, at(self.height), front * distance),
            target,
            fov: self.fov,
            aside: if far { 0.2 } else { 0.36 },
            range: if far { 140.0 } else { 7.0 },
            blur: if far { 0.25 } else { 0.8 },
        }
    }
}

/// Puts a car on the ground: `ground` gives the height below a point, and whether there is a pile that swallows wheels.
/// On a hill of the quilt the car leans with it.
pub fn stand_on(stop: &Stop, ground: impl Fn(Vec3) -> Option<(f32, bool)>) -> Transform {
    /// Where the wheels are, from the middle.
    const AHEAD: f32 = 2.8;
    const ASIDE: f32 = 1.7;
    let turn = Quat::from_rotation_y(stop.heading.to_radians());
    let wheel = |x: f32, z: f32| {
        let at = stop.at + turn * Vec3::new(x * ASIDE, 0.0, z * AHEAD);
        ground(at).map_or(at, |(height, pile)| {
            at.with_y(height + if pile { PILE } else { 0.0 })
        })
    };
    let [front_left, front_right, rear_left, rear_right] = [
        wheel(-1.0, -1.0),
        wheel(1.0, -1.0),
        wheel(-1.0, 1.0),
        wheel(1.0, 1.0),
    ];
    let ahead = front_left + front_right - rear_left - rear_right;
    let right = front_right + rear_right - front_left - rear_left;
    let middle = (front_left + front_right + rear_left + rear_right) / 4.0;
    Transform::from_translation(middle).looking_to(ahead, right.cross(ahead))
}

/// The shot after which the first one follows without a cut.
pub const LAST: usize = SHOTS.len() - 1;

/// `GAME_TOUR="bar"` or `"bar,speed"` (environment variable, developer builds): the tour begins at this bar and runs so
/// many times faster than the song. `GAME_TOUR="0,8"` shows all of it in half a minute.
#[cfg(feature = "dev")]
pub fn rehearsal() -> Option<(f32, f32)> {
    let text = std::env::var("GAME_TOUR").ok()?;
    let mut numbers = text.split(',').map(|n| n.trim().parse::<f32>());
    let bar = numbers.next()?.ok()?;
    Some((bar, numbers.next().and_then(Result::ok).unwrap_or(1.0)))
}

#[cfg(not(feature = "dev"))]
pub fn rehearsal() -> Option<(f32, f32)> {
    None
}

/// The cars in the dark have their lights on. They stand face to face, so that each of them shows the other.
pub fn headlights(car: usize) -> Headlights {
    match car {
        DUST | DEEP => Headlights::On,
        _ => Headlights::Auto,
    }
}

/// The cars of the tour, the player's own first.
pub fn cars(own: &Loadout) -> Vec<Loadout> {
    STOPS
        .iter()
        .enumerate()
        .map(|(i, stop)| match i {
            OWN => own.clone(),
            _ if stop.shell == own.shell => Loadout::stock(STOPS[OWN].shell),
            _ => Loadout::stock(stop.shell),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use arena_bedroom::level::{Level, world::StaticWorld};
    use asset_gen::prelude::{Detail, Solid};
    use avian3d::prelude::*;

    /// Room for the largest car, and what the wheels may touch below it.
    const CAR: Vec3 = Vec3::new(5.4, 5.0, 11.0);
    const OFF_THE_GROUND: f32 = 0.9;

    fn room() -> (StaticWorld, Vec<Transform>) {
        let level = Level::build(Detail::SolidsOnly);
        let mut solids = level.piece.solids;
        // The toys lie about just as they do when a match begins.
        for prop in &level.props {
            for solid in &level.toys[prop.toy].toy.piece.solids {
                solids.push(Solid {
                    transform: prop.home * solid.transform,
                    ..solid.clone()
                });
            }
        }
        let world = StaticWorld::new(&solids);
        let ground = |at: Vec3| {
            let (height, kind) = world.ground(at.x, at.z, at.y + 6.0)?;
            Some((height, kind == GroundSurface::Carpet))
        };
        let cars = STOPS.iter().map(|s| stand_on(s, ground)).collect();
        (world, cars)
    }

    #[test]
    fn every_car_is_there_once_whoever_plays() {
        for own in Shell::ALL {
            let mut shells: Vec<_> = cars(&Loadout::stock(own)).iter().map(|c| c.shell).collect();
            assert_eq!(shells[OWN], own);
            shells.sort();
            assert_eq!(shells, Shell::ALL);
        }
    }

    #[test]
    fn every_car_is_visited() {
        for car in 0..STOPS.len() {
            assert!(SHOTS.iter().any(|s| s.about == About::Car(car)), "{car}");
        }
    }

    #[test]
    fn shots_begin_on_phrases_and_the_last_one_leads_into_the_first() {
        assert!(SHOTS.windows(2).all(|s| s[0].from < s[1].from));
        assert!(SHOTS.iter().all(|s| s.from % 4.0 == 0.0 && s.from < BARS));
        let (_, cars) = room();
        let (last, first) = (look(BARS - 1e-3, &cars), look(0.0, &cars));
        assert!(last.pose.eye.distance(first.pose.eye) < 0.1);
        assert!(last.shade == 0.0 && first.shade == 0.0);
        assert!(look(7.999, &cars).shade > 0.9 && look(8.0, &cars).shade == 1.0);
        assert_eq!(look(10.0, &cars).shade, 0.0);
    }

    #[test]
    fn cars_stand_free_and_level_enough() {
        let (world, cars) = room();
        let mut wrong = Vec::new();
        for (stop, place) in STOPS.iter().zip(&cars) {
            let high = CAR.y - OFF_THE_GROUND;
            let body = Collider::cuboid(CAR.x, high, CAR.z);
            let middle = place.translation + place.up() * (OFF_THE_GROUND + high / 2.0);
            if world.touches(&body, place.with_translation(middle)) {
                wrong.push(format!(
                    "{:?} stands in something at {}",
                    stop.shell, place.translation
                ));
            }
            if (place.translation.y - stop.at.y).abs() > 3.0 || place.up().y < 0.93 {
                wrong.push(format!(
                    "{:?} is not where it belongs: {place:?}",
                    stop.shell
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn nothing_stands_between_the_camera_and_the_cars() {
        let (world, cars) = room();
        let lens = Collider::sphere(1.2);
        let mut wrong = Vec::new();
        for (i, shot) in SHOTS.iter().enumerate() {
            for step in 0..=8 {
                let pose = shot.pose(step as f32 / 8.0, &cars);
                if world.touches(&lens, Transform::from_translation(pose.eye)) {
                    wrong.push(format!(
                        "shot {i} at {step}/8: the camera is in something, {}",
                        pose.eye
                    ));
                }
                let way = pose.target - pose.eye;
                if matches!(shot.about, About::Car(_))
                    && world.cast(pose.eye, way, way.length()).is_some()
                {
                    wrong.push(format!(
                        "shot {i} at {step}/8: something hides the car, from {}",
                        pose.eye
                    ));
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    #[ignore = "prints what is free to see around every car, for whoever looks for a new shot"]
    fn views() {
        let (world, cars) = room();
        let lens = Collider::sphere(1.2);
        for (stop, place) in STOPS.iter().zip(&cars) {
            println!(
                "{:?} at {:.1} leans {:.2}",
                stop.shell,
                place.translation,
                place.up().y
            );
            let turn = place.forward().x.atan2(place.forward().z);
            let target = place.translation + Vec3::Y * 2.6;
            for height in [2.6, 5.0, 9.0] {
                let far = |angle: i32| {
                    let (x, z) = (turn + (angle as f32).to_radians()).sin_cos();
                    let free = |d: &i32| {
                        let eye = target + Vec3::new(x * *d as f32, height, z * *d as f32);
                        let way = target - eye;
                        !world.touches(&lens, Transform::from_translation(eye))
                            && world.cast(eye, way, way.length()).is_none()
                    };
                    (12..=48).step_by(3).take_while(free).last().unwrap_or(0)
                };
                let row: Vec<String> = (-180..180)
                    .step_by(15)
                    .map(|a| format!("{:3}", far(a)))
                    .collect();
                println!("  {height:3} up: {}", row.join(""));
            }
        }
    }
}
