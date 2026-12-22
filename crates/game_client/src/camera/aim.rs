//! What the crosshair is on, and where the gun has to point to hit it.
//!
//! The crosshair is the middle of the picture. The camera sits above and behind the gun, so the two
//! see things from different places: the gun is turned towards the *point* that the middle of the
//! picture shows, not along the view. When something stands between the gun and that point, the
//! shot will hit it, and [`Aim::blocked`] says where. Cannon shells fly in an arc, so they pass over
//! low walls and may fall short. For shots that take their time, [`Aim::lead`] is where to aim to
//! meet the rival nearest to the crosshair.

use super::CameraRig;
use super::assist::{Assist, Mark};
use super::moments::View;
use crate::input::LookInput;
use crate::prefs::ControlPrefs;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use core_sim::combat::aim::{Barrel, aim_point, barrel, effective_range, lob, muzzle_speed};
use core_sim::combat::{CANNON_BLAST, SHELL_GRAVITY};
use core_sim::layers::{shot_filter, sight_filter};
use core_sim::prelude::*;

/// Points nearer to the gun than this are pushed out along the line of sight: the bonnet of a car
/// right in front would otherwise turn the gun sideways.
const NEAREST: f32 = 9.0;
/// Where the line of sight ends when nothing is in the way. Longer than the room.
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
    /// What the middle of the screen shows, in the world.
    pub point: Vec3,
    /// From the gun to that point.
    pub distance: f32,
    /// The vehicle under the crosshair.
    pub target: Option<SlotId>,
    /// What the gun points at right now. Different from `point` while the turret still turns, or
    /// when it cannot turn that far.
    pub gun_point: Vec3,
    /// The gun points where the player looks.
    pub settled: bool,
    /// The shot will not get to `point` but ends here: something is in the way, or a shell falls
    /// short.
    pub blocked: Option<Vec3>,
    /// Only for weapons whose shots take their time, and only while a rival is near the crosshair.
    pub lead: Option<Lead>,
}

/// Turns the view of the player into a direction for the gun.
#[derive(SystemParam)]
pub struct Sights<'w, 's> {
    space: SpatialQuery<'w, 's>,
    rig: Res<'w, CameraRig>,
    view: Res<'w, View>,
    assist: Res<'w, Assist>,
    look: Res<'w, LookInput>,
    prefs: Res<'w, ControlPrefs>,
}

impl Sights<'_, '_> {
    /// Keys and buttons are meant for the player's car.
    pub fn on_own_car(&self) -> bool {
        matches!(*self.view, View::Drive | View::Arrival | View::Off)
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
        let view = self.rig.view();
        let gun = barrel(shell, &Turret::default(), position, rotation).pivot;
        let line = LineOfSight {
            eye: self.rig.eye_from(position),
            view,
            skip: self.rig.length(),
        };
        let seen = line.look(&self.space, own);
        let wanted = (line.at_least(gun, seen.depth) - gun).normalize_or(view);
        Some(if self.look.by_stick && self.prefs.aim_assist {
            self.assist.nudge(gun, wanted)
        } else {
            wanted
        })
    }
}

/// The ray through the middle of the picture.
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

impl LineOfSight {
    fn look(&self, space: &SpatialQuery, own: Entity) -> Seen {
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
        // Where the line of sight leaves a ball of this size around the gun.
        let root = along * along - offset.length_squared() + NEAREST * NEAREST;
        let leaves = if root > 0.0 { root.sqrt() - along } else { 0.0 };
        self.eye + self.view * depth.max(leaves)
    }

    /// Angle between the middle of the picture and the outline of a ball.
    fn gap(&self, centre: Vec3, radius: f32) -> f32 {
        let offset = centre - self.eye;
        let outline = (radius / offset.length().max(1.0)).atan();
        (self.view.angle_between(offset) - outline).max(0.0)
    }
}

/// A car that somebody might want to hit.
#[derive(Clone, Copy, Debug)]
struct Rival {
    entity: Entity,
    slot: SlotId,
    centre: Vec3,
    radius: f32,
    velocity: Vec3,
}

/// The rival nearest to the crosshair that the driver can see.
fn mark_rival(
    line: &LineOfSight,
    rivals: impl Iterator<Item = Rival>,
    last: Option<SlotId>,
    visible: impl Fn(&Rival) -> bool,
) -> Option<Rival> {
    let mut found: Vec<(f32, Rival)> = rivals
        .filter(|r| r.centre.distance(line.eye) < MARK_RANGE)
        .map(|r| {
            let hold = if Some(r.slot) == last { MARK_HOLD } else { 0.0 };
            (line.gap(r.centre, r.radius) - hold, r)
        })
        .filter(|(gap, _)| *gap < MARK_CONE)
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.into_iter().map(|(_, r)| r).find(visible)
}

/// Where to aim to hit the rival with a shot that takes its time. `None` for shots that arrive at
/// once, and for those that do not get there.
fn lead_of(weapon: PrimaryWeapon, shell: Shell, muzzle: Vec3, rival: &Rival) -> Option<Lead> {
    let speed = muzzle_speed(weapon, shell)?;
    let point = aim_point(weapon, shell, muzzle, rival.centre, rival.velocity);
    let distance = muzzle.distance(point);
    (distance < effective_range(weapon, shell)).then_some(Lead {
        slot: rival.slot,
        point,
        seconds: distance / speed,
    })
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

type Own<'a> = (Entity, &'a Vehicle, &'a Loadout, &'a Transform, &'a Turret);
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
    space: SpatialQuery,
    rig: Res<CameraRig>,
    view: Res<View>,
    config: Res<MatchConfig>,
    own: Query<Own, With<LocalVehicle>>,
    others: Query<Other, Without<LocalVehicle>>,
    seats: Query<&Combatant>,
    mut last: Local<Option<SlotId>>,
    mut assist: ResMut<Assist>,
    mut aim: ResMut<Aim>,
) {
    let (true, Ok((entity, vehicle, loadout, body, turret))) = (view.is_driving(), own.single())
    else {
        aim.set_if_neq(Aim::default());
        *assist = Assist::default();
        return;
    };
    let Barrel {
        pivot: gun,
        muzzle,
        direction: now,
    } = barrel(vehicle.shell, turret, body.translation, body.rotation);
    let line = LineOfSight {
        eye: rig.eye,
        view: rig.view(),
        skip: rig.length(),
    };
    let seen = line.look(&space, entity);
    let point = line.at_least(gun, seen.depth);
    let distance = gun.distance(point);

    let filter = shot_filter().with_excluded_entities([entity]);
    let shoot = |from: Vec3, toward: Vec3, reach: f32| {
        Dir3::new(toward)
            .ok()
            .and_then(|along| space.cast_ray(from, along, reach, true, &filter))
    };
    let wanted = (point - gun).normalize_or(line.view);
    let speed = muzzle_speed(loadout.primary, vehicle.shell);
    let blocked = match (loadout.primary, speed) {
        (PrimaryWeapon::Mortar, Some(speed)) => {
            let reach = effective_range(loadout.primary, vehicle.shell).min(distance);
            let from = gun + wanted * gun.distance(muzzle);
            let velocity = lob(vehicle.shell, from, gun + wanted * reach, body.rotation) * speed;
            end_of_arc(from, velocity, |from, toward, reach| {
                shoot(from, toward, reach).map(|hit| hit.distance)
            })
            .filter(|end| end.distance(point) > CANNON_BLAST * ARC_SLACK)
        }
        _ => shoot(gun, wanted, distance)
            .filter(|hit| hit.distance < distance - SLACK && Some(hit.entity) != seen.entity)
            .map(|hit| gun + wanted * hit.distance),
    };
    let gun_reach = shoot(gun, now, FARTHEST).map_or(FARTHEST, |hit| hit.distance);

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
            let size = car.spec().size;
            Rival {
                entity,
                slot: car.slot,
                centre: at.transform_point(Vec3::Y * size.y * 0.5),
                radius: size.x.max(size.y) * 0.5,
                velocity: velocity.0,
            }
        });
    let visible = |rival: &Rival| {
        let way = rival.centre - rig.pivot;
        Dir3::new(way).is_ok_and(|along| {
            let reach = (way.length() - rival.radius).max(0.1);
            space
                .cast_ray(rig.pivot, along, reach, true, &sight_filter())
                .is_none()
        })
    };
    let rival = mark_rival(&line, rivals, *last, visible);
    *last = rival.map(|r| r.slot);
    let lead = rival.and_then(|r| lead_of(loadout.primary, vehicle.shell, muzzle, &r));
    let mark = rival.map(|r| Mark {
        entity: r.entity,
        point: lead.map_or(r.centre, |l| l.point),
        radius: r.radius,
    });
    assist.update(rig.eye, line.view, mark, rig.cut, time.delta_secs());

    *aim = Aim {
        active: true,
        point,
        distance,
        target: seen
            .entity
            .and_then(|e| others.get(e).ok())
            .map(|(_, car, ..)| car.slot),
        gun_point: gun + now * gun_reach,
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
            centre: Vec3::new(0.0, 2.0, -60.0),
            radius: 2.0,
            velocity: Vec3::X * 50.0,
        };
        let muzzle = Vec3::new(0.0, 3.0, 0.0);
        let lead = |weapon| lead_of(weapon, Shell::BigGulch, muzzle, &rival);
        assert_eq!(lead(PrimaryWeapon::RailZapper), None);
        for weapon in [PrimaryWeapon::Mortar, PrimaryWeapon::SawLauncher] {
            let lead = lead(weapon).unwrap();
            let met = rival.centre + rival.velocity * lead.seconds;
            assert!(met.distance(lead.point) < 1.5, "{weapon:?}: {lead:?}");
        }
        let far = Rival {
            centre: Vec3::Z * -2000.0,
            ..rival
        };
        assert_eq!(
            lead_of(PrimaryWeapon::Mortar, Shell::BigGulch, muzzle, &far),
            None
        );
    }

    #[test]
    fn a_shell_goes_over_a_low_wall_and_into_a_high_one() {
        let (shell, from) = (Shell::Dustmite, Vec3::new(0.0, 2.0, 0.0));
        let goal = Vec3::new(0.0, 0.0, -90.0);
        let speed = muzzle_speed(PrimaryWeapon::Mortar, shell).unwrap();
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
