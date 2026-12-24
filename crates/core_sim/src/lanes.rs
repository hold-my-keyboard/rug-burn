//! Help with getting onto a track and staying in the middle of it.
//!
//! A track is three cars wide and a key is down or up. So the steering of a person is pulled a little
//! toward the middle of the lane they are on, or about to drive onto. It is a hand on the wheel, not a rail:
//! it lets go of anybody who holds a key against it, and it never touches a bot.

use bevy::prelude::*;

/// The middle of a track, a ramp or a bridge, on the surface that carries the wheels.
#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub name: &'static str,
    /// In driving order, a few units apart.
    pub points: Vec<Vec3>,
    /// Half of what is free between the edges.
    pub half: f32,
}

/// Where a car is and where it is going.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Going {
    /// The middle of the car, at the height of its wheels.
    pub at: Vec3,
    /// Along the nose.
    pub forward: Vec3,
    pub velocity: Vec3,
}

/// Slower than this, units/s, nobody needs help.
const LEAST_SPEED: f32 = 3.0;
/// A car this far above or below the middle of a lane is not on it. Banked curves are half of that.
const LEVEL: f32 = 4.0;
/// How far off the edge still counts as on the lane.
const BRIM: f32 = 1.5;
/// Angle between the way the car goes and the way the lane goes, radians: up to the first one the driver
/// clearly means the lane, from the second one on clearly not.
const MEANT: [f32; 2] = [0.45, 0.85];
/// How far before its end a lane is felt: fully, and at all.
const APPROACH: [f32; 2] = [26.0, 52.0];
/// The same angles for a car that is not there yet, between its way or its place and the lane.
const AIMED: [f32; 2] = [0.28, 0.52];
/// Looks this many seconds ahead along the lane, and at least this far.
const AHEAD: f32 = 0.45;
const AHEAD_LEAST: f32 = 8.0;
/// Stick per radian the nose is off, and the most of it.
const GAIN: f32 = 2.2;
const MOST: f32 = 0.6;
/// How fast the pull comes and goes, 1/s.
const EASE: f32 = 4.0;
/// Seconds of steering against it after which the pull gives way, and is gone.
const GIVE_WAY: [f32; 2] = [0.12, 0.45];
/// Less stick than this is none.
const IDLE: f32 = 0.08;
/// How sure the help can be about a lane that a car is not on yet.
const NOT_YET: f32 = 0.85;
/// Where lanes part, the one that goes where the driver steers wins, and straight on without a key: a lane
/// loses this much weight per unit of stick between what it wants and what the driver does.
const OTHER_WAY: f32 = 0.25;

fn fade(x: f32, [from, to]: [f32; 2]) -> f32 {
    ((x - from) / (to - from)).clamp(0.0, 1.0)
}

/// How far `to` lies to the right of `from`, seen from above, in radians.
fn right_of(from: Vec3, to: Vec3) -> f32 {
    let (a, b) = (from.xz(), to.xz());
    a.perp_dot(b).atan2(a.dot(b))
}

/// What one lane wants from a car.
#[derive(Clone, Copy, Debug)]
struct Pull {
    /// How sure it is that the driver wants this lane, 0..1.
    weight: f32,
    /// How far the nose should turn to the right, radians.
    error: f32,
}

impl Pull {
    fn score(&self, stick: f32) -> f32 {
        self.weight - OTHER_WAY * ((self.error * GAIN).clamp(-1.0, 1.0) - stick).abs()
    }
}

impl Lane {
    /// The point of the lane next to `at`: the index of its stretch, the share of that, and the point.
    fn nearest(&self, at: Vec3) -> Option<(usize, f32, Vec3)> {
        let mut best = None;
        let mut least = f32::MAX;
        for (i, pair) in self.points.windows(2).enumerate() {
            let along = pair[1] - pair[0];
            let share = (at - pair[0]).dot(along) / along.length_squared().max(1e-6);
            let point = pair[0] + along * share.clamp(0.0, 1.0);
            let far = point.distance_squared(at);
            if far < least {
                least = far;
                best = Some((i, share, point));
            }
        }
        best
    }

    /// The point this much further along, from the stretch `i` on. `way` is 1 or -1. Beyond the ends the lane
    /// goes straight on.
    fn further(&self, mut i: usize, from: Vec3, way: f32, mut distance: f32) -> Vec3 {
        let mut at = from;
        loop {
            let next = if way > 0.0 {
                self.points[i + 1]
            } else {
                self.points[i]
            };
            let step = next - at;
            let length = step.length();
            if length >= distance {
                return at + step / length.max(1e-6) * distance;
            }
            distance -= length;
            at = next;
            let last = if way > 0.0 {
                i + 2 >= self.points.len()
            } else {
                i == 0
            };
            if last {
                let along = (self.points[i + 1] - self.points[i]).normalize_or_zero() * way;
                return at + along * distance;
            }
            i = if way > 0.0 { i + 1 } else { i - 1 };
        }
    }

    fn pull(&self, now: &Going) -> Option<Pull> {
        let speed = now.velocity.with_y(0.0).length();
        let (i, share, point) = self.nearest(now.at)?;
        let along = (self.points[i + 1] - self.points[i]).with_y(0.0);
        let way = if along.dot(now.velocity) < 0.0 {
            -1.0
        } else {
            1.0
        };
        let along = along.normalize_or_zero() * way;
        let off = now.at - point;
        if off.y.abs() > LEVEL || along == Vec3::ZERO {
            return None;
        }
        let across = along.cross(Vec3::Y);
        let aside = off.dot(across);
        let turned = right_of(along, now.velocity).abs();
        // How far it is to the end where this car would get on, 0 for one that is on the lane.
        let before = (-off.dot(along)).max(0.0);
        let last = self.points.len() - 2;
        let outside = if way > 0.0 {
            i == 0 && share < 0.0
        } else {
            i == last && share > 1.0
        };
        let gone = if way > 0.0 {
            i == last && share > 1.0
        } else {
            i == 0 && share < 0.0
        };
        if gone {
            return None;
        }
        let look = (speed * AHEAD).max(AHEAD_LEAST);
        let (weight, target) = if outside && before > 0.5 {
            let place = (aside.abs() - self.half * 0.5).max(0.0).atan2(before);
            let weight = NOT_YET
                * (1.0 - fade(before, APPROACH))
                * (1.0 - fade(turned, AIMED))
                * (1.0 - fade(place, AIMED));
            // It has to be in the middle when it arrives, not some time later.
            let look = look.min((before * 0.7).max(AHEAD_LEAST));
            let on_line = now.at - across * aside;
            (weight, on_line + along * look)
        } else {
            let on_it = 1.0 - fade(aside.abs() - self.half, [0.0, BRIM]);
            let weight = on_it * (1.0 - fade(turned, MEANT));
            (weight, self.further(i, point, way, look))
        };
        (weight > 0.0).then(|| Pull {
            weight,
            error: right_of(now.forward, target - now.at),
        })
    }
}

/// The hand on the wheel of one driver.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LaneHelp {
    /// Seconds this driver has been steering against it.
    against: f32,
    pull: f32,
}

impl LaneHelp {
    /// The stick a car should get when its driver holds `stick`, both positive to the right. `strength` 1 is
    /// the usual help and 0 none.
    pub fn steer(
        &mut self,
        lanes: &[Lane],
        now: &Going,
        stick: f32,
        strength: f32,
        seconds: f32,
    ) -> f32 {
        let forward = now.velocity.dot(now.forward);
        let wanted = if forward > LEAST_SPEED && strength > 0.0 {
            lanes
                .iter()
                .filter_map(|lane| lane.pull(now))
                .max_by(|a, b| a.score(stick).total_cmp(&b.score(stick)))
                .map_or(0.0, |pull| {
                    (pull.error * GAIN).clamp(-MOST, MOST) * pull.weight * strength
                })
        } else {
            0.0
        };
        let step = EASE * seconds;
        self.pull += (wanted - self.pull).clamp(-step, step);
        if stick.abs() < IDLE {
            self.against = (self.against - seconds * 2.0).max(0.0);
            return (stick + self.pull).clamp(-1.0, 1.0);
        }
        if stick * self.pull >= 0.0 {
            self.against = (self.against - seconds * 2.0).max(0.0);
            return (stick + self.pull).clamp(-1.0, 1.0);
        }
        self.against = (self.against + seconds).min(GIVE_WAY[1]);
        let left = self.pull * (1.0 - fade(self.against, GIVE_WAY));
        (stick + left).clamp(-1.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::TICK;

    /// Sixty units straight ahead, then a wide bend to the right.
    fn lanes() -> Vec<Lane> {
        let mut points: Vec<Vec3> = (0..=20)
            .map(|i| Vec3::new(0.0, 0.0, -3.0 * i as f32))
            .collect();
        points.extend((1..=15).map(|i| {
            let angle = i as f32 * 0.1;
            Vec3::new(40.0 * (1.0 - angle.cos()), 0.0, -60.0 - 40.0 * angle.sin())
        }));
        vec![Lane {
            name: "Test",
            points,
            half: 5.0,
        }]
    }

    fn going(at: Vec3, right: f32) -> Going {
        let forward = Quat::from_rotation_y(-right) * Vec3::NEG_Z;
        Going {
            at,
            forward,
            velocity: forward * 40.0,
        }
    }

    /// The help after half a second of the same.
    fn felt(now: Going, stick: f32) -> f32 {
        let mut help = LaneHelp::default();
        let mut out = 0.0;
        for _ in 0..30 {
            out = help.steer(&lanes(), &now, stick, 1.0, TICK);
        }
        out
    }

    #[test]
    fn it_pulls_toward_the_middle_and_round_the_bend() {
        assert!(felt(going(Vec3::new(3.0, 0.0, -20.0), 0.0), 0.0) < -0.2);
        assert!(felt(going(Vec3::new(-3.0, 0.0, -20.0), 0.0), 0.0) > 0.2);
        assert!(felt(going(Vec3::new(0.0, 0.0, -20.0), 0.0), 0.0).abs() < 0.01);
        assert!(
            felt(going(Vec3::new(0.0, 0.0, -62.0), 0.0), 0.0) > 0.3,
            "the bend"
        );
        // The other way round everything is mirrored.
        assert!(felt(going(Vec3::new(3.0, 0.0, -30.0), std::f32::consts::PI), 0.0) > 0.2);
    }

    #[test]
    fn it_lines_up_before_the_entry_and_only_whoever_wants_in() {
        assert!(felt(going(Vec3::new(4.0, 0.0, 25.0), 0.0), 0.0) < -0.2);
        assert_eq!(
            felt(going(Vec3::new(4.0, 0.0, 80.0), 0.0), 0.0),
            0.0,
            "far away"
        );
        assert_eq!(
            felt(going(Vec3::new(30.0, 0.0, 20.0), 0.0), 0.0),
            0.0,
            "beside it"
        );
        assert_eq!(
            felt(going(Vec3::new(0.0, 0.0, -20.0), 1.5), 0.0),
            0.0,
            "across it"
        );
        assert_eq!(
            felt(going(Vec3::new(1.0, 9.0, -20.0), 0.0), 0.0),
            0.0,
            "above it"
        );
    }

    #[test]
    fn at_a_fork_the_driver_decides() {
        let mut both = lanes();
        both.push(Lane {
            name: "Straight on",
            points: vec![Vec3::new(0.0, 0.0, -50.0), Vec3::new(0.0, 0.0, -160.0)],
            half: 5.0,
        });
        let now = going(Vec3::new(0.0, 0.0, -62.0), 0.0);
        let after = |stick| {
            let mut help = LaneHelp::default();
            (0..30).fold(0.0, |_, _| help.steer(&both, &now, stick, 1.0, TICK))
        };
        assert!(after(0.0).abs() < 0.05, "straight on: {}", after(0.0));
        assert!(after(0.5) > 0.6, "around the bend: {}", after(0.5));
    }

    #[test]
    fn whoever_holds_a_key_against_it_gets_out() {
        let now = going(Vec3::new(3.0, 0.0, -20.0), 0.0);
        assert_eq!(felt(now, 1.0), 1.0, "held");
        let mut help = LaneHelp::default();
        for _ in 0..30 {
            help.steer(&lanes(), &now, 0.0, 1.0, TICK);
        }
        let tapped = help.steer(&lanes(), &now, 1.0, 1.0, TICK);
        assert!(tapped < 0.8, "a tap is softened: {tapped}");
        assert_eq!(felt(now, -1.0), -1.0, "and never more than full");
        let mut off = LaneHelp::default();
        assert_eq!(off.steer(&lanes(), &now, 0.3, 0.0, TICK), 0.3);
    }
}
