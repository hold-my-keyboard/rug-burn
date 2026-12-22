//! Sounds of things that are not vehicles: shells, saws and missiles in the air, burning puddles,
//! sentries, the capture zone.

use super::alarm::{Alarm, quieter};
use super::ears::Place;
use super::stage::{CarSound, Hold, LoopKey, RoomSound, Shot, Stage};
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::bank::Sfx;
use sound_gen::dsp::{clamp01, inverse_lerp, lerp};
use sound_gen::live::{Controls, Patch, TextureControls, TextureId};
use sound_gen::mix::Group;

/// Distances at which a missile that hunts the player is heard as a frantic and as a calm warning.
const DANGER: (f32, f32) = (15.0, 160.0);

fn hum(key: LoopKey, id: TextureId, place: Place, intensity: f32, pitch: f32) -> Hold {
    Hold::new(
        key,
        Patch::Texture(id),
        Controls::Texture(TextureControls { intensity, pitch }),
        Group::Sfx,
        place,
    )
}

pub fn projectiles(
    flying: Query<(
        Entity,
        &Projectile,
        &GlobalTransform,
        Option<&LinearVelocity>,
    )>,
    own: Query<(&Vehicle, &GlobalTransform), With<LocalVehicle>>,
    mut stage: ResMut<Stage>,
) {
    let own = own.single().ok();
    // How near the missiles are that hunt the player, and how loud the warning about them is.
    let mut danger: Option<(f32, f32)> = None;
    for (entity, projectile, at, velocity) in &flying {
        if let Some((me, car)) = own
            && projectile.kind == ProjectileKind::Missile
            && projectile.target == Some(me.slot)
            // Every missile is news of its own, for the first seconds of its flight.
            && let Some(level) = quieter(projectile.age)
        {
            let distance = at.translation().distance(car.translation());
            let (nearest, loudest) = danger.unwrap_or((distance, level));
            danger = Some((nearest.min(distance), loudest.max(level)));
        }
        let velocity = velocity.map_or(Vec3::ZERO, |v| v.0);
        let speed = velocity.length();
        let place = Place::At {
            point: at.translation(),
            velocity,
        };
        let (id, level, pitch) = match projectile.kind {
            ProjectileKind::Shell => (TextureId::ShellFlight, 0.0, lerp(0.7, 1.3, speed / 200.0)),
            ProjectileKind::Saw => (TextureId::SawFlight, 6.0, lerp(0.75, 1.15, speed / 160.0)),
            ProjectileKind::Missile => (TextureId::MissileFlight, 9.0, 1.0),
            ProjectileKind::Mine | ProjectileKind::GlueGlob | ProjectileKind::OilGlob => continue,
        };
        let mut hold = hum(LoopKey::Thing(entity, 0), id, place, 1.0, pitch);
        hold.level = level;
        hold.reach = 24.0;
        hold.priority = 4;
        hold.fade = 0.03;
        stage.hold(hold);
    }
    if let (Some((distance, level)), Some((me, _))) = (danger, own) {
        let near = 1.0 - inverse_lerp(DANGER.0, DANGER.1, distance);
        let mut hold = hum(
            LoopKey::Car(me.slot, CarSound::Warning),
            TextureId::MissileWarning,
            Place::Flat,
            1.0,
            lerp(0.9, 1.6, near),
        );
        hold.group = Group::Ui;
        hold.level = lerp(-4.0, 2.0, near) + level;
        hold.priority = 7;
        hold.fade = 0.02;
        stage.hold(hold);
    }
}

/// The last thing known about a sentry.
#[derive(Clone, Copy, Default)]
pub struct Watch {
    point: Vec3,
    time_left: f32,
    /// It has found somebody.
    found: Alarm,
}

pub fn things(
    time: Res<Time>,
    patches: Query<(Entity, &GroundPatch, &GlobalTransform)>,
    sentries: Query<(Entity, &Sentry, &GlobalTransform)>,
    mut stage: ResMut<Stage>,
    mut watched: Local<EntityHashMap<Watch>>,
) {
    watched.retain(|entity, last| {
        let here = sentries.contains(*entity);
        if !here && last.time_left < 0.5 {
            stage.play(Shot::new(Sfx::SentryExpire, Place::fixed(last.point)));
        }
        here
    });
    for (entity, patch, at) in &patches {
        if patch.burning > 0.0 {
            let size = clamp01(patch.radius / 12.0);
            let dying = clamp01(patch.burning / 0.8);
            let place = Place::fixed(at.translation());
            let mut hold = hum(
                LoopKey::Thing(entity, 0),
                TextureId::OilFire,
                place,
                dying,
                1.0,
            );
            hold.level = 4.0 + 4.0 * size;
            hold.settles = 6.0;
            hold.reach = 14.0 + 14.0 * size;
            stage.hold(hold);
        }
    }
    for (entity, sentry, at) in &sentries {
        let place = Place::fixed(at.translation());
        let aiming = sentry.target.is_some() && sentry.disabled <= 0.0;
        let last = watched.entry(entity).or_default();
        last.point = at.translation();
        last.time_left = sentry.time_left;
        if last.found.begins(aiming, time.delta_secs()) {
            stage.play(Shot::new(Sfx::SentryAlert, place));
        }
        if sentry.disabled > 0.0 {
            let mut hold = hum(
                LoopKey::Thing(entity, 1),
                TextureId::ShortCircuit,
                place,
                1.0,
                1.0,
            );
            hold.priority = 2;
            stage.hold(hold);
        } else if aiming {
            let mut hold = hum(LoopKey::Thing(entity, 0), TextureId::Servo, place, 0.6, 1.4);
            hold.level = -6.0;
            hold.priority = 1;
            stage.hold(hold);
        }
    }
}

pub fn zone(
    config: Res<MatchConfig>,
    state: Res<MatchState>,
    arena: Res<ArenaInfo>,
    mut stage: ResMut<Stage>,
) {
    if config.mode == GameMode::KingOfTheDresser && state.phase == MatchPhase::Live {
        let Some(spot) = arena.zones.get(state.zone as usize) else {
            return;
        };
        let place = Place::fixed(spot.position + Vec3::Y * 3.0);
        // Contested ground sounds uneasy.
        let pitch = if state.zone_contested { 0.89 } else { 1.0 };
        let mut hold = hum(
            LoopKey::Room(RoomSound::Zone),
            TextureId::ZoneHum,
            place,
            1.0,
            pitch,
        );
        hold.level = -4.0;
        hold.settles = 6.0;
        hold.reach = spot.radius.max(12.0);
        hold.priority = 2;
        hold.fade = 0.6;
        stage.hold(hold);
    }
}
