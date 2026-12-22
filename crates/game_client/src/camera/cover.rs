//! Keeps the car in sight when something low stands between it and the lens.
//!
//! The arm looks along one line, to its pivot over the roof. That line can be free while the side of
//! a ramp hides everything below it. So the camera also looks for some points on the car. One or two
//! of them may disappear behind a post. When more are gone, the camera moves in, along its own line
//! of sight, until it is in front of whatever hides them: the crosshair stays where it is.

use super::boom::Surroundings;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Share of the points that has to be visible.
const ENOUGH: f32 = 0.6;
/// The camera does not move in to less than this share of the distance. What stands that close to
/// the car hides it from everywhere, and a picture full of rear window is no better.
const CLOSEST: f32 = 0.3;
/// Air between the lens and what it has moved in front of.
const AIR: f32 = 1.0;
/// Behind the first thing in the way there may be another one.
const ROUNDS: usize = 3;

/// Points to look for, as shares of half the width, the height and half the length: the corners
/// over the wheels, and the roof.
const LANDMARKS: [Vec3; 6] = [
    Vec3::new(-0.75, 0.25, -0.75),
    Vec3::new(0.75, 0.25, -0.75),
    Vec3::new(-0.75, 0.25, 0.75),
    Vec3::new(0.75, 0.25, 0.75),
    Vec3::new(0.0, 0.8, -0.4),
    Vec3::new(0.0, 0.8, 0.4),
];

/// The points that the picture of a car has to show.
pub fn landmarks(spec: &ShellSpec, position: Vec3, rotation: Quat) -> [Vec3; 6] {
    let size = spec.size * Vec3::new(0.5, 1.0, 0.5);
    LANDMARKS.map(|share| position + rotation * (share * size))
}

/// The longest arm, at most `wanted`, from whose end enough of the points can be seen. The arm goes
/// from `pivot` along `back`, which has unit length.
pub fn in_sight(world: Surroundings, points: &[Vec3], pivot: Vec3, back: Vec3, wanted: f32) -> f32 {
    let mut arms: Vec<f32> = points
        .iter()
        .map(|point| in_front(world, *point, pivot, back, wanted))
        .collect();
    arms.sort_by(|a, b| b.total_cmp(a));
    let needed = (points.len() as f32 * ENOUGH).ceil() as usize;
    let last = arms.get(needed.saturating_sub(1));
    last.copied().unwrap_or(wanted)
}

/// The longest arm with a free view of one point.
fn in_front(world: Surroundings, point: Vec3, pivot: Vec3, back: Vec3, wanted: f32) -> f32 {
    let mut length = wanted;
    for _ in 0..ROUNDS {
        let Some(hit) = world.first_between(point, pivot + back * length) else {
            break;
        };
        length = (hit - pivot).dot(back) - AIR;
        if length < wanted * CLOSEST {
            return wanted;
        }
    }
    length
}

#[cfg(test)]
mod tests {
    use super::super::boom::tests::world;
    use super::*;
    use avian3d::prelude::SpatialQuery;
    use bevy::ecs::system::RunSystemOnce;

    const ARM: f32 = 13.0;

    fn look(boxes: &[(Vec3, Vec3)]) -> f32 {
        let mut app = world(boxes);
        app.world_mut()
            .run_system_once(|space: SpatialQuery| {
                let spec = Shell::Brickhouse.spec();
                let points = landmarks(spec, Vec3::ZERO, Quat::IDENTITY);
                let back = Vec3::new(0.0, 0.085, 1.0).normalize();
                let world = Surroundings { space: &space };
                in_sight(world, &points, Vec3::Y * 3.7, back, ARM)
            })
            .unwrap()
    }

    #[test]
    fn the_camera_moves_in_front_of_a_ramp_that_hides_the_car() {
        assert_eq!(look(&[]), ARM);
        let ramp = |z: f32| (Vec3::new(0.0, 1.8, z), Vec3::new(30.0, 3.6, 1.0));
        let length = look(&[ramp(7.5)]);
        assert!((5.5..6.5).contains(&length), "{length}");
        // Two of them, one behind the other: in front of both.
        let length = look(&[ramp(9.5), ramp(6.4)]);
        assert!((4.4..5.4).contains(&length), "{length}");
        // Close to the lens it hides no more than the wheels, below the edge of the picture.
        assert_eq!(look(&[ramp(11.0)]), ARM);
    }

    #[test]
    fn posts_and_things_right_at_the_bumper_change_nothing() {
        let post = (Vec3::new(0.9, 10.0, 8.0), Vec3::new(1.0, 20.0, 1.0));
        assert_eq!(look(&[post]), ARM);
        let kerb = (Vec3::new(0.0, 1.5, 4.6), Vec3::new(30.0, 3.0, 1.0));
        assert_eq!(look(&[kerb]), ARM);
    }
}
