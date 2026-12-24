//! The invisible arm between the car and the lens: keeps the camera out of the furniture.
//!
//! A ball a bit bigger than the front of the lens is swept from the pivot back to where the camera
//! wants to be. Big things in the way pull the camera in; more sweeps to both sides see a corner
//! coming and shorten the arm before it has to jump. A chair leg or a pencil that passes between car
//! and camera is ignored for a moment, because pulling in for every post is worse than losing
//! sight of the car for a tenth of a second. Under a strap, a shelf or the edge of a drawer the arm
//! ducks: it lies a little lower, and has its full length again.

use super::cover;
use super::math::{ease, smooth};
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;

/// Distance from the lens to anything solid. The corner of the near plane is 0.19 away from the
/// eye on a 32:9 screen; the rest is for shake and for cloth that bulges out of its solid.
pub const LENS_RADIUS: f32 = 0.6;
/// Air left where a sweep has ended and the next one begins. One that starts in touch with something
/// ends where it starts.
pub const SKIN: f32 = 0.06;
/// Things up to this thick may pass between the car and the camera...
const THIN: f32 = 9.0;
/// ... for so many seconds in a row.
const PATIENCE: f32 = 0.4;
/// Seconds without anything in the way after which the patience is back in full.
const RECOVERY: f32 = 0.8;
/// The camera backs out again after this many seconds of free sight, at this rate.
const OUT_DELAY: f32 = 0.12;
const OUT_RATE: f32 = 2.6;
/// A wall behind the lens has to give way by so much before the camera starts to back out.
const WORTH_MOVING: f32 = 0.5;
/// How fast it closes in on something that is still to the side, or that hides the car.
const IN_RATE: f32 = 9.0;
/// Seconds the car has to be hidden before the camera moves in front of what hides it, and at most
/// so many seconds are remembered.
const NOTICE: f32 = 0.12;
const MEMORY: f32 = 0.4;
/// Side sweeps: angles in radians around the arm, and how much each one counts.
const FEELERS: [(f32, f32, f32); 5] = [
    (0.20, 0.0, 0.70),
    (-0.20, 0.0, 0.70),
    (0.42, 0.0, 0.35),
    (-0.42, 0.0, 0.35),
    (0.0, 0.16, 0.45),
];
/// How much lower the arm lies to get out from under something, radians; the first one that helps is
/// taken, and the last one lays it flat. The view keeps its direction, so the car only moves up in
/// the picture.
const DUCKS: [f32; 4] = [0.08, 0.16, 0.25, 0.34];
/// It ducks when it has less than this share of its length, and when that wins so many units.
const LONG_ENOUGH: f32 = 0.9;
const WORTH_DUCKING: f32 = 1.5;
/// How fast it does. It has to be down before the patience with thin things ends.
const DUCK_RATE: f32 = 10.0;
/// From here on, in radians, it counts as lying low.
const LOW: f32 = 0.01;
/// Air between the lens and the roof of another car below it.
const OVER_ROOF: f32 = 1.1;

/// What one sweep found.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    /// How far the way is free, from the pivot.
    pub near: f32,
    /// Where it is free again behind whatever is in the way, also from the pivot. `None` when the
    /// end of the line is inside something.
    pub far: Option<f32>,
}

impl Sight {
    /// Something in the way that is slim enough to look past for a moment.
    fn is_thin(&self) -> bool {
        self.far.is_some_and(|far| far - self.near < THIN)
    }
}

/// The world as the camera sees it.
#[derive(Clone, Copy)]
pub struct Surroundings<'a, 'w, 's> {
    pub space: &'a Space<'w, 's>,
}

impl Surroundings<'_, '_, '_> {
    /// `leaving` ignores what the ball sticks in at the start, if the way leads out of it.
    fn sweep(&self, from: Vec3, along: Dir3, length: f32, leaving: bool) -> Option<f32> {
        let ball = Collider::sphere(LENS_RADIUS);
        let config = ShapeCastConfig {
            max_distance: length,
            compute_contact_on_penetration: false,
            ignore_origin_penetration: leaving,
            ..default()
        };
        self.space
            .cast_shape(&ball, from, Quat::IDENTITY, along, &config, &sight_filter())
            .map(|hit| hit.distance)
    }

    /// Free way from `from` along a direction, at most `length`.
    pub fn free(&self, from: Vec3, along: Vec3, length: f32) -> f32 {
        Dir3::new(along)
            .ok()
            .and_then(|along| self.sweep(from, along, length, false))
            .unwrap_or(length)
    }

    /// The same, but it may begin in touch with something that the way leads away from.
    pub fn leave(&self, from: Vec3, along: Vec3, length: f32) -> f32 {
        Dir3::new(along)
            .ok()
            .and_then(|along| self.sweep(from, along, length, true))
            .unwrap_or(length)
    }

    /// Where the straight line between two points first meets something solid.
    pub fn first_between(&self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let way = to - from;
        let along = Dir3::new(way).ok()?;
        self.space
            .cast_ray(from, along, way.length(), true, &sight_filter())
            .map(|hit| from + along * hit.distance)
    }

    /// Looks from the pivot to the end of the arm, and back if there is something between them.
    fn sight(&self, pivot: Vec3, along: Vec3, length: f32) -> Sight {
        let near = self.leave(pivot, along, length);
        let far = (near < length)
            .then(|| self.free(pivot + along * length, -along, length))
            .filter(|back| *back > 0.0)
            .map(|back| length - back);
        Sight { near, far }
    }

    /// The pivot, lowered if a shelf or a ceiling is in the way. `inside` is a point in the car.
    pub fn clear_pivot(&self, inside: Vec3, pivot: Vec3) -> Vec3 {
        // After a hard landing half of the car sticks in the rug for a moment. The way begins where
        // it comes out again.
        let start = self
            .space
            .project_point(inside, false, &sight_filter())
            .filter(|surface| surface.is_inside)
            .map_or(inside, |surface| surface.point);
        let (Ok(along), length) = (Dir3::new(pivot - start), pivot.distance(start)) else {
            return pivot;
        };
        // Not in touch with what is overhead, or every sweep from here would end at once.
        let free = self
            .sweep(start, along, length, true)
            .map_or(length, |free| (free - SKIN).max(0.0));
        start + along * free
    }

    /// Radians by which the arm has to lie lower to get out from under something. 0 when it has room
    /// as it is, and when lying lower does not help.
    fn duck(&self, pivot: Vec3, back: Vec3, wanted: f32) -> f32 {
        let straight = self.leave(pivot, back, wanted);
        if straight >= wanted * LONG_ENOUGH {
            return 0.0;
        }
        let mut best = (0.0, straight);
        for angle in DUCKS {
            let free = self.leave(pivot, raised(back, -angle), wanted);
            if free > best.1 + WORTH_DUCKING {
                best = (angle, free);
            }
        }
        best.0
    }
}

/// The arm turned up by an angle, around the pivot.
fn raised(back: Vec3, angle: f32) -> Vec3 {
    let side = back.cross(Vec3::Y).normalize_or(Vec3::X);
    Quat::from_axis_angle(side, angle) * back
}

/// The arm.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
pub struct Boom {
    /// Distance from the pivot to the lens now.
    pub length: f32,
    /// Seconds something thin has been between them.
    hidden: f32,
    /// Seconds the sight has been free.
    free: f32,
    /// Seconds most of the car has been hidden.
    covered: f32,
    /// How much lower than asked it lies, radians, and for how many seconds that has been useful.
    duck: f32,
    low: f32,
}

impl Boom {
    /// Sweeps the arm along `back` and moves the lens. `points` are what the picture has to show.
    /// `cut` puts the lens straight to its place. The answer is the direction in which the arm
    /// really lies.
    pub fn update(
        &mut self,
        world: Surroundings,
        points: &[Vec3],
        (pivot, back, wanted): (Vec3, Vec3, f32),
        cut: bool,
        dt: f32,
    ) -> Vec3 {
        let back = self.duck_under(world, (pivot, back, wanted), cut, dt);
        let straight = world.sight(pivot, back, wanted);
        let mut foreseen = wanted;
        for (yaw, pitch, weight) in FEELERS {
            // What it lies under is above it, that is no news.
            if pitch > 0.0 && self.duck > LOW {
                continue;
            }
            let along = Quat::from_rotation_y(yaw) * raised(back, pitch);
            let sight = world.sight(pivot, along, wanted);
            if !sight.is_thin() {
                foreseen = foreseen.min(wanted + (sight.near - wanted) * weight);
            }
        }
        let shown = cover::in_sight(world, points, pivot, back, straight.near);
        let hidden = shown < straight.near - 0.01;
        self.covered = if hidden {
            (self.covered + dt).min(MEMORY)
        } else {
            (self.covered - dt).max(0.0)
        };
        if hidden && (cut || self.covered > NOTICE) {
            foreseen = foreseen.min(shown);
        }
        self.settle(straight, foreseen, wanted, cut, dt);
        back
    }

    /// Lays the arm lower while that gets it out from under something.
    fn duck_under(
        &mut self,
        world: Surroundings,
        (pivot, back, wanted): (Vec3, Vec3, f32),
        cut: bool,
        dt: f32,
    ) -> Vec3 {
        let wish = world.duck(pivot, back, wanted);
        self.low = if wish > 0.0 { self.low + dt } else { 0.0 };
        if cut {
            self.duck = wish;
        } else if wish == 0.0 || self.low > NOTICE {
            // A bar that flies by overhead is not worth a nod.
            self.duck += (wish - self.duck) * ease(DUCK_RATE, dt);
        }
        raised(back, -self.duck)
    }

    /// The decision, apart from the sweeps: `foreseen` is the length the side sweeps ask for.
    fn settle(&mut self, straight: Sight, foreseen: f32, wanted: f32, cut: bool, dt: f32) {
        let blocked = straight.near < wanted - 1e-3;
        let goal = straight.near.min(foreseen);
        if !blocked {
            self.hidden = (self.hidden - dt * PATIENCE / RECOVERY).max(0.0);
        }
        // A little room behind the lens is as good as all of it. Once it backs out it goes on,
        // until something pushes it in again.
        let moving = self.free > OUT_DELAY;
        let gap = if moving { -0.01 } else { WORTH_MOVING };
        if blocked && goal < self.length + gap {
            self.free = 0.0;
        } else {
            self.free += dt;
        }
        if cut {
            self.length = goal;
            self.hidden = 0.0;
            self.free = 0.0;
            return;
        }
        // On the far side of something thin the camera may stay for a while. On the near side it
        // stays in front: moving out would take it through the post.
        let beyond = straight.far.is_some_and(|far| self.length >= far - 0.05);
        if blocked && beyond && straight.is_thin() && self.hidden < PATIENCE {
            self.hidden += dt;
            return;
        }
        if goal < self.length {
            self.length += (goal - self.length) * ease(IN_RATE, dt);
        } else if self.free > OUT_DELAY {
            self.length += (goal - self.length) * ease(OUT_RATE, dt);
        }
        // Whatever else happens, the lens is never inside or behind something solid.
        self.length = self.length.min(straight.near);
    }
}

/// How far the lens has to rise to look over other cars that drive below it, so that a big rig on
/// your bumper does not swallow the camera.
pub fn over_cars<'a>(
    eye: Vec3,
    cars: impl Iterator<Item = (&'a Transform, &'static ShellSpec)>,
) -> f32 {
    cars.map(|(at, spec)| {
        let local = at.rotation.inverse() * (eye - at.translation);
        let outside = Vec2::new(
            (local.x.abs() - spec.size.x / 2.0).max(0.0),
            (local.z.abs() - spec.size.z / 2.0).max(0.0),
        )
        .length();
        let top = spec.size.y.max(spec.primary_mount.y + spec.mount_scale) + OVER_ROOF;
        // Only from above: a car on the shelf overhead does not matter.
        if local.y < -2.0 {
            return 0.0;
        }
        (top - local.y).max(0.0) * (1.0 - smooth(0.0, 4.5, outside))
    })
    .fold(0.0, f32::max)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use core_sim::layers::world_layers;

    const DT: f32 = 1.0 / 60.0;
    const CLEAR: f32 = 13.0;

    fn open() -> Sight {
        Sight {
            near: CLEAR,
            far: None,
        }
    }

    fn post(near: f32, far: f32) -> Sight {
        Sight {
            near,
            far: Some(far),
        }
    }

    fn at_rest() -> Boom {
        Boom {
            length: CLEAR,
            ..default()
        }
    }

    #[test]
    fn a_post_that_flies_by_is_ignored() {
        let mut boom = at_rest();
        for _ in 0..12 {
            boom.settle(post(6.0, 9.0), CLEAR, CLEAR, false, DT);
            assert_eq!(boom.length, CLEAR);
        }
        for _ in 0..30 {
            boom.settle(open(), CLEAR, CLEAR, false, DT);
        }
        assert!(boom.length > CLEAR - 0.01);
    }

    #[test]
    fn a_post_that_stays_brings_the_camera_in_front_and_keeps_it_there() {
        let mut boom = at_rest();
        for _ in 0..40 {
            boom.settle(post(6.0, 9.0), CLEAR, CLEAR, false, DT);
            let inside = boom.length > 6.01 && boom.length < 8.94;
            assert!(!inside, "the lens is in the post at {}", boom.length);
        }
        assert!(boom.length <= 6.0);
        for _ in 0..200 {
            boom.settle(post(6.0, 9.0), CLEAR, CLEAR, false, DT);
            assert!(boom.length <= 6.0, "went back through it");
        }
        // It backs out smoothly once the sight is free.
        let mut last = boom.length;
        for _ in 0..240 {
            boom.settle(open(), CLEAR, CLEAR, false, DT);
            assert!(boom.length >= last && boom.length - last < 0.35);
            last = boom.length;
        }
        assert!(last > CLEAR - 0.1);
    }

    #[test]
    fn a_wall_pulls_in_at_once_and_a_corner_ahead_of_time() {
        let mut boom = at_rest();
        let wall = Sight {
            near: 4.0,
            far: None,
        };
        boom.settle(wall, 4.0, CLEAR, false, DT);
        assert_eq!(boom.length, 4.0);

        let mut boom = at_rest();
        for _ in 0..30 {
            boom.settle(open(), 7.0, CLEAR, false, DT);
        }
        assert!(boom.length < 7.2, "saw the corner coming: {}", boom.length);
    }

    /// A small world of solid boxes: centre and size.
    pub fn world(boxes: &[(Vec3, Vec3)]) -> App {
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            bevy::asset::AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            PhysicsPlugins::default(),
        ));
        for (center, size) in boxes {
            app.world_mut().spawn((
                RigidBody::Static,
                Collider::cuboid(size.x, size.y, size.z),
                Transform::from_translation(*center),
                world_layers(),
            ));
        }
        app.finish();
        app.cleanup();
        for _ in 0..3 {
            app.update();
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        app
    }

    fn arm(app: &mut App, pivot: Vec3, back: Vec3, frames: usize) -> (f32, Vec3) {
        app.world_mut()
            .run_system_once(move |space: Space| {
                let world = Surroundings { space: &space };
                let mut boom = Boom::default();
                let points = [pivot];
                let mut along = boom.update(world, &points, (pivot, back, CLEAR), true, DT);
                for _ in 0..frames {
                    along = boom.update(world, &points, (pivot, back, CLEAR), false, DT);
                }
                (boom.length, pivot + along * boom.length)
            })
            .unwrap()
    }

    #[test]
    fn the_lens_stays_clear_of_walls_floors_and_ceilings() {
        let floor = (Vec3::new(0.0, -5.0, 0.0), Vec3::new(400.0, 10.0, 400.0));
        let wall = (Vec3::new(0.0, 50.0, 13.0), Vec3::new(400.0, 100.0, 10.0));
        let mut app = world(&[floor, wall]);
        let pivot = Vec3::new(0.0, 4.0, 0.0);
        // The wall is 8 behind the car: the lens stops in front of it.
        let (length, _) = arm(&mut app, pivot, Vec3::Z, 60);
        assert!((length - (8.0 - LENS_RADIUS)).abs() < 0.1, "{length}");
        // Looking up steeply sweeps down to the floor.
        let down = Vec3::new(0.0, -0.8, -0.6);
        let (_, eye) = arm(&mut app, pivot, down, 60);
        assert!(eye.y > LENS_RADIUS - 0.05, "{eye}");
        // Room on every side: the full length.
        let (length, _) = arm(&mut app, pivot, Vec3::NEG_Z, 60);
        assert!((length - CLEAR).abs() < 0.01, "{length}");
    }

    #[test]
    fn the_arm_ducks_under_a_strap_overhead() {
        let floor = (Vec3::new(0.0, -5.0, 0.0), Vec3::new(400.0, 10.0, 400.0));
        let back = Vec3::new(0.0, 0.25, 1.0).normalize();
        // The strap of a slipper, and a shelf without an end.
        let strap = (Vec3::new(0.0, 8.0, 0.0), Vec3::new(30.0, 8.0, 14.0));
        let shelf = (Vec3::new(0.0, 14.0, 0.0), Vec3::new(200.0, 20.0, 200.0));
        for above in [strap, shelf] {
            let mut app = world(&[floor, above]);
            let pivot = app
                .world_mut()
                .run_system_once(|space: Space| {
                    let world = Surroundings { space: &space };
                    world.clear_pivot(Vec3::Y * 1.5, Vec3::Y * 5.0)
                })
                .unwrap();
            assert!(pivot.y < 4.0 - LENS_RADIUS, "below it: {pivot}");
            let (length, eye) = arm(&mut app, pivot, back, 60);
            assert!(length > 0.9 * CLEAR, "{length} long, the lens at {eye}");
            assert!(eye.y > LENS_RADIUS && eye.y < 4.0, "{eye}");
        }
        // With room overhead it lies as it was asked to.
        let mut app = world(&[floor]);
        let (length, eye) = arm(&mut app, Vec3::Y * 4.0, back, 60);
        assert!((length - CLEAR).abs() < 0.01);
        assert!(eye.distance(Vec3::Y * 4.0 + back * CLEAR) < 0.01, "{eye}");
    }

    /// The pivot over a car whose middle is this high.
    fn pivot_from(middle: f32, boxes: &[(Vec3, Vec3)]) -> f32 {
        let mut app = world(boxes);
        app.world_mut()
            .run_system_once(move |space: Space| {
                let world = Surroundings { space: &space };
                world.clear_pivot(Vec3::Y * middle, Vec3::Y * 6.0).y
            })
            .unwrap()
    }

    #[test]
    fn a_low_shelf_pushes_the_pivot_down() {
        let shelf = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(60.0, 2.0, 60.0));
        let pivot = pivot_from(1.0, &[shelf]);
        assert!((pivot - (4.0 - LENS_RADIUS)).abs() < 0.1, "{pivot}");
    }

    #[test]
    fn a_car_that_sinks_into_the_rug_does_not_pull_the_view_down() {
        let rug = (Vec3::new(0.0, -0.5, 0.0), Vec3::new(400.0, 1.0, 400.0));
        for middle in [0.5, 0.1, -0.2] {
            let pivot = pivot_from(middle, &[rug]);
            assert!((pivot - 6.0).abs() < 1e-3, "{middle}: {pivot}");
        }
        // The shelf overhead still counts.
        let shelf = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(60.0, 2.0, 60.0));
        let pivot = pivot_from(0.1, &[rug, shelf]);
        assert!((pivot - (4.0 - LENS_RADIUS)).abs() < 0.1, "{pivot}");
    }

    #[test]
    fn the_lens_uses_the_room_a_wall_gives_back() {
        let wall = |near| Sight { near, far: None };
        let mut boom = Boom::default();
        boom.settle(wall(2.5), CLEAR, CLEAR, true, DT);
        // The car drives off from the wall. There is less room than the camera wants for a while.
        let mut near = 2.5;
        for frame in 0..60 {
            near += 0.15;
            let before = boom.length;
            boom.settle(wall(near), CLEAR, CLEAR, false, DT);
            assert!(boom.length >= before && boom.length <= near, "{frame}");
            assert!(boom.length - before < 0.3, "{frame}: no jump");
        }
        assert!(near < CLEAR - 1.0 && boom.length > 6.0, "{}", boom.length);
        // A fence behind it does not make the lens pump.
        let mut boom = Boom::default();
        boom.settle(wall(5.0), CLEAR, CLEAR, true, DT);
        for frame in 0..120 {
            let near = if frame % 6 == 0 { 5.0 } else { 9.0 };
            boom.settle(wall(near), CLEAR, CLEAR, false, DT);
            assert!(boom.length < 5.05, "{frame}: {}", boom.length);
        }
    }

    #[test]
    fn the_lens_rises_over_a_rig_on_the_bumper() {
        let rig = Transform::from_xyz(0.0, 0.0, 14.0);
        let spec = Shell::Longhaul.spec();
        let lift = |eye| over_cars(eye, [(&rig, spec)].into_iter());
        let inside = Vec3::new(0.0, 4.5, 12.0);
        assert!(inside.y + lift(inside) > spec.size.y + 0.9);
        assert_eq!(lift(Vec3::new(30.0, 4.5, 12.0)), 0.0);
        assert_eq!(lift(Vec3::new(0.0, 20.0, 12.0)), 0.0);
        assert_eq!(lift(Vec3::new(0.0, -8.0, 12.0)), 0.0);
    }
}
