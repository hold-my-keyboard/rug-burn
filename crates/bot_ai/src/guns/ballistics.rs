//! Where to point the main weapon so that the shot and the target meet. How things fly is combat's
//! business ([`core_sim::combat::aim`]); this is what a driver has to make of it.

use bevy::prelude::*;
use core_sim::combat::SHELL_GRAVITY;
use core_sim::combat::aim::{lead_point, lead_throw, muzzle_speed, solve_throw};
use core_sim::prelude::*;

/// Saw blades ride along the ground, but nothing carries them up to a target that stands this much
/// higher than the muzzle.
const HIGHER: f32 = 1.5;
/// A share of the sideways error: people miss to the side more than up and down.
const HEIGHT_ERROR: f32 = 0.45;

/// What a shot is meant for: a car as the shooter knows it.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    /// On the ground under the car.
    pub feet: Vec3,
    /// Middle of the body.
    pub middle: Vec3,
    /// How the shooter thinks it moves.
    pub velocity: Vec3,
}

/// An aim that works.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Solution {
    /// World position the barrel has to point at.
    pub point: Vec3,
    /// Where the shot and the target meet.
    pub meeting: Vec3,
    /// Seconds until the shot arrives.
    pub time: f32,
    /// How much of the sideways aim error also shows in height.
    pub height_error: f32,
}

/// Works out the aim, or nothing if the target is out of reach.
pub fn solve(weapon: PrimaryWeapon, shell: Shell, from: Vec3, mark: Mark) -> Option<Solution> {
    let speed = muzzle_speed(weapon, shell);
    match (weapon, speed) {
        (PrimaryWeapon::Mortar, Some(speed)) => {
            // The gun throws the shell to whatever its line of sight meets. Aimed at the roof of a
            // moving car that is a place far behind it, so one aims at the ground it drives on.
            let above = mark.feet.y > from.y + 1.0;
            let spot = if above { mark.middle } else { mark.feet };
            let (point, _) = lead_throw(from, speed, SHELL_GRAVITY, spot, mark.velocity)?;
            let time = solve_throw(from, point, speed, SHELL_GRAVITY)?.flat.1;
            // Looking along the ground, a hair's breadth up or down is a lot of ground.
            let slant = (from.y - point.y).abs() / from.distance(point).max(1.0);
            Some(Solution {
                point,
                meeting: point,
                time,
                height_error: (slant * 1.6).clamp(0.05, HEIGHT_ERROR),
            })
        }
        (_, Some(speed)) => {
            let meeting = lead_point(from, speed, mark.middle, mark.velocity);
            let mut solution = Solution {
                point: meeting,
                meeting,
                time: meeting.distance(from) / speed,
                height_error: HEIGHT_ERROR,
            };
            if meeting.y > from.y + HIGHER {
                let throw = solve_throw(from, meeting, speed, SHELL_GRAVITY)?;
                solution.point = from + throw.flat.0 * meeting.distance(from);
                solution.time = throw.flat.1;
            }
            Some(solution)
        }
        _ => Some(Solution {
            point: mark.middle,
            meeting: mark.middle,
            time: 0.0,
            height_error: HEIGHT_ERROR,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::combat::SAW_SPEED;

    fn mark(feet: Vec3, velocity: Vec3) -> Mark {
        Mark {
            feet,
            middle: feet + Vec3::Y * 1.4,
            velocity,
        }
    }

    #[test]
    fn shells_meet_moving_targets_at_their_wheels() {
        let from = Vec3::new(0.0, 3.0, 0.0);
        let mut rng = SimRng::seeded(9);
        for _ in 0..200 {
            let feet = Vec3::new(rng.range(-90.0, 90.0), 0.0, rng.range(-90.0, 90.0));
            let velocity = Vec3::new(rng.range(-28.0, 28.0), 0.0, rng.range(-28.0, 28.0));
            if feet.length() < 20.0 {
                continue;
            }
            for shell in [Shell::BigGulch, Shell::Bulwark] {
                let shot = solve(PrimaryWeapon::Mortar, shell, from, mark(feet, velocity)).unwrap();
                let there = feet + velocity * shot.time;
                assert!(there.distance(shot.point) < 2.5, "{shell:?} at {feet}");
                assert!(shot.point.y.abs() < 0.01, "not on the ground");
            }
        }
    }

    #[test]
    fn a_blade_for_a_shelf_is_thrown_upwards() {
        let from = Vec3::new(0.0, 3.0, 0.0);
        let shelf = mark(Vec3::new(60.0, 20.0, 0.0), Vec3::ZERO);
        let shot = solve(PrimaryWeapon::SawLauncher, Shell::Dustmite, from, shelf).unwrap();
        // Fly it.
        let mut velocity = (shot.point - from).normalize() * SAW_SPEED;
        let mut at = from;
        let mut closest = f32::INFINITY;
        for _ in 0..240 {
            velocity.y -= SHELL_GRAVITY / 240.0;
            at += velocity / 240.0;
            closest = closest.min(at.distance(shelf.middle));
        }
        assert!(closest < 1.0, "missed by {closest}");
        // On the level the blade simply goes ahead.
        let level = mark(Vec3::new(60.0, 0.0, 0.0), Vec3::ZERO);
        let shot = solve(PrimaryWeapon::SawLauncher, Shell::Dustmite, from, level).unwrap();
        assert_eq!(shot.point, shot.meeting);
    }

    #[test]
    fn out_of_reach_is_said_so() {
        let far = mark(Vec3::new(900.0, 0.0, 0.0), Vec3::ZERO);
        let from = Vec3::Y * 3.0;
        assert!(solve(PrimaryWeapon::Mortar, Shell::Dustmite, from, far).is_none());
        assert!(solve(PrimaryWeapon::RailZapper, Shell::Dustmite, from, far).is_some());
    }

    #[test]
    fn a_grazing_line_leaves_no_room_for_errors_in_height() {
        let from = Vec3::Y * 3.0;
        let near = mark(Vec3::new(15.0, 0.0, 0.0), Vec3::ZERO);
        let far = mark(Vec3::new(120.0, 0.0, 0.0), Vec3::ZERO);
        let error = |mark| {
            solve(PrimaryWeapon::Mortar, Shell::Thimble, from, mark)
                .unwrap()
                .height_error
        };
        assert!(error(far) < error(near) * 0.4);
    }
}
