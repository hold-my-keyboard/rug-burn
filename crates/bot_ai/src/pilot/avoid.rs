//! Feelers: rays into the directions the car could take. Walls, props, edges, other cars and
//! puddles shorten them, and the car goes where they are long and roughly the right way.

use super::Wish;
use crate::field::{Car, Field};
use crate::roads::Mobility;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::ground_filter;

/// Directions of the feelers in the car's plane, radians, right is positive.
const ANGLES: [f32; COUNT] = [
    -1.9, -1.25, -0.8, -0.45, -0.18, 0.0, 0.18, 0.45, 0.8, 1.25, 1.9,
];
const COUNT: usize = 11;
/// Feelers renewed per tick; the rest are a few ticks old.
const PER_TICK: usize = 3;
/// Steeper than this is a wall, flatter is a ramp (y of the surface normal).
const WALL: f32 = 0.62;
/// A drop deeper than this counts as an edge.
const EDGE_DEPTH: f32 = 5.0;
/// Ticks an edge is remembered.
const CLIFF_MEMORY: u8 = 24;
/// Below this height above the room's floor there are no edges to fall off.
const LOW_GROUND: f32 = 4.0;
/// Other cars farther away than this do not matter for steering.
const CAR_RANGE: f32 = 55.0;
/// Extra worth of staying on the side picked before.
const HABIT: f32 = 0.12;

/// Something to drive around that no ray sees: mines, puddles, fire, rolling marbles.
#[derive(Clone, Copy, Debug)]
pub struct Obstacle {
    pub position: Vec3,
    pub radius: f32,
    /// Flat enough to jump over.
    pub low: bool,
}

#[derive(Clone, Debug)]
pub struct Feelers {
    /// Free distance in each direction.
    reach: [f32; COUNT],
    /// The same with cars, puddles and edges.
    free: [f32; COUNT],
    /// Free distance behind the rear bumper.
    behind: f32,
    turn: usize,
    /// Side of the last detour: -1 left, 1 right, 0 none.
    side: f32,
    /// How far the feelers go at the moment.
    range: f32,
    /// Ticks until the last edge that was seen is forgotten.
    cliff: u8,
}

impl Default for Feelers {
    fn default() -> Self {
        Self {
            reach: [60.0; COUNT],
            free: [60.0; COUNT],
            behind: 60.0,
            turn: 0,
            side: 0.0,
            range: 60.0,
            cliff: 0,
        }
    }
}

/// The way out the feelers found.
#[derive(Clone, Copy, Debug)]
pub struct Path {
    pub bearing: f32,
    pub speed: f32,
    /// Nothing ahead is open.
    pub boxed_in: bool,
}

impl Feelers {
    /// Free share straight ahead, 0..1.
    pub fn clear_ahead(&self) -> f32 {
        (self.free[COUNT / 2] / self.range.max(1.0)).clamp(0.0, 1.0)
    }

    /// Whether there is an edge to fall off nearby.
    pub fn cliff(&self) -> bool {
        self.cliff > 0
    }

    /// Free distance behind the car.
    pub fn behind(&self) -> f32 {
        self.behind
    }

    /// The side with more room: -1 left, 1 right.
    pub fn freer_side(&self) -> f32 {
        let left: f32 = self.free[..COUNT / 2].iter().sum();
        let right: f32 = self.free[COUNT / 2 + 1..].iter().sum();
        if right >= left { 1.0 } else { -1.0 }
    }

    pub fn feel(
        &mut self,
        me: &Car,
        speed: f32,
        mobility: &Mobility,
        wish: &Wish,
        obstacles: &[Obstacle],
        field: &Field,
        space: &SpatialQuery,
    ) {
        self.range = (12.0 + speed.abs() * 0.8 + mobility.length).clamp(16.0, 85.0);
        let filter = ground_filter();
        // Rays start at the height the wheels cannot climb.
        let foot = me.position + me.up() * (mobility.step() + 0.25);
        for _ in 0..PER_TICK {
            self.turn = (self.turn + 1) % COUNT;
            let angle = ANGLES[self.turn];
            let across = self.ray(me, foot, angle, 0.0, space, &filter);
            self.reach[self.turn] = across;
        }
        // The corners of the bumper look straight ahead every tick.
        let middle = COUNT / 2;
        let half = mobility.width * 0.5 + 0.3;
        let side = if field.tick.is_multiple_of(2) {
            half
        } else {
            -half
        };
        let corner = self.ray(me, foot, 0.0, side, space, &filter);
        self.reach[middle] = self.reach[middle].min(corner);

        if speed < 16.0 && field.tick.is_multiple_of(3) {
            self.behind = self.look_back(me, foot, mobility, space, &filter);
        }

        self.free = self.reach;
        self.cliff = self.cliff.saturating_sub(1);
        if me.position.y > LOW_GROUND && !wish.straight {
            self.feel_edges(me, speed, space, &filter);
        }
        if !wish.straight {
            for other in &field.cars {
                self.feel_car(me, other, wish, mobility, field);
            }
        }
        for obstacle in obstacles {
            self.shorten(
                me,
                obstacle.position,
                obstacle.radius + mobility.width * 0.5,
            );
        }
    }

    /// Distance from the bumper to the first thing the car cannot drive over.
    fn ray(
        &self,
        me: &Car,
        foot: Vec3,
        angle: f32,
        aside: f32,
        space: &SpatialQuery,
        filter: &SpatialQueryFilter,
    ) -> f32 {
        let local = Vec3::new(angle.sin(), 0.0, -angle.cos());
        let Ok(direction) = Dir3::new(me.rotation * local) else {
            return self.range;
        };
        let from = foot + me.right() * aside;
        let half = me.shell.spec().size.z * 0.5 * angle.cos().abs()
            + me.shell.spec().size.x * 0.5 * angle.sin().abs();
        match space.cast_ray(from, direction, self.range + half, true, filter) {
            Some(hit) if hit.normal.y < WALL => (hit.distance - half).max(0.0),
            _ => self.range,
        }
    }

    /// Free way to the back, up to the next wall or edge.
    fn look_back(
        &self,
        me: &Car,
        foot: Vec3,
        mobility: &Mobility,
        space: &SpatialQuery,
        filter: &SpatialQueryFilter,
    ) -> f32 {
        const RANGE: f32 = 22.0;
        let free = self
            .ray(me, foot, std::f32::consts::PI, 0.0, space, filter)
            .min(RANGE);
        if me.position.y < LOW_GROUND {
            return free;
        }
        let spot = me.position - me.forward() * (mobility.length * 0.5 + 5.0) + Vec3::Y * 3.0;
        let floor = space.cast_ray(spot, Dir3::NEG_Y, 3.0 + EDGE_DEPTH, true, filter);
        if floor.is_some() { free } else { 0.0 }
    }

    /// Looks down a little ahead, one direction per tick, and treats a missing floor as a wall.
    fn feel_edges(
        &mut self,
        me: &Car,
        speed: f32,
        space: &SpatialQuery,
        filter: &SpatialQueryFilter,
    ) {
        let ahead = me.reach() + 4.0 + speed.abs() * 0.4;
        for index in [
            COUNT / 2,
            (self.turn + COUNT / 2) % COUNT,
            (self.turn + 2) % COUNT,
        ] {
            let angle = ANGLES[index];
            let local = Vec3::new(angle.sin(), 0.0, -angle.cos());
            let spot = me.position + me.rotation * local * ahead + Vec3::Y * 3.0;
            let floor = space.cast_ray(spot, Dir3::NEG_Y, 3.0 + EDGE_DEPTH, true, filter);
            if floor.is_none() {
                self.cliff = CLIFF_MEMORY;
                // Remembered in `reach`, so it lasts until this feeler is renewed.
                self.reach[index] = self.reach[index].min(ahead - me.reach());
                self.free[index] = self.free[index].min(self.reach[index]);
            }
        }
    }

    fn feel_car(&mut self, me: &Car, other: &Car, wish: &Wish, mobility: &Mobility, field: &Field) {
        if other.slot == me.slot || wish.prey == Some(other.slot) || me.ghost || other.ghost {
            return;
        }
        let offset = other.position - me.position;
        if offset.y.abs() > 7.0 || offset.length() > CAR_RANGE {
            return;
        }
        // Nobody brakes for something they can flatten.
        if field.enemies(me, other) && mobility.mass > other.mass * 2.5 {
            return;
        }
        // Where the two would be closest if both went on like this.
        let closing = other.velocity - me.velocity;
        let time = if closing.length_squared() > 1.0 {
            (-offset.dot(closing) / closing.length_squared()).clamp(0.0, 1.1)
        } else {
            0.0
        };
        let meeting = other.position + other.velocity * time;
        let miss = (offset + closing * time).with_y(0.0).length();
        let space = me.reach() * 0.7 + other.reach() * 0.7;
        if miss > space + 5.0 && offset.length() > space + 6.0 {
            return;
        }
        self.shorten(me, meeting, space);
        if offset.length() < space + 8.0 {
            self.shorten(me, other.position, space);
        }
    }

    /// Shortens every feeler that runs into a circle on the ground.
    fn shorten(&mut self, me: &Car, center: Vec3, radius: f32) {
        let local = me.rotation.inverse() * (center - me.position);
        if local.y.abs() > 8.0 {
            return;
        }
        let flat = Vec2::new(local.x, -local.z);
        let distance = flat.length();
        if distance > self.range + radius {
            return;
        }
        for (angle, free) in ANGLES.iter().zip(&mut self.free) {
            let direction = Vec2::new(angle.sin(), angle.cos());
            let along = flat.dot(direction);
            let aside = flat.perp_dot(direction).abs();
            if along > 0.0 && aside < radius {
                let entry = along - (radius * radius - aside * aside).sqrt();
                *free = free.min((entry - me.reach() * 0.6).max(0.0));
            }
        }
    }

    /// Free distance in any direction, between the feelers.
    fn free_at(&self, bearing: f32) -> f32 {
        let last = COUNT - 1;
        if bearing <= ANGLES[0] {
            return self.free[0];
        }
        if bearing >= ANGLES[last] {
            return self.free[last];
        }
        let after = ANGLES.partition_point(|a| *a <= bearing).min(last);
        let (a, b) = (ANGLES[after - 1], ANGLES[after]);
        let t = (bearing - a) / (b - a);
        self.free[after - 1] * (1.0 - t) + self.free[after] * t
    }

    /// The best direction to take to get to something at `bearing`, `distance` away.
    pub fn choose(&mut self, bearing: f32, distance: f32, speed: f32, mobility: &Mobility) -> Path {
        let need = (6.0 + speed.abs() * 0.55)
            .min(distance + 1.0)
            .min(self.range * 0.95);
        let brakes = mobility.usable_braking();
        let stop_within = |free: f32| (2.0 * brakes * (free - 1.5).max(0.0)).sqrt().max(9.0);
        let ahead = self.free_at(bearing.clamp(-1.9, 1.9));
        if ahead >= need || bearing.abs() > 1.9 {
            self.side *= 0.97;
            return Path {
                bearing,
                speed: stop_within(self.free[COUNT / 2].max(ahead * 0.5)).max(12.0),
                boxed_in: false,
            };
        }
        let mut best = (0.0, bearing, 0.0);
        for (angle, free) in ANGLES.into_iter().zip(self.free) {
            let open = (free / need).clamp(0.0, 1.0);
            let open = open * open * (3.0 - 2.0 * open);
            let turn = (angle - bearing).abs().min(3.0);
            let fits = 1.0 - (turn / 3.0).powf(1.2) * 0.9;
            // Swinging the nose far round costs speed.
            let effort = 1.0 - 0.18 * angle.abs();
            let mut worth = open * fits * effort;
            if angle * self.side > 0.0 {
                worth *= 1.0 + HABIT;
            }
            if worth > best.0 {
                best = (worth, angle, free);
            }
        }
        let (worth, angle, free) = best;
        self.side = if angle > bearing { 1.0 } else { -1.0 };
        let nose = self.free[COUNT / 2];
        Path {
            bearing: angle,
            speed: stop_within(nose.max(free * 0.2)),
            boxed_in: worth < 0.12 && nose < 3.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::prelude::*;

    fn mobility() -> Mobility {
        let build = Loadout::stock(Shell::Brickhouse);
        Mobility::of(
            build.shell,
            build.drivetrain,
            &VehicleStats::from_loadout(&build),
        )
    }

    #[test]
    fn a_free_way_is_taken_as_it_is() {
        let mut feelers = Feelers::default();
        let path = feelers.choose(0.3, 40.0, 40.0, &mobility());
        assert_eq!(path.bearing, 0.3);
        assert!(!path.boxed_in);
    }

    #[test]
    fn a_wall_ahead_turns_the_car_to_the_open_side() {
        let mut feelers = Feelers::default();
        for (angle, free) in ANGLES.into_iter().zip(&mut feelers.free) {
            *free = if angle > 0.6 { 60.0 } else { 6.0 };
        }
        let path = feelers.choose(0.0, 60.0, 50.0, &mobility());
        assert!(path.bearing > 0.6, "turned to {}", path.bearing);
        assert!(path.speed < 45.0, "still at {}", path.speed);
        assert!(!path.boxed_in);
    }

    #[test]
    fn a_dead_end_is_recognised() {
        let mut feelers = Feelers {
            free: [0.5; COUNT],
            ..default()
        };
        assert!(feelers.choose(0.0, 60.0, 0.0, &mobility()).boxed_in);
    }
}
