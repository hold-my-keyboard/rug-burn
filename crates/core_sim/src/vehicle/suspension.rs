//! Where a wheel meets the ground, and the spring that holds the car up.
//!
//! A wheel is a circle that rolls in a plane. One ray straight down would let it fall into every gap
//! narrower than the wheel and bump into every edge it should roll over, so a short fan of rays
//! samples the ground under the whole circle, and the circle rests on whatever holds it highest.
//! Between two rays that disagree the edge is searched, so a slow wheel rolls smoothly over a corner.

use crate::shells::{MAX_WHEELS, ShellSpec};
use crate::units::TICK;
use avian3d::prelude::*;
use bevy::prelude::*;

/// Where the fan samples the ground, as shares of the wheel radius along the rolling direction.
/// Sorted, with the middle one under the axle.
const WIDE_FAN: &[f32] = &[-0.94, -0.66, -0.34, 0.0, 0.34, 0.66, 0.94];
const FAN: &[f32] = &[-0.88, -0.48, 0.0, 0.48, 0.88];
const NARROW_FAN: &[f32] = &[-0.7, 0.0, 0.7];
/// Wheels from this radius get the wide fan.
const WIDE_RADIUS: f32 = 0.9;
/// The rays of a fan alternate between the left and right part of the tyre.
const FAN_WIDTH: f32 = 0.32;
/// A step between two rays counts as an edge from this share of the radius.
const EDGE_STEP: f32 = 0.14;
const EDGE_SEARCHES: usize = 3;
/// A sharp edge presses the spring no further than this share of the travel. The tyre takes the rest;
/// otherwise every kerb would hit the bump stop and throw the car up.
const EDGE_PRESS: f32 = 0.75;
/// Ground flatter against the suspension axis than this is a wall, not something to stand on.
const MIN_LIFT: f32 = 0.25;

/// The spring is linear up to this share of its travel, then stiffens against the bump stop.
const SOFT_TRAVEL: f32 = 0.78;
const BUMP_STIFFENING: f32 = 4.0;
const STOP_STIFFENING: f32 = 24.0;
/// A car leaves its bump stops no faster than this, units/s.
const STOP_REBOUND: f32 = 4.0;
/// Limits of the damper as shares of the weight the wheel carries at rest. Sharp edges at speed go
/// past the first one and move the wheel instead of the car.
const MAX_BUMP_DAMPING: f32 = 2.2;
const MAX_REBOUND_DAMPING: f32 = 2.5;
/// Hardest push of one wheel, as a share of the weight it carries at rest.
const MAX_LOAD: f32 = 12.0;

/// Where one wheel touches the ground.
#[derive(Clone, Copy, Debug)]
pub struct Probe {
    pub entity: Entity,
    /// Where the rubber touches.
    pub point: Vec3,
    /// The way it carries the wheel.
    pub normal: Vec3,
    /// The way the ground really faces. Differs from `normal` at an edge.
    pub face: Vec3,
    /// Suspension position: positive is pushed up, at most the droop below zero. Goes past the travel
    /// when the wheel is jammed.
    pub compression: f32,
}

/// What a probe needs to know about the wheel.
#[derive(Clone, Copy, Debug)]
pub struct Mount {
    /// Wheel centre with the suspension fully compressed.
    pub top: Vec3,
    /// Suspension axis, pointing up from the car.
    pub up: Vec3,
    /// The way the wheel rolls, at right angles to `up`.
    pub heading: Vec3,
    /// Radius of the wheel, or the height of a hover cushion.
    pub radius: f32,
    /// Negative mirrors the fan, for wheels on the other side.
    pub width: f32,
    /// How far the wheel moves up from rest, and how far down.
    pub travel: f32,
    pub droop: f32,
    /// How far above `top` the rays start: the highest step the wheel can feel.
    pub headroom: f32,
    pub fan: Fan,
}

/// How many rays a wheel gets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fan {
    /// Straight down: hover pads and the middle rollers of a track.
    Single,
    /// The end rollers of a track.
    Narrow,
    /// Everything that rolls; the size decides how many.
    Full,
}

impl Fan {
    fn samples(self, radius: f32) -> &'static [f32] {
        match self {
            Self::Single => &[0.0],
            Self::Narrow => NARROW_FAN,
            Self::Full if radius >= WIDE_RADIUS => WIDE_FAN,
            Self::Full => FAN,
        }
    }
}

/// Finds what the wheel stands on. `cast` returns the first hit of a ray from a point straight down
/// the suspension axis within a distance.
pub fn probe(mount: &Mount, cast: impl Fn(Vec3, f32) -> Option<RayHitData>) -> Option<Probe> {
    let radius = mount.radius.max(0.05);
    let side = mount.heading.cross(mount.up);
    let samples = mount.fan.samples(radius);
    let middle = samples.len() / 2;
    let chord = |ahead: f32| radius * (1.0 - ahead * ahead).max(0.0).sqrt();
    let lane = |index: usize| match index.abs_diff(middle) {
        0 => 0.0,
        i if (i % 2 == 1) == (index > middle) => mount.width * FAN_WIDTH,
        _ => -mount.width * FAN_WIDTH,
    };
    // Ground height over `top` along the suspension axis at one place under the wheel.
    let look = |ahead: f32, lane: f32| -> Option<(f32, RayHitData)> {
        let from =
            mount.top + mount.up * mount.headroom + mount.heading * (ahead * radius) + side * lane;
        let hit = cast(
            from,
            mount.headroom + mount.travel + mount.droop + chord(ahead),
        )?;
        // A ray that starts inside something looks at a wall.
        (hit.distance > 1e-3).then_some((mount.headroom - hit.distance, hit))
    };

    let mut ground = [None; 7];
    for (index, ahead) in samples.iter().enumerate() {
        ground[index] = look(*ahead, lane(index));
    }
    // What holds the wheel highest: height of the hub, where on the circle, and the hit.
    let mut best: Option<(f32, f32, (f32, RayHitData), bool)> = None;
    let mut offer = |ahead: f32, found: (f32, RayHitData), edge: bool| {
        let hub = found.0 + chord(ahead);
        if best.is_none_or(|(h, ..)| hub > h + 1e-4) {
            best = Some((hub, ahead, found, edge));
        }
    };
    for (index, found) in ground.iter().enumerate() {
        let Some(found) = found else { continue };
        if index == middle {
            offer(0.0, *found, false);
            continue;
        }
        // The neighbour towards the axle. If the ground is much lower there, find the corner between.
        let inner = if index > middle { index - 1 } else { index + 1 };
        let lower =
            |g: Option<(f32, RayHitData)>| g.is_none_or(|(h, _)| found.0 - h > EDGE_STEP * radius);
        let mut ahead = samples[index];
        let edge = lower(ground[inner]);
        if edge {
            let mut low = samples[inner];
            for _ in 0..EDGE_SEARCHES {
                let between = (low + ahead) / 2.0;
                if lower(look(between, lane(index))) {
                    low = between;
                } else {
                    ahead = between;
                }
            }
        }
        offer(ahead, *found, edge);
    }
    let (hub, ahead, (height, hit), edge) = best?;

    let mut normal = hit.normal;
    if edge || normal.dot(mount.up) < MIN_LIFT {
        normal = mount.up;
    }
    let mut compression = mount.travel + hub;
    if edge {
        compression = compression.min(EDGE_PRESS * mount.travel);
    }
    (compression >= -mount.droop).then_some(Probe {
        entity: hit.entity,
        point: mount.top + mount.up * height + mount.heading * (ahead * radius),
        normal,
        face: hit.normal,
        compression,
    })
}

/// A step is taken care of from this many seconds before the nose reaches it, and longer the higher it
/// is (seconds per unit).
const CLIMB_TIME: f32 = 0.14;
const CLIMB_TIME_PER_UNIT: f32 = 0.065;
/// The corner should be up this long before it gets there, and this much higher than it must.
const CLIMB_LEAD: f32 = 1.5 * TICK;
const CLIMB_SPARE: f32 = 0.10;
/// Nobody is hoisted faster than this, units/s: it is a help, not a jump.
const CLIMB_SPEED: f32 = 9.5;
/// Cars slower than this climb as if they came at this speed.
const CLIMB_PACE: f32 = 4.5;
/// Edges that are this far below the wheel centre, in shares of radius and travel, are rolled over
/// without help.
const ROLL_OVER: [f32; 2] = [0.65, 0.4];
/// Ground steeper than this (cosine) is a step and not a ramp.
const STEP_FACE: f32 = 0.55;

/// The way to a step in front of a wheel.
#[derive(Clone, Copy, Debug)]
pub struct Approach {
    /// Unit vector the car goes, at right angles to the suspension axis.
    pub way: Vec3,
    /// Speed that way.
    pub speed: f32,
    /// How far the bodywork reaches out from the wheel centre that way.
    pub nose: f32,
    /// How far this wheel can be hoisted.
    pub climb: f32,
    /// The lowest thing that must get over the edge, below [`Mount::top`].
    pub foot: f32,
    /// Fastest speed at which obstacles may come towards the car.
    pub rush: f32,
}

impl Mount {
    /// What the wheel cannot roll over by itself starts this far below `top`.
    pub fn roll_over(&self) -> f32 {
        ROLL_OVER[0] * self.radius + ROLL_OVER[1] * self.travel
    }
}

/// Looks for a step this corner of the car is about to run into and returns the upward speed that
/// takes it over the edge in time. `None` when the way is free, or when the step is too high.
///
/// `cast` works like in [`probe`], for any direction. `velocity` tells how a thing moves that was hit.
pub fn hoist(
    mount: &Mount,
    approach: &Approach,
    cast: impl Fn(Vec3, Vec3, f32) -> Option<RayHitData>,
    velocity: impl Fn(Entity) -> Vec3,
) -> Option<f32> {
    let Approach {
        way, nose, climb, ..
    } = *approach;
    if climb <= 0.0 {
        return None;
    }
    let foot = mount.top - mount.up * approach.foot;
    let time = CLIMB_TIME + CLIMB_TIME_PER_UNIT * climb;
    let sight = nose + (approach.speed.max(CLIMB_PACE) + approach.rush) * time;
    let face = cast(foot, way, sight)?;
    let speed = (approach.speed - velocity(face.entity).dot(way)).max(CLIMB_PACE);
    if face.distance < 1e-3 || face.normal.dot(mount.up) > STEP_FACE {
        return None;
    }
    let over = foot + way * (face.distance + 0.15) + mount.up * climb;
    let top = cast(over, -mount.up, climb)?;
    // A ray that starts inside something says that the step is too high.
    if top.distance < 1e-3 || top.normal.dot(mount.up) < STEP_FACE {
        return None;
    }
    let need = climb - top.distance + CLIMB_SPARE;
    let left = (face.distance - nose) / speed;
    (left < CLIMB_TIME + CLIMB_TIME_PER_UNIT * need)
        .then(|| (need / (left - CLIMB_LEAD).max(2.0 * TICK)).min(CLIMB_SPEED))
}

/// One wheel's spring.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spring {
    pub stiffness: f32,
    pub bump: f32,
    pub rebound: f32,
    /// Force at the neutral position: the weight this wheel carries at rest.
    pub preload: f32,
    pub travel: f32,
    /// The weight of the car this wheel holds up, in mass units.
    pub carried: f32,
}

impl Spring {
    /// Push along the suspension axis over the next `dt` seconds.
    ///
    /// * `rate`: how fast the wheel is being pushed up, units/s.
    /// * `extra`: push from the anti-roll bar.
    ///
    /// Solved for the end of the step, so even the bump stop cannot make the car bounce by itself.
    pub fn push(&self, compression: f32, rate: f32, extra: f32, dt: f32) -> f32 {
        let soft = SOFT_TRAVEL * self.travel;
        let c = compression;
        let mut stiffness = self.stiffness;
        let mut force = self.preload + self.stiffness * c.min(soft);
        if c > soft {
            stiffness *= BUMP_STIFFENING;
            force += stiffness * (c.min(self.travel) - soft);
        }
        if c > self.travel {
            // The stop is soft rubber: it takes the blow and gives little of it back.
            let give = (1.0 + rate / STOP_REBOUND).clamp(0.0, 1.0);
            stiffness = self.stiffness * STOP_STIFFENING * give;
            force += stiffness * (c - self.travel);
        }
        let damping = if rate > 0.0 { self.bump } else { self.rebound };
        let damper = (damping * rate).clamp(
            -MAX_REBOUND_DAMPING * self.preload,
            MAX_BUMP_DAMPING * self.preload,
        );
        let reaction = damping + stiffness * dt;
        let brake = 1.0 + dt * reaction / self.carried;
        // The weight on the wheel is not something the step has to work against.
        let push =
            self.preload + (force + extra + damper + stiffness * dt * rate - self.preload) / brake;
        push.clamp(0.0, MAX_LOAD * self.preload)
    }
}

/// Spring of every wheel for a car of this mass: the bounce frequency is the shell's `spring_hz`
/// wherever the weight sits. `damping` is the bump and rebound damping as shares of critical.
pub fn springs(
    spec: &ShellSpec,
    mass: f32,
    gravity: f32,
    damping: [f32; 2],
) -> [Spring; MAX_WHEELS] {
    let shares = static_shares(spec);
    let omega = std::f32::consts::TAU * spec.spring_hz;
    let mut out = [Spring::default(); MAX_WHEELS];
    for ((spring, wheel), share) in out.iter_mut().zip(spec.wheels).zip(shares) {
        let carried = share * mass;
        *spring = Spring {
            stiffness: carried * omega * omega,
            bump: 2.0 * damping[0] * carried * omega,
            rebound: 2.0 * damping[1] * carried * omega,
            preload: carried * gravity,
            travel: wheel.travel,
            carried,
        };
    }
    out
}

/// Share of the weight each wheel carries at rest, from where the centre of mass sits between the
/// wheels. Sums to 1.
pub fn static_shares(spec: &ShellSpec) -> [f32; MAX_WHEELS] {
    let n = spec.wheels.len().min(MAX_WHEELS);
    let even = 1.0 / n as f32;
    let mut shares = [0.0; MAX_WHEELS];
    // Shells are mirror images left to right, so the share is a straight line over the length.
    let middle: f32 = spec.wheels.iter().map(|w| w.pos.z).sum::<f32>() * even;
    let spread: f32 = spec
        .wheels
        .iter()
        .map(|w| (w.pos.z - middle).powi(2))
        .sum::<f32>();
    let lean = (spec.center_of_mass.z - middle) / spread.max(1e-3);
    for (share, wheel) in shares.iter_mut().zip(spec.wheels) {
        *share = (even + lean * (wheel.pos.z - middle)).max(0.1 * even);
    }
    let total: f32 = shares.iter().sum();
    shares.map(|s| s / total)
}

/// The wheel on the other side of the car on the same axle, for the anti-roll bar.
pub fn bar_partner(spec: &ShellSpec, index: usize) -> Option<usize> {
    let me = spec.wheels.get(index)?;
    spec.wheels
        .iter()
        .position(|w| (w.pos.z - me.pos.z).abs() < 0.25 && w.pos.x * me.pos.x < 0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shells::{DROOP, Shell};

    const HERE: Entity = Entity::PLACEHOLDER;

    fn wheel(radius: f32, travel: f32) -> Mount {
        Mount {
            top: Vec3::new(0.0, radius + travel, 0.0),
            up: Vec3::Y,
            heading: Vec3::NEG_Z,
            radius,
            width: 0.4,
            travel,
            droop: travel * DROOP,
            headroom: radius,
            fan: Fan::Full,
        }
    }

    /// Casts against a height profile along `-Z` (the way the wheel rolls).
    fn over(profile: impl Fn(f32) -> f32) -> impl Fn(Vec3, f32) -> Option<RayHitData> {
        move |from, reach| {
            let distance = from.y - profile(-from.z);
            (distance <= reach).then_some(RayHitData {
                entity: HERE,
                distance: distance.max(0.0),
                normal: Vec3::Y,
            })
        }
    }

    #[test]
    fn a_wheel_on_flat_ground_sits_at_rest() {
        let hit = probe(&wheel(0.6, 0.5), over(|_| 0.0)).unwrap();
        assert!(hit.compression.abs() < 1e-4 && hit.point.abs_diff_eq(Vec3::ZERO, 1e-4));
        assert!(
            probe(&wheel(0.6, 0.5), over(|_| -0.6)).is_none(),
            "in the air"
        );
    }

    #[test]
    fn a_wheel_reaches_down_to_its_droop_and_no_further() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let droop = spec.wheels[0].droop();
            let at = |depth: f32| {
                let mount = wheel(spec.wheels[0].radius.max(0.5), spec.wheels[0].travel);
                probe(&mount, over(move |_| -depth)).map(|hit| hit.compression)
            };
            let low = at(droop - 0.02).expect(spec.name);
            assert!((low + droop - 0.02).abs() < 1e-3, "{}: {low}", spec.name);
            assert_eq!(at(droop + 0.02), None, "{}", spec.name);
        }
    }

    #[test]
    fn a_wheel_bridges_a_gap_and_rolls_up_a_step_like_a_circle() {
        // A gap narrower than the wheel hardly lets it down.
        let gap = |x: f32| if x.abs() < 0.3 { -5.0 } else { 0.0 };
        let hit = probe(&wheel(1.35, 0.9), over(gap)).unwrap();
        assert!(hit.compression > -0.12, "{}", hit.compression);

        // Coming closer to a step lifts the wheel along its own outline, without jumps.
        let mut last = 0.0;
        for i in 0..200 {
            let step_at = 1.4 - i as f32 * 0.01;
            let step = move |x: f32| if x >= step_at { 0.8 } else { 0.0 };
            let hit = probe(&wheel(1.35, 0.9), over(step)).unwrap();
            assert!(hit.compression >= last - 0.06, "falls back at {step_at}");
            assert!(hit.compression - last < 0.35, "jumps at {step_at}");
            if step_at.abs() < 1.35 && step_at > 0.0 {
                let circle = 0.8 - (1.35 - (1.35f32.powi(2) - step_at * step_at).sqrt());
                let circle = circle.clamp(0.0, EDGE_PRESS * 0.9);
                assert!((hit.compression - circle).abs() < 0.2, "{step_at}");
            }
            last = hit.compression;
        }
        assert!((last - 0.8).abs() < 1e-3);
    }

    /// A step of this height from `z = -10` on, for rays in any direction.
    fn step(height: f32) -> impl Fn(Vec3, Vec3, f32) -> Option<RayHitData> {
        move |from, way, reach| {
            let floor = |z: f32| if z <= -10.0 { height } else { 0.0 };
            let hit = |distance: f32, normal| {
                (distance <= reach).then_some(RayHitData {
                    entity: HERE,
                    distance,
                    normal,
                })
            };
            if from.y < floor(from.z) {
                hit(0.0, Vec3::ZERO)
            } else if way.z < -0.9 && from.y < height && from.z > -10.0 {
                hit(from.z + 10.0, Vec3::Z)
            } else if way.y < -0.9 {
                hit(from.y - floor(from.z), Vec3::Y)
            } else {
                None
            }
        }
    }

    #[test]
    fn a_corner_is_hoisted_in_time_and_only_for_steps_it_can_take() {
        let at = |z: f32, height: f32| {
            let mut mount = wheel(0.6, 0.4);
            mount.top.z = z;
            let approach = Approach {
                way: Vec3::NEG_Z,
                speed: 50.0,
                nose: 1.0,
                climb: 1.2,
                foot: mount.roll_over(),
                rush: 0.0,
            };
            hoist(&mount, &approach, step(height), |_| Vec3::ZERO)
        };
        assert_eq!(at(10.0, 1.0), None, "far away");
        let early = at(-3.5, 1.0).expect("coming up");
        let late = at(-7.0, 1.0).expect("nearly there");
        assert!(early > 2.0 && late > early, "{early} {late}");
        assert_eq!(at(-7.0, 0.2), None, "small enough to roll over");
        assert_eq!(at(-7.0, 4.0), None, "a wall stays a wall");
    }

    #[test]
    fn the_weight_is_shared_by_where_the_centre_of_mass_sits() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let shares = static_shares(spec);
            let total: f32 = shares.iter().sum();
            assert!((total - 1.0).abs() < 1e-4, "{}: {total}", spec.name);
            let balance: f32 = spec
                .wheels
                .iter()
                .zip(shares)
                .map(|(w, s)| w.pos.z * s)
                .sum();
            assert!(
                (balance - spec.center_of_mass.z).abs() < 0.05,
                "{}: balances at {balance} instead of {}",
                spec.name,
                spec.center_of_mass.z
            );
        }
    }

    #[test]
    fn the_spring_holds_the_weight_and_never_pulls() {
        let spring = Spring {
            stiffness: 3000.0,
            bump: 80.0,
            rebound: 120.0,
            preload: 550.0,
            travel: 0.4,
            carried: 10.0,
        };
        let dt = 1.0 / 480.0;
        assert!((spring.push(0.0, 0.0, 0.0, dt) - 550.0).abs() < 1e-3);
        assert!(spring.push(0.2, 0.0, 0.0, dt) > 550.0);
        assert!(spring.push(0.0, 3.0, 0.0, dt) > 550.0, "bump is resisted");
        assert!(
            spring.push(0.0, -3.0, 0.0, dt) < 550.0,
            "rebound is resisted"
        );
        assert_eq!(
            spring.push(-0.4, -50.0, 0.0, dt),
            0.0,
            "never pulls the car down"
        );
        assert!(spring.push(5.0, 90.0, 0.0, dt) <= MAX_LOAD * 550.0 + 1e-3);
        let stop = |rate| spring.push(0.5, rate, 0.0, dt);
        assert!(
            stop(-STOP_REBOUND) < stop(0.0) * 0.5,
            "the bump stop does not throw it back"
        );
    }

    #[test]
    fn every_wheel_has_a_partner_on_its_axle() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            for i in 0..spec.wheels.len() {
                let partner = bar_partner(spec, i).expect("mirrored wheel");
                assert_eq!(bar_partner(spec, partner), Some(i));
            }
        }
    }
}
