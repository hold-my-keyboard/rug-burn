//! The tactical item: button, magazine, lock-on, and what each item does when used.

pub mod emp;
pub mod mines;
pub mod missiles;
pub mod patches;
pub mod plow;
pub mod sentry;

use super::aim::can_lock;
use super::effects::Effects;
use super::field::{Field, Loose, Machine};
use super::parts::secondary_works;
use super::primary::end_spawn_shield;
use super::tuning::*;
use super::types::*;
use crate::fx::FxCue;
use crate::loadout::{Loadout, SecondaryWeapon};
use crate::modes::Ghost;
use crate::schedule::SimRole;
use crate::units::TICK;
use crate::vehicle::{DriveInput, Simulated, SlotId, Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::ecs::entity::EntityHashMap;
use bevy::prelude::*;

/// The car that uses an item, as the items need it.
#[derive(Clone, Copy, Debug)]
pub struct User {
    pub machine: Machine,
    pub vehicle: Vehicle,
    /// Damage multiplier: overcharge.
    pub power: f32,
    /// Supercharged: more of it, and bigger.
    pub supercharged: bool,
    /// Where the driver looks.
    pub aim: Vec3,
    /// This app decides what happens. Otherwise only show it.
    pub decides: bool,
}

impl User {
    pub fn forward(&self) -> Vec3 {
        self.machine.rotation * Vec3::NEG_Z
    }

    /// World position of a point given in vehicle space.
    pub fn at(&self, local: Vec3) -> Vec3 {
        self.machine.position + self.machine.rotation * local
    }
}

/// Whether holding the button uses the item again and again.
fn repeats(item: SecondaryWeapon) -> bool {
    matches!(
        item,
        SecondaryWeapon::HomingMissiles | SecondaryWeapon::CapMines
    )
}

/// Refills the magazine one round at a time.
pub fn tick_reload(mut items: Query<(&Loadout, &Parts, &mut SecondaryState)>) {
    for (loadout, parts, mut item) in &mut items {
        if item.ammo >= item.max_ammo || !secondary_works(parts) {
            item.reload = 0.0;
            continue;
        }
        item.reload += TICK / loadout.secondary.spec().reload;
        if item.reload >= 1.0 {
            item.reload = 0.0;
            item.ammo += 1;
        }
    }
}

type Users<'a> = (
    Entity,
    &'a Vehicle,
    &'a Loadout,
    &'a DriveInput,
    &'a Parts,
    &'a mut Status,
    &'a mut SecondaryState,
    &'a mut VehicleState,
);

/// Uses the items whose button is down. Like the main weapons, this also runs on a network client
/// for the player's own car and then causes nothing but the state of the item, heat and cues.
pub fn use_items(
    mut commands: Commands,
    role: Res<SimRole>,
    field: Field,
    mut users: Query<Users, (With<Simulated>, Without<Ghost>)>,
    mut projectiles: Query<(Entity, &Position, &mut Projectile), Loose>,
    sentries: Query<(Entity, &Sentry)>,
    mut out: Effects,
) {
    let decides = *role == SimRole::Authority;
    for (entity, vehicle, loadout, input, parts, mut status, mut item, mut state) in &mut users {
        item.cooldown = (item.cooldown - TICK).max(0.0);
        item.active = (item.active - TICK).max(0.0);
        let kind = loadout.secondary;
        // The trailer hangs on the class action too: a rig driver drops it with either button.
        let down = input.fire_secondary || (input.action && kind == SecondaryWeapon::SentryTrailer);
        if !down {
            item.trigger = false;
            continue;
        }
        let spec = kind.spec();
        let able = secondary_works(parts) && status.emp <= 0.0 && !state.overheated;
        let supercharged = status.super_item > 0.0;
        let empty = item.ammo == 0 && !supercharged;
        if item.trigger || !able || item.cooldown > 0.0 || empty {
            continue;
        }
        let Some(machine) = field.machine(entity) else {
            continue;
        };
        let user = User {
            machine,
            vehicle: *vehicle,
            power: if status.overcharge > 0.0 {
                OVERCHARGE_FACTOR
            } else {
                1.0
            } * if supercharged { SUPER_POWER } else { 1.0 },
            supercharged,
            aim: input.aim(),
            decides,
        };
        let used = match kind {
            SecondaryWeapon::HomingMissiles => {
                let target = item.lock.filter(|_| item.lock_progress >= 1.0);
                // A supercharged rack fires from both sides at once.
                let tubes = if supercharged { 2 } else { 1 };
                (0..tubes).all(|n| {
                    let tube = item.ammo.wrapping_add(n);
                    missiles::fire(&mut commands, &field, &user, target, tube, &mut out)
                })
            }
            SecondaryWeapon::CapMines => mines::drop(&mut commands, &user, &projectiles, &mut out),
            SecondaryWeapon::GlueDispenser => {
                patches::spray(&mut commands, &user, ProjectileKind::GlueGlob, &mut out)
            }
            SecondaryWeapon::OilDispenser => {
                patches::spray(&mut commands, &user, ProjectileKind::OilGlob, &mut out)
            }
            SecondaryWeapon::EmpShock => {
                emp::discharge(&mut commands, &field, &user, &mut projectiles, &mut out)
            }
            SecondaryWeapon::RamPlow => plow::lunge(&user, &mut out),
            SecondaryWeapon::SentryTrailer => {
                sentry::drop(&mut commands, &field, &user, &sentries, &mut out)
            }
        };
        if !used {
            continue;
        }
        end_spawn_shield(&mut status);
        item.cooldown = spec.cooldown
            * match kind {
                // Two missiles at a time are enough of a change.
                SecondaryWeapon::HomingMissiles => 1.0,
                _ if supercharged => SUPER_ITEM_PAUSE,
                _ => 1.0,
            };
        item.active = spec.active;
        item.trigger = !repeats(kind);
        if kind != SecondaryWeapon::RamPlow && !supercharged {
            item.ammo -= 1;
        }
        state.heat = (state.heat + spec.heat).min(1.0);
        state.overheated |= state.heat >= 1.0;
    }
}

/// Missile lock-on: look at somebody long enough with a clear view, and the rack knows them.
pub fn track_locks(
    field: Field,
    mut racks: Query<(
        Entity,
        &Vehicle,
        &Loadout,
        &DriveInput,
        &Parts,
        &Status,
        &mut SecondaryState,
    )>,
    // The lock that each rack has already reported.
    mut told: Local<EntityHashMap<SlotId>>,
    mut fx: MessageWriter<FxCue>,
) {
    told.retain(|rack, _| racks.contains(*rack));
    for (entity, vehicle, loadout, input, parts, status, mut item) in &mut racks {
        if loadout.secondary != SecondaryWeapon::HomingMissiles {
            continue;
        }
        let supercharged = status.super_item > 0.0;
        let ready = (item.ammo > 0 || supercharged) && status.emp <= 0.0 && secondary_works(parts);
        let Some(me) = field.machine(entity).filter(|_| ready) else {
            item.lock = None;
            item.lock_progress = 0.0;
            told.remove(&entity);
            continue;
        };
        let eye = me.position + me.rotation * (Vec3::Y * me.half.y * 2.0);
        let aim = input.aim();
        let in_view = |m: &Machine| can_lock(eye, aim, m.center()) && field.sees(eye, m.center());
        let kept = item
            .lock
            .and_then(|slot| field.vehicle_of(slot))
            .is_some_and(|m| in_view(&m));
        if kept {
            let quick = if supercharged { SUPER_LOCK } else { 1.0 };
            item.lock_progress = (item.lock_progress + TICK * quick / LOCK_TIME).min(1.0);
            let complete = item.lock.filter(|_| item.lock_progress >= 1.0);
            if let Some(target) = complete
                && told.insert(entity, target) != Some(target)
            {
                fx.write(FxCue::LockOn {
                    by: vehicle.slot,
                    target,
                });
            }
            continue;
        }
        item.lock_progress -= TICK * LOCK_DECAY;
        if item.lock_progress < LOCK_LOST {
            told.remove(&entity);
        }
        if item.lock_progress > 0.0 {
            continue;
        }
        item.lock_progress = 0.0;
        item.lock = field
            .vehicles()
            .filter(|m| field.roster.hostile(vehicle.slot, m.slot) && in_view(m))
            .min_by(|a, b| {
                let off = |m: &Machine| aim.angle_between(m.center() - eye);
                off(a).total_cmp(&off(b))
            })
            .map(|m| m.slot);
    }
}
