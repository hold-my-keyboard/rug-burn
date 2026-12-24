//! Heavy vehicles on top of light ones.
//!
//! A vehicle can drive over anything that is lighter than it by [`CRUSH_RATIO`]. Whether a crash
//! presses a car flat, and what that costs, is up to the combat code ([`Status::squash`]). This is
//! the physical side: weight on a roof presses it down as well, and a car that lies flat no longer
//! stands in the way. It only lifts the wheels that roll over it.

use super::hull;
use crate::combat::{
    CRUSH_RATIO, CRUSH_ROLLED, DamageSource, DealDamage, FLAT_FROM, Roster, Status, ram_damage,
};
use crate::fx::FxCue;
use crate::layers::{crash_box_layers, flat_crash_box_layers};
use crate::shells::Shell;
use crate::stats::VehicleStats;
use crate::units::{GRAVITY, TICK};
use crate::vehicle::{Cargo, Vehicle, VehicleState};
use avian3d::prelude::*;
use bevy::prelude::*;

/// How flat a car gets per second under its own weight. Under a tank it takes a tenth of a second.
const SQUASH_RATE: f32 = 1.7;
/// The strongest press that counts, in weights of the victim.
const MAX_PRESS: f32 = 7.0;
/// Speed and spin a car keeps when it is pressed flat: it is nailed to the floor, not kicked away.
const FLATTENED: f32 = 0.2;

/// The child of a vehicle that meets other vehicles, see [`hull::crash_box`].
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CrashBox {
    #[default]
    Up,
    /// Pressed flat: only wheels feel it.
    Flat,
    /// On somebody's fork.
    Carried,
}

/// One car under another in this tick.
#[derive(Clone, Copy, Debug)]
struct Pressed {
    by: Entity,
    victim: Entity,
    /// Push of all wheels, in mass x units/s², and where.
    force: f32,
    point: Vec3,
}

/// Everybody who is being driven over right now.
#[derive(Resource, Default)]
pub struct Underfoot(Vec<Pressed>);

impl Underfoot {
    /// A wheel of `by` presses on `victim` with this force during this tick.
    pub fn press(&mut self, by: Entity, victim: Entity, force: f32, point: Vec3) {
        if let Some(p) = self.0.iter_mut().find(|p| p.by == by && p.victim == victim) {
            p.force += force;
            p.point = point;
        } else {
            self.0.push(Pressed {
                by,
                victim,
                force,
                point,
            });
        }
    }
}

/// The belly of a heavy vehicle on the roof of a light one.
pub fn sit_on(
    collisions: Collisions,
    cars: Query<(&VehicleStats, &Position), With<Vehicle>>,
    mut underfoot: ResMut<Underfoot>,
) {
    for contact in collisions.iter() {
        let (Some(a), Some(b)) = (contact.body1, contact.body2) else {
            continue;
        };
        let Ok([(a_stats, a_at), (b_stats, b_at)]) = cars.get_many([a, b]) else {
            continue;
        };
        let (heavy, light, above) = if a_stats.mass >= b_stats.mass * CRUSH_RATIO {
            (a, b, a_at.0.y - b_at.0.y)
        } else if b_stats.mass >= a_stats.mass * CRUSH_RATIO {
            (b, a, b_at.0.y - a_at.0.y)
        } else {
            continue;
        };
        let press = contact.total_normal_impulse().y.abs();
        if above > 0.0
            && press > 0.0
            && let Some(deepest) = contact.find_deepest_contact()
        {
            underfoot.press(heavy, light, press / TICK, deepest.point);
        }
    }
}

/// Turns the weight on a car into [`Status::squash`].
pub fn press_down(
    mut underfoot: ResMut<Underfoot>,
    roster: Roster,
    mut cars: Query<(&Vehicle, &VehicleStats, &LinearVelocity, &mut Status)>,
    mut damage: MessageWriter<DealDamage>,
    mut fx: MessageWriter<FxCue>,
) {
    for p in underfoot.0.drain(..) {
        let Ok((by, heavy, came, _)) = cars.get(p.by) else {
            continue;
        };
        let (by, heavy, came) = (by.slot, *heavy, came.0);
        let Ok((victim, stats, velocity, mut status)) = cars.get_mut(p.victim) else {
            continue;
        };
        // Friends feel each other's weight, but it presses nobody flat.
        if status.shielded > 0.0 || !roster.can_hurt(Some(by), victim.slot) {
            continue;
        }
        let press = (p.force / (stats.mass * GRAVITY)).min(MAX_PRESS);
        let before = status.squash;
        status.squash = (before + press * SQUASH_RATE * TICK).min(1.0);
        if before < FLAT_FROM && status.squash >= FLAT_FROM {
            fx.write(FxCue::Crushed {
                victim: victim.slot,
                by: Some(by),
                point: p.point,
            });
            // Whoever ran into him first has pressed him flat in that moment, and this is not reached.
            let closing = (came - velocity.0).with_y(0.0);
            damage.write(DealDamage {
                target: p.victim,
                from: Some(by),
                source: DamageSource::Crush,
                amount: ram_damage(&heavy, stats, closing.length(), 1.0).0 * CRUSH_ROLLED,
                point: p.point,
                direction: closing.normalize_or(Vec3::NEG_Y),
            });
        }
    }
}

/// Keeps the crash boxes in step with [`Status::squash`] and the forks, on every computer.
pub fn set_crash_boxes(
    mut commands: Commands,
    mut cars: Query<(&Vehicle, &Status, &mut LinearVelocity, &mut AngularVelocity)>,
    loaders: Query<(&Vehicle, &VehicleState)>,
    mut boxes: Query<(Entity, &ChildOf, &mut CrashBox)>,
) {
    let carried = |car: &Vehicle| {
        loaders.iter().any(|(by, state)| {
            by.shell == Shell::Forkful && state.tool.cargo == Cargo::Car(car.slot)
        })
    };
    for (entity, of, mut crash_box) in &mut boxes {
        let Ok((vehicle, status, mut velocity, mut spin)) = cars.get_mut(of.parent()) else {
            continue;
        };
        let wanted = if status.squash >= FLAT_FROM {
            CrashBox::Flat
        } else if carried(vehicle) {
            CrashBox::Carried
        } else {
            CrashBox::Up
        };
        if wanted == *crash_box {
            continue;
        }
        *crash_box = wanted;
        let spec = vehicle.spec();
        let (shape, layers) = match wanted {
            CrashBox::Up => (hull::crash_box_collider(spec), crash_box_layers()),
            CrashBox::Carried => (hull::crash_box_collider(spec), flat_crash_box_layers()),
            CrashBox::Flat => {
                velocity.0 *= FLATTENED;
                spin.0 *= FLATTENED;
                (hull::flat_box_collider(spec), flat_crash_box_layers())
            }
        };
        commands.entity(entity).try_insert((shape, layers));
    }
}
