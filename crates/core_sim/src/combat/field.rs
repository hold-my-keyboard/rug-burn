//! What a shot, a blade or a blast can run into: vehicles, sentry trailers, props and scenery.
//! Looked up in one place, so that every weapon treats them the same.

use super::rewind::{MAX_REWIND, PoseTrail, ShotSpace, ViewDelay};
use super::roster::Roster;
use super::tuning::SENTRY_HALF;
use super::types::{Health, Sentry};
use crate::arena::{Destructible, PropId, PropKind};
use crate::fx::HitMaterial;
use crate::layers::{shot_filter, sight_filter};
use crate::modes::Ghost;
use crate::space::Space;
use crate::surface::GroundSurface;
use crate::vehicle::{SlotId, Vehicle};
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Filter for the bodies of projectiles and puddles: nothing in [`Field`] can be one of them, so a
/// system may move them while it looks around.
pub type Loose = (
    Without<Vehicle>,
    Without<Sentry>,
    Without<PropId>,
    Without<Collider>,
);

/// Something that fights: a vehicle or a sentry trailer.
#[derive(Clone, Copy, Debug)]
pub struct Machine {
    pub entity: Entity,
    /// The driver, or the owner of a sentry.
    pub slot: SlotId,
    pub sentry: bool,
    /// On the ground, under the middle.
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
    pub mass: f32,
    /// Half the size of its box, which stands on `position`.
    pub half: Vec3,
}

impl Machine {
    pub fn center(&self) -> Vec3 {
        self.position + self.rotation * Vec3::Y * self.half.y
    }

    /// The point of its box that is closest to `point`.
    pub fn nearest(&self, point: Vec3) -> Vec3 {
        let middle = Vec3::Y * self.half.y;
        let local = self.rotation.inverse() * (point - self.position) - middle;
        self.position + self.rotation * (local.clamp(-self.half, self.half) + middle)
    }

    /// Distance from `point` to its box, 0 inside.
    pub fn distance(&self, point: Vec3) -> f32 {
        self.nearest(point).distance(point)
    }

    /// A rough radius, for cones and circles.
    pub fn radius(&self) -> f32 {
        (self.half.x + self.half.y + self.half.z) / 3.0
    }
}

/// What a ray or a blade ran into.
#[derive(Clone, Copy, Debug)]
pub enum Struck {
    Machine(Machine),
    /// `hit_points` is empty for props that do not break.
    Prop {
        hit_points: Option<f32>,
    },
    Scenery,
}

#[derive(Clone, Copy, Debug)]
pub struct Strike {
    pub entity: Entity,
    /// Where the shooter saw the hit: for tracers and sparks.
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
    /// The same spot on the target where the target is now, and the direction of the shot turned
    /// with it: for damage. Different from `point` only for shooters on the network.
    pub target_point: Vec3,
    pub target_direction: Vec3,
    pub what: Struck,
    pub material: HitMaterial,
}

impl Strike {
    /// Whether damage does anything to it.
    pub fn breakable(&self) -> bool {
        !matches!(
            self.what,
            Struck::Scenery | Struck::Prop { hit_points: None }
        )
    }
}

type MachineParts<'a> = (
    Entity,
    &'a Position,
    &'a Rotation,
    &'a LinearVelocity,
    &'a ComputedMass,
    &'a Health,
);

/// Read access to everything a weapon can hit.
#[derive(SystemParam)]
pub struct Field<'w, 's> {
    shots: ShotSpace<'w, 's>,
    pub roster: Roster<'w, 's>,
    vehicles: Query<'w, 's, (&'static Vehicle, MachineParts<'static>), Without<Ghost>>,
    delays: Query<'w, 's, &'static ViewDelay>,
    trails: Query<'w, 's, &'static PoseTrail>,
    sentries: Query<'w, 's, (&'static Sentry, MachineParts<'static>), Without<Vehicle>>,
    props: Query<
        'w,
        's,
        (
            Entity,
            &'static Position,
            Option<&'static ComputedMass>,
            Option<&'static Destructible>,
            Option<&'static PropKind>,
        ),
        With<PropId>,
    >,
    surfaces: Query<'w, 's, &'static GroundSurface>,
}

fn machine(slot: SlotId, half: Vec3, sentry: bool, parts: MachineParts) -> Machine {
    let (entity, position, rotation, velocity, mass, _) = parts;
    Machine {
        entity,
        slot,
        sentry,
        position: position.0,
        rotation: rotation.0,
        velocity: velocity.0,
        mass: mass.value(),
        half,
    }
}

impl Field<'_, '_> {
    /// Everybody still in one piece, sentries included.
    pub fn machines(&self) -> impl Iterator<Item = Machine> {
        self.vehicles().chain(
            self.sentries
                .iter()
                .filter(|(_, m)| m.5.alive())
                .map(|(s, m)| machine(s.owner, SENTRY_HALF, true, m)),
        )
    }

    /// Living vehicles only.
    pub fn vehicles(&self) -> impl Iterator<Item = Machine> {
        self.vehicles
            .iter()
            .filter(|(_, m)| m.5.alive())
            .map(|(v, m)| machine(v.slot, v.spec().size / 2.0, false, m))
    }

    /// Everybody `slot` may shoot at.
    pub fn enemies(&self, slot: SlotId) -> impl Iterator<Item = Machine> {
        self.machines()
            .filter(move |m| self.roster.hostile(slot, m.slot))
    }

    /// The living vehicle in this seat.
    pub fn vehicle_of(&self, slot: SlotId) -> Option<Machine> {
        self.vehicles().find(|m| m.slot == slot)
    }

    pub fn machine(&self, entity: Entity) -> Option<Machine> {
        if let Ok((vehicle, parts)) = self.vehicles.get(entity) {
            return Some(machine(
                vehicle.slot,
                vehicle.spec().size / 2.0,
                false,
                parts,
            ));
        }
        let (sentry, parts) = self.sentries.get(entity).ok()?;
        Some(machine(sentry.owner, SENTRY_HALF, true, parts))
    }

    /// Entity, position, mass and whether it breaks, for every loose arena object.
    pub fn props(&self) -> impl Iterator<Item = (Entity, Vec3, f32, bool)> {
        self.props.iter().map(|(entity, at, mass, breaks, _)| {
            (
                entity,
                at.0,
                mass.map_or(1.0, |m| m.value()),
                breaks.is_some_and(|b| b.hit_points > 0.0),
            )
        })
    }

    /// Plain queries, for what needs no describing.
    pub fn space(&self) -> &Space<'_, '_> {
        self.shots.space()
    }

    /// The first thing on a line, or `None` within `length`.
    pub fn ray(
        &self,
        from: Vec3,
        direction: Vec3,
        length: f32,
        ignore: &[Entity],
    ) -> Option<Strike> {
        let along = Dir3::new(direction).ok()?;
        let filter = shot_filter().with_excluded_entities(ignore.iter().copied());
        let hit = self.space().cast_ray(from, along, length, true, &filter)?;
        let point = from + along * hit.distance;
        Some(self.describe(hit.entity, point, hit.normal, hit.distance, *along))
    }

    /// The same for an instant shot, judged where the shooter saw everybody. The shooter is never
    /// in its own way.
    pub fn shot(
        &self,
        shooter: Entity,
        from: Vec3,
        direction: Vec3,
        length: f32,
        ignore: &[Entity],
    ) -> Option<Strike> {
        let along = Dir3::new(direction).ok()?;
        let filter = shot_filter().with_excluded_entities(ignore.iter().copied());
        let hit = self.shots.cast(shooter, from, along, length, &filter)?;
        Some(Strike {
            target_point: hit.target_point,
            target_direction: hit.target_direction,
            ..self.describe(hit.entity, hit.point, hit.normal, hit.distance, *along)
        })
    }

    /// A machine where this shooter saw it.
    pub fn as_seen_by(&self, shooter: Entity, machine: Machine) -> Machine {
        let delay = self
            .delays
            .get(shooter)
            .map_or(0.0, |d| d.0.clamp(0.0, MAX_REWIND));
        let then = (delay > 0.0)
            .then(|| self.trails.get(machine.entity).ok()?.at(delay))
            .flatten();
        match then {
            Some((position, rotation)) => Machine {
                position,
                rotation,
                ..machine
            },
            None => machine,
        }
    }

    /// The same for a ball of some size.
    pub fn ball(
        &self,
        radius: f32,
        from: Vec3,
        direction: Vec3,
        length: f32,
        ignore: &[Entity],
    ) -> Option<Strike> {
        let along = Dir3::new(direction).ok()?;
        let filter = shot_filter().with_excluded_entities(ignore.iter().copied());
        let hit = self.space().cast_shape(
            &Collider::sphere(radius),
            from,
            Quat::IDENTITY,
            along,
            &ShapeCastConfig::from_max_distance(length),
            &filter,
        )?;
        Some(self.describe(hit.entity, hit.point1, hit.normal1, hit.distance, *along))
    }

    /// Nothing solid between two points. Vehicles do not count as cover.
    pub fn sees(&self, from: Vec3, to: Vec3) -> bool {
        let Ok((along, length)) = Dir3::new_and_length(to - from) else {
            return true;
        };
        self.space()
            .cast_ray(from, along, length, true, &sight_filter())
            .is_none()
    }

    /// How much of a machine a blast at `point` can reach: 1 = nothing in between, 0 = all of it
    /// is behind something solid.
    pub fn exposure(&self, point: Vec3, machine: &Machine) -> f32 {
        let up = machine.rotation * Vec3::Y * machine.half.y * 0.8;
        let center = machine.center();
        let near = center.lerp(machine.nearest(point), 0.8);
        let open = [near, center, center + up]
            .into_iter()
            .filter(|spot| self.sees(point, *spot))
            .count();
        open as f32 / 3.0
    }

    fn describe(
        &self,
        entity: Entity,
        point: Vec3,
        normal: Vec3,
        distance: f32,
        along: Vec3,
    ) -> Strike {
        // A cast that starts inside something has no normal.
        let normal = normal.try_normalize().unwrap_or(-along);
        let (what, material) = if let Some(machine) = self.machine(entity) {
            (Struck::Machine(machine), HitMaterial::Vehicle)
        } else if let Ok((_, _, _, breaks, kind)) = self.props.get(entity) {
            let hit_points = breaks.map(|b| b.hit_points);
            (
                Struck::Prop { hit_points },
                prop_material(kind.copied().unwrap_or_default()),
            )
        } else {
            let surface = self.surfaces.get(entity).copied().unwrap_or_default();
            (Struck::Scenery, surface_material(surface))
        };
        Strike {
            entity,
            point,
            normal,
            distance,
            target_point: point,
            target_direction: along,
            what,
            material,
        }
    }
}

/// What a hit on a prop throws up.
pub fn prop_material(kind: PropKind) -> HitMaterial {
    match kind {
        PropKind::Brick | PropKind::Domino => HitMaterial::Plastic,
        PropKind::Book | PropKind::Cardboard | PropKind::Ball => HitMaterial::Soft,
        PropKind::LetterBlock | PropKind::Marble | PropKind::Pencil | PropKind::SodaCan => {
            HitMaterial::Hard
        }
    }
}

/// What a hit on the ground or the furniture throws up.
pub fn surface_material(surface: GroundSurface) -> HitMaterial {
    use GroundSurface as G;
    match surface {
        G::Carpet | G::Fabric | G::Cardboard | G::Paper => HitMaterial::Soft,
        G::PlasticTrack | G::HardPlastic | G::Rubber => HitMaterial::Plastic,
        _ => HitMaterial::Hard,
    }
}
