//! What the crosshair is on, and where the gun has to point to hit it.
//!
//! The crosshair marks the *aim line*, which meets the picture above its middle. The camera sits
//! above and behind the gun, so the two see things from different places: the gun is turned towards
//! the *point* that the aim line hits, not along it. When something stands between the gun and that
//! point, the shot will hit it, and [`Aim::blocked`] says where. Cannon shells fly in an arc, so they
//! pass over low walls and may fall short. For shots that take their time, [`Aim::lead`] is where to
//! aim to meet the rival nearest to the crosshair.
//!
//! Close is good enough: a rival right beside the crosshair gets the gun all to itself, whether the
//! hand is on a mouse or a stick ([`Gun::hold`]). The view stays where the driver turned it.

use super::CameraRig;
use super::assist::{Assist, Mark, pull};
use super::moments::View;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use client_base::prefs::{ControlPrefs, DrivePrefs};
use core_sim::combat::aim::{Barrel, aim_point, barrel, effective_range, lob, muzzle_speed};
use core_sim::combat::{CANNON_BLAST, SHELL_GRAVITY};
use core_sim::layers::{shot_filter, sight_filter};
use core_sim::prelude::*;

/// Points nearer to the gun than this are pushed out along the aim line: the bonnet of a car
/// right in front would otherwise turn the gun sideways.
const NEAREST: f32 = 9.0;
/// Where the aim line ends when nothing is in the way. Longer than the room.
const FARTHEST: f32 = 700.0;
/// A shot may end this far short of the point and still count as arriving. A shell may miss it by
/// this share of its blast.
const SLACK: f32 = 1.6;
const ARC_SLACK: f32 = 0.4;
/// The gun is on target when it points this close to the right direction, radians.
const SETTLED: f32 = 0.018;
/// The arc of a shell is checked in straight pieces of this many seconds, at most so many.
const ARC_STEP: f32 = 0.07;
const ARC_STEPS: u32 = 48;
/// Rivals further from the crosshair than this (radians) or further away are not marked.
const MARK_CONE: f32 = 0.30;
const MARK_RANGE: f32 = 240.0;
/// The marked rival keeps the mark until another one is closer to the crosshair by this much.
const MARK_HOLD: f32 = 0.04;
/// A rival who has more than this share of the gun is the one it shoots at.
const HELD: f32 = 0.5;
/// How far over the muzzle a car has to stand for a cannon to aim at its middle, not at its wheels.
const OVERHEAD: f32 = 1.0;

/// Where to aim so that a slow shot meets a moving rival.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub struct Lead {
    pub slot: SlotId,
    /// Aim here.
    pub point: Vec3,
    /// How long the shot flies.
    pub seconds: f32,
}

/// The aim of the local player, for the crosshair. Written every frame after the camera has moved.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Resource)]
pub struct Aim {
    /// There is a car to aim with and the camera is on it. Otherwise hide the crosshair.
    pub active: bool,
    /// Where the crosshair is in the picture, right and up from the middle, as seen on a pane one
    /// unit in front of the lens.
    pub sight: Vec2,
    /// What the crosshair is on, in the world.
    pub point: Vec3,
    /// From the gun to that point.
    pub distance: f32,
    /// The vehicle under the crosshair.
    pub target: Option<SlotId>,
    /// The rival beside the crosshair that the gun goes to by itself.
    pub held: Option<SlotId>,
    /// What the gun points at right now. Different from `point` while the turret still turns, or
    /// when it cannot turn that far.
    pub gun_point: Vec3,
    /// The gun points where it should: at that point, or at the rival it goes to.
    pub settled: bool,
    /// The shot will not get there but ends here: something is in the way, or a shell falls short.
    pub blocked: Option<Vec3>,
    /// Only for weapons whose shots take their time, and only while a rival is near the crosshair.
    pub lead: Option<Lead>,
}

/// How strongly the gun goes to a rival by itself, 0 for not at all.
fn help(prefs: &ControlPrefs, drive: &DrivePrefs) -> f32 {
    if prefs.aim_assist {
        drive.aim_help
    } else {
        0.0
    }
}

/// Somebody else's car, where the simulation has it.
type Foe<'a> = (&'a Vehicle, &'a Position, &'a Rotation, &'a LinearVelocity);

/// Turns the view of the player into a direction for the gun.
#[derive(SystemParam)]
pub struct Sights<'w, 's> {
    space: Space<'w, 's>,
    rig: Res<'w, CameraRig>,
    view: Res<'w, View>,
    assist: Res<'w, Assist>,
    prefs: Res<'w, ControlPrefs>,
    drive: Res<'w, DrivePrefs>,
    guns: Query<'w, 's, (&'static Loadout, &'static PrimaryState), With<LocalVehicle>>,
    rivals: Query<'w, 's, Foe<'static>, Without<LocalVehicle>>,
    sentries: Query<'w, 's, (), With<Sentry>>,
}

impl Sights<'_, '_> {
    /// Keys and buttons are meant for the player's car.
    pub fn on_own_car(&self) -> bool {
        matches!(*self.view, View::Drive | View::Arrival | View::Off)
    }

    /// Where the player looks, for the nose of a flying car: yaw, pitch, and whether the view steers at
    /// the moment. `None` when nobody does.
    pub fn heading(&self) -> Option<(f32, f32, bool)> {
        matches!(*self.view, View::Drive).then_some((
            self.rig.yaw,
            self.rig.pitch - self.rig.rest,
            !self.rig.free,
        ))
    }

    /// Direction the gun has to point in, for a car at this place. `own` is that car. `None` when
    /// the player does not aim, so that the gun stays as it is.
    pub fn gun_direction(
        &self,
        own: Entity,
        shell: Shell,
        position: Vec3,
        rotation: Quat,
    ) -> Option<Vec3> {
        match *self.view {
            View::Drive => {}
            // Straight ahead, for want of anybody who aims.
            View::Off | View::Arrival => return Some(rotation * Vec3::NEG_Z),
            _ => return None,
        }
        let line = LineOfSight {
            eye: self.rig.eye_from(position),
            view: self.rig.view(),
            skip: self.rig.length(),
        };
        let mount = barrel(shell, &Turret::default(), position, rotation);
        let seen = line.look(&self.space, own);
        let point = line.at_least(mount.pivot, seen.depth);
        let aimed = (point - mount.pivot).normalize_or(line.view);
        let hold = self.hold(own, shell, &mount, &line, &seen, aimed);
        Some(hold.map_or(aimed, |h| h.direction))
    }

    /// What the marked rival makes of the direction the driver aims in.
    fn hold(
        &self,
        own: Entity,
        shell: Shell,
        mount: &Barrel,
        line: &LineOfSight,
        seen: &Seen,
        aimed: Vec3,
    ) -> Option<Hold> {
        if seen.on(|e| self.sentries.contains(e)) {
            return None;
        }
        let marked = self.assist.marked()?;
        let (car, at, turned, velocity) = self.rivals.get(marked).ok()?;
        let rival = Rival::of(marked, car, at.0, turned.0, velocity.0);
        let (loadout, state) = self.guns.get(own).ok()?;
        let gun = Gun::of(loadout.primary, shell, state, mount);
        let help = help(&self.prefs, &self.drive);
        gun.hold(line, aimed, &rival, seen.entity, help)
    }
}

/// The aim line: the ray through the crosshair.
#[derive(Clone, Copy, Debug)]
struct LineOfSight {
    eye: Vec3,
    /// Unit length.
    view: Vec3,
    /// What is nearer than this lies between the camera and the car and does not count.
    skip: f32,
}

struct Seen {
    depth: f32,
    entity: Option<Entity>,
}

impl Seen {
    fn on(&self, what: impl FnOnce(Entity) -> bool) -> bool {
        self.entity.is_some_and(what)
    }
}

impl LineOfSight {
    fn look(&self, space: &Space, own: Entity) -> Seen {
        let filter = shot_filter().with_excluded_entities([own]);
        let start = self.eye + self.view * self.skip;
        let hit = Dir3::new(self.view)
            .ok()
            .and_then(|along| space.cast_ray(start, along, FARTHEST, true, &filter));
        Seen {
            depth: self.skip + hit.map_or(FARTHEST, |h| h.distance),
            entity: hit.map(|h| h.entity),
        }
    }

    /// The point at `depth`, or further out if that is too close to the gun to aim at.
    fn at_least(&self, gun: Vec3, depth: f32) -> Vec3 {
        let offset = self.eye - gun;
        let along = offset.dot(self.view);
        // Where the aim line leaves a ball of this size around the gun.
        let root = along * along - offset.length_squared() + NEAREST * NEAREST;
        let leaves = if root > 0.0 { root.sqrt() - along } else { 0.0 };
        self.eye + self.view * depth.max(leaves)
    }

    /// Angle between the crosshair and the outline of a ball.
    fn gap(&self, centre: Vec3, radius: f32) -> f32 {
        let offset = centre - self.eye;
        let outline = (radius / offset.length().max(1.0)).atan();
        (self.view.angle_between(offset) - outline).max(0.0)
    }

    /// The same for a ball that rolls from one place to another, where it comes closest. A driver
    /// may aim at the car or ahead of it, both are meant for it.
    fn gap_along(&self, from: Vec3, to: Vec3, radius: f32) -> f32 {
        let beside = |place: Vec3| (place - self.eye).reject_from_normalized(self.view);
        let (start, way) = (beside(from), beside(to) - beside(from));
        let closest = -start.dot(way) / way.length_squared().max(1e-6);
        self.gap(from.lerp(to, closest.clamp(0.0, 1.0)), radius)
    }
}

/// A car that somebody might want to hit.
#[derive(Clone, Copy, Debug)]
struct Rival {
    entity: Entity,
    slot: SlotId,
    /// On the ground under its middle.
    feet: Vec3,
    centre: Vec3,
    radius: f32,
    velocity: Vec3,
}

impl Rival {
    fn of(entity: Entity, car: &Vehicle, at: Vec3, turned: Quat, velocity: Vec3) -> Self {
        let size = car.spec().size;
        Self {
            entity,
            slot: car.slot,
            feet: at,
            centre: at + turned * Vec3::Y * (size.y * 0.5),
            radius: size.x.max(size.y) * 0.5,
            velocity,
        }
    }
}

/// The rival nearest to the crosshair that the driver can see. `gap` is how far off one is.
fn mark_rival(
    eye: Vec3,
    rivals: impl Iterator<Item = Rival>,
    last: Option<SlotId>,
    gap: impl Fn(&Rival) -> f32,
    visible: impl Fn(&Rival) -> bool,
) -> Option<Rival> {
    let mut found: Vec<(f32, Rival)> = rivals
        .filter(|r| r.centre.distance(eye) < MARK_RANGE)
        .map(|r| {
            let hold = if Some(r.slot) == last { MARK_HOLD } else { 0.0 };
            (gap(&r) - hold, r)
        })
        .filter(|(gap, _)| *gap < MARK_CONE)
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, r)| r).find(visible)
}

/// Where to aim to hit the rival with a shot that takes its time. `None` for shots that arrive at
/// once, and for those that do not get there.
fn lead_of(
    weapon: PrimaryWeapon,
    shell: Shell,
    charge: f32,
    muzzle: Vec3,
    rival: &Rival,
) -> Option<Lead> {
    let speed = muzzle_speed(weapon, shell, charge)?;
    // A cannon throws its shell at the first thing along the barrel. Ahead of a car that is the
    // ground it will be on. Aimed at its middle, it would be whatever is far beyond.
    let above = rival.feet.y > muzzle.y + OVERHEAD;
    let goal = if weapon == PrimaryWeapon::Mortar && !above {
        rival.feet
    } else {
        rival.centre
    };
    let point = aim_point(weapon, shell, charge, muzzle, goal, rival.velocity);
    let distance = muzzle.distance(point);
    (distance < effective_range(weapon, shell)).then_some(Lead {
        slot: rival.slot,
        point,
        seconds: distance / speed,
    })
}

/// The gun of the local player.
#[derive(Clone, Copy, Debug)]
struct Gun {
    weapon: PrimaryWeapon,
    shell: Shell,
    /// How far it is charged, which decides how fast a blade flies. One at rest counts as full.
    charge: f32,
    /// What it turns around, and how far from there the muzzle is.
    pivot: Vec3,
    length: f32,
}

/// What a rival close to the crosshair does to the gun.
#[derive(Clone, Copy, Debug)]
struct Hold {
    /// Where the gun has to point. Unit length.
    direction: Vec3,
    /// Where the shot meets the rival.
    point: Vec3,
    /// How much of the way from the crosshair to that point the gun goes: 1 is all of it.
    share: f32,
}

impl Gun {
    fn of(weapon: PrimaryWeapon, shell: Shell, state: &PrimaryState, mount: &Barrel) -> Self {
        Self {
            weapon,
            shell,
            charge: if state.charge > 0.0 {
                state.charge
            } else {
                1.0
            },
            pivot: mount.pivot,
            length: mount.pivot.distance(mount.muzzle),
        }
    }

    /// Its shots arrive at once.
    fn instant(&self) -> bool {
        muzzle_speed(self.weapon, self.shell, self.charge).is_none()
    }

    /// [`lead_of`] for a gun that points at the rival.
    fn lead(&self, rival: &Rival) -> Option<Lead> {
        let toward = (rival.centre - self.pivot).normalize_or_zero();
        let muzzle = self.pivot + toward * self.length;
        lead_of(self.weapon, self.shell, self.charge, muzzle, rival)
    }

    /// Where a shot meets the rival.
    fn meets(&self, rival: &Rival) -> Vec3 {
        self.lead(rival).map_or(rival.centre, |lead| lead.point)
    }

    /// Turns to the rival by itself when the crosshair is close, as far as `help` allows. `aimed` is
    /// where the driver points the gun and `under` what the crosshair is on.
    fn hold(
        &self,
        line: &LineOfSight,
        aimed: Vec3,
        rival: &Rival,
        under: Option<Entity>,
        help: f32,
    ) -> Option<Hold> {
        // On the rival, shots that arrive at once go right where the driver aims: at a wheel, say.
        if self.instant() && under == Some(rival.entity) {
            return None;
        }
        let point = if self.instant() {
            rival.centre
        } else {
            self.lead(rival)?.point
        };
        if self.pivot.distance(point) > effective_range(self.weapon, self.shell) {
            return None;
        }
        let share = pull(line.gap_along(rival.centre, point, rival.radius), help);
        let toward = (point - self.pivot).normalize_or(aimed);
        (share > 0.0).then(|| Hold {
            direction: aimed.slerp(toward, share),
            point,
            share,
        })
    }
}

/// Where a shell that leaves the muzzle with this velocity hits something. `cast` looks along a
/// piece of the way and says how far it is free.
fn end_of_arc(
    from: Vec3,
    velocity: Vec3,
    cast: impl Fn(Vec3, Vec3, f32) -> Option<f32>,
) -> Option<Vec3> {
    let at = |step: u32| {
        let t = step as f32 * ARC_STEP;
        from + velocity * t + Vec3::NEG_Y * (0.5 * SHELL_GRAVITY * t * t)
    };
    (0..ARC_STEPS).find_map(|step| {
        let (start, way) = (at(step), at(step + 1) - at(step));
        let along = way.normalize_or(Vec3::NEG_Y);
        cast(start, along, way.length()).map(|free| start + along * free)
    })
}

type Own<'a> = (
    Entity,
    &'a Vehicle,
    &'a Loadout,
    &'a PrimaryState,
    &'a Transform,
    &'a Turret,
);
type Other<'a> = (
    Entity,
    &'a Vehicle,
    &'a Transform,
    &'a LinearVelocity,
    Has<Ghost>,
);

/// Works out the crosshair of this frame from the drawn positions of everything.
pub(super) fn update_aim(
    time: Res<Time>,
    space: Space,
    rig: Res<CameraRig>,
    view: Res<View>,
    (prefs, drive): (Res<ControlPrefs>, Res<DrivePrefs>),
    config: Res<MatchConfig>,
    own: Query<Own, With<LocalVehicle>>,
    others: Query<Other, Without<LocalVehicle>>,
    sentries: Query<(), With<Sentry>>,
    seats: Query<&Combatant>,
    mut last: Local<Option<SlotId>>,
    mut assist: ResMut<Assist>,
    mut aim: ResMut<Aim>,
) {
    let (true, Ok((entity, vehicle, loadout, state, body, turret))) =
        (view.is_driving(), own.single())
    else {
        aim.set_if_neq(Aim::default());
        *assist = Assist::default();
        return;
    };
    let mount = barrel(vehicle.shell, turret, body.translation, body.rotation);
    let gun = Gun::of(loadout.primary, vehicle.shell, state, &mount);
    let line = LineOfSight {
        eye: rig.eye,
        view: rig.view(),
        skip: rig.length(),
    };
    let seen = line.look(&space, entity);
    let point = line.at_least(gun.pivot, seen.depth);
    let distance = gun.pivot.distance(point);

    let me = seats.iter().find(|s| s.slot == vehicle.slot);
    let friend = |slot: SlotId| {
        me.is_some_and(|me| {
            seats
                .iter()
                .any(|s| s.slot == slot && me.is_ally(s, &config))
        })
    };
    let rivals = others
        .iter()
        .filter(|(_, car, .., ghost)| !ghost && !friend(car.slot))
        .map(|(entity, car, at, velocity, _)| {
            Rival::of(entity, car, at.translation, at.rotation, velocity.0)
        });
    let gap = |rival: &Rival| {
        // Whoever is under the crosshair comes first.
        if seen.entity == Some(rival.entity) {
            return -1.0;
        }
        line.gap_along(rival.centre, gun.meets(rival), rival.radius)
    };
    let visible = |rival: &Rival| {
        let way = rival.centre - rig.pivot;
        Dir3::new(way).is_ok_and(|along| {
            let reach = (way.length() - rival.radius).max(0.1);
            space
                .cast_ray(rig.pivot, along, reach, true, &sight_filter())
                .is_none()
        })
    };
    let rival = mark_rival(line.eye, rivals, *last, gap, visible);
    *last = rival.map(|r| r.slot);
    let lead = rival.and_then(|r| gun.lead(&r));
    let mark = rival.map(|r| Mark {
        entity: r.entity,
        point: lead.map_or(r.centre, |l| l.point),
        radius: r.radius,
    });
    assist.update(rig.eye, line.view, mark, rig.cut, time.delta_secs());

    // Where the shot should go: to the crosshair, or to the rival who has the gun.
    let aimed = (point - gun.pivot).normalize_or(line.view);
    let hold = rival
        .filter(|_| !seen.on(|e| sentries.contains(e)))
        .and_then(|r| gun.hold(&line, aimed, &r, seen.entity, help(&prefs, &drive)));
    let held = hold.filter(|h| h.share > HELD).and(rival);
    let (wanted, reach) = hold.map_or((aimed, distance), |h| {
        let further = gun.pivot.distance(h.point) - distance;
        (h.direction, distance + further * h.share)
    });
    let goal = gun.pivot + wanted * reach;

    let shoot = |from: Vec3, toward: Vec3, reach: f32, filter: &SpatialQueryFilter| {
        Dir3::new(toward)
            .ok()
            .and_then(|along| space.cast_ray(from, along, reach, true, filter))
    };
    // A rival who drives into the shot on the way there is not in the way.
    let passed = [entity].into_iter().chain(held.map(|r| r.entity));
    let clear = shot_filter().with_excluded_entities(passed);
    let speed = muzzle_speed(loadout.primary, vehicle.shell, gun.charge);
    let blocked = match (loadout.primary, speed) {
        (PrimaryWeapon::Mortar, Some(speed)) => {
            let reach = effective_range(loadout.primary, vehicle.shell).min(reach);
            let from = gun.pivot + wanted * gun.length;
            let goal_in_reach = gun.pivot + wanted * reach;
            let velocity = lob(vehicle.shell, from, goal_in_reach, body.rotation) * speed;
            end_of_arc(from, velocity, |from, toward, reach| {
                shoot(from, toward, reach, &clear).map(|hit| hit.distance)
            })
            .filter(|end| end.distance(goal) > CANNON_BLAST * ARC_SLACK)
        }
        _ => shoot(gun.pivot, wanted, reach, &clear)
            .filter(|hit| hit.distance < reach - SLACK)
            // Grazing what the crosshair is on is as good as hitting it.
            .filter(|hit| held.is_some() || Some(hit.entity) != seen.entity)
            .map(|hit| gun.pivot + wanted * hit.distance),
    };
    let now = mount.direction;
    let own_filter = shot_filter().with_excluded_entities([entity]);
    let gun_reach =
        shoot(gun.pivot, now, FARTHEST, &own_filter).map_or(FARTHEST, |hit| hit.distance);

    let along = rig.rotation().inverse() * line.view;
    *aim = Aim {
        active: true,
        sight: along.xy() / (-along.z).max(0.1),
        point,
        distance,
        target: seen
            .entity
            .and_then(|e| others.get(e).ok())
            .map(|(_, car, ..)| car.slot),
        held: held.map(|r| r.slot),
        gun_point: gun.pivot + now * gun_reach,
        settled: now.angle_between(wanted) < SETTLED,
        blocked,
        lead,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slow_shots_are_led_and_instant_ones_are_not() {
        let rival = Rival {
            entity: Entity::PLACEHOLDER,
            slot: SlotId(3),
            feet: Vec3::new(0.0, 0.0, -60.0),
            centre: Vec3::new(0.0, 2.0, -60.0),
            radius: 2.0,
            velocity: Vec3::X * 50.0,
        };
        let muzzle = Vec3::new(0.0, 3.0, 0.0);
        let lead = |weapon| lead_of(weapon, Shell::BigGulch, 1.0, muzzle, &rival);
        assert_eq!(lead(PrimaryWeapon::RailZapper), None);
        // A saw meets the body, a cannon shell comes down under it.
        for (weapon, met) in [
            (PrimaryWeapon::Mortar, rival.feet),
            (PrimaryWeapon::SawLauncher, rival.centre),
        ] {
            let lead = lead(weapon).unwrap();
            let there = met + rival.velocity * lead.seconds;
            assert!(there.distance(lead.point) < 1.5, "{weapon:?}: {lead:?}");
        }
        // The ground under somebody high up on a shelf cannot be seen from down here.
        let shelf = Vec3::Y * 20.0;
        let above = Rival {
            feet: rival.feet + shelf,
            centre: rival.centre + shelf,
            ..rival
        };
        let lead = lead_of(PrimaryWeapon::Mortar, Shell::BigGulch, 1.0, muzzle, &above);
        assert!(lead.unwrap().point.y > above.feet.y + 1.0);
        let far = Rival {
            feet: Vec3::Z * -2000.0,
            centre: Vec3::Z * -2000.0,
            ..rival
        };
        assert_eq!(
            lead_of(PrimaryWeapon::Mortar, Shell::BigGulch, 1.0, muzzle, &far),
            None
        );
    }

    #[test]
    fn a_rival_beside_the_crosshair_gets_the_gun_to_itself() {
        let rival = Rival {
            entity: Entity::PLACEHOLDER,
            slot: SlotId(3),
            feet: Vec3::new(0.0, 0.0, -45.0),
            centre: Vec3::new(0.0, 1.5, -45.0),
            radius: 1.5,
            velocity: Vec3::X * 30.0,
        };
        // The gun is below the lens and in front of it.
        let eye = Vec3::new(0.0, 10.0, 16.0);
        let gun = |weapon| Gun {
            weapon,
            shell: Shell::BigGulch,
            // Hardly charged: the slower the blade, the further ahead it has to go.
            charge: 0.0,
            pivot: Vec3::new(0.0, 5.0, 0.0),
            length: 2.0,
        };
        let look = |view: Vec3| LineOfSight {
            eye,
            view,
            skip: 16.0,
        };
        // The crosshair is this far beside the outline, on the side where the rival comes from.
        let hold = |weapon, off: f32, under, help| {
            let way = rival.centre - eye;
            let outline = (rival.radius / way.length()).atan();
            let line = look(Quat::from_rotation_y(off + outline) * way.normalize());
            let gun = gun(weapon);
            let aimed = (line.eye + line.view * 90.0 - gun.pivot).normalize();
            gun.hold(&line, aimed, &rival, under, help)
        };
        let rail = |off, under, help| hold(PrimaryWeapon::RailZapper, off, under, help);
        let held = rail(0.05, None, 1.0).unwrap();
        assert_eq!(held.share, 1.0);
        // It points there from where the gun is. The lens looks down more steeply.
        let way = rival.centre - gun(PrimaryWeapon::RailZapper).pivot;
        assert!(held.direction.angle_between(way) < 2e-3);
        assert!(held.direction.angle_between(rival.centre - eye) > 0.03);
        // The help fades away further out, and the setting makes it reach further or not at all.
        let part = rail(0.095, None, 1.0).unwrap().share;
        assert!((0.2..0.8).contains(&part), "{part}");
        assert!(rail(0.2, None, 1.0).is_none());
        assert_eq!(rail(0.12, None, 2.0).unwrap().share, 1.0);
        assert!(rail(0.02, None, 0.0).is_none());
        // On the rival the driver picks the spot, but a saw has to go ahead of it even then.
        let under = Some(rival.entity);
        assert!(rail(0.0, under, 1.0).is_none());
        let saw = hold(PrimaryWeapon::SawLauncher, 0.0, under, 1.0).unwrap();
        let ahead = saw.point.x - rival.centre.x;
        assert!(saw.share == 1.0 && (4.0..10.0).contains(&ahead), "{ahead}");
        // Whoever aims ahead by hand means the same rival.
        let line = look((saw.point - eye).normalize());
        assert!(line.gap(rival.centre, rival.radius) > 0.02);
        assert_eq!(line.gap_along(rival.centre, saw.point, rival.radius), 0.0);
        // Out of reach is out of reach.
        assert!(hold(PrimaryWeapon::Torch, 0.05, None, 1.0).is_none());
    }

    #[test]
    fn the_nearest_rival_in_sight_is_marked() {
        let rival = |slot, x: f32| Rival {
            entity: Entity::PLACEHOLDER,
            slot: SlotId(slot),
            feet: Vec3::new(x, 0.0, -60.0),
            centre: Vec3::new(x, 1.5, -60.0),
            radius: 1.5,
            velocity: Vec3::ZERO,
        };
        let line = LineOfSight {
            eye: Vec3::Y * 1.5,
            view: Vec3::NEG_Z,
            skip: 0.0,
        };
        let mark = |last: Option<SlotId>, hidden: Option<SlotId>| {
            let rivals = [rival(1, 6.0), rival(2, -4.0), rival(3, 40.0)].into_iter();
            let gap = |r: &Rival| line.gap(r.centre, r.radius);
            let seen = |r: &Rival| Some(r.slot) != hidden;
            mark_rival(line.eye, rivals, last, gap, seen).map(|r| r.slot.0)
        };
        assert_eq!(mark(None, None), Some(2));
        assert_eq!(mark(None, Some(SlotId(2))), Some(1), "behind a wall");
        // The mark does not flicker between two who are about as close.
        assert_eq!(mark(Some(SlotId(1)), None), Some(1));
        assert_eq!(mark(Some(SlotId(3)), None), Some(2), "far beside it");
    }

    #[test]
    fn a_shell_goes_over_a_low_wall_and_into_a_high_one() {
        let (shell, from) = (Shell::Dustmite, Vec3::new(0.0, 2.0, 0.0));
        let goal = Vec3::new(0.0, 0.0, -90.0);
        let speed = muzzle_speed(PrimaryWeapon::Mortar, shell, 1.0).unwrap();
        let velocity = lob(shell, from, goal, Quat::IDENTITY) * speed;
        // A floor at height 0 and a wall across the way.
        let end = |wall: f32| {
            end_of_arc(from, velocity, |start, along, length| {
                let wall_at = (start.z + 40.0) / -along.z;
                let hits_wall =
                    (0.0..length).contains(&wall_at) && (start + along * wall_at).y < wall;
                let floor_at = -start.y / along.y;
                hits_wall
                    .then_some(wall_at)
                    .or((0.0..length).contains(&floor_at).then_some(floor_at))
            })
            .unwrap()
        };
        assert!(end(3.0).distance(goal) < 1.0, "{}", end(3.0));
        let stopped = end(40.0);
        assert!(
            (stopped.z + 40.0).abs() < 0.1 && stopped.y > 3.0,
            "{stopped}"
        );
    }
}
