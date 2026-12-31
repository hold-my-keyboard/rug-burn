//! Writes the pose of every vehicle to the entities of its rig.

use super::gear::{belt_shapes, pose_gear};
use super::model::Role;
use super::pose::Motion;
use super::rig::{Instance, PartOffsets, Rig, RigPart};
use super::suspension::{leaning, pose_body};
use crate::items::Towed;
use asset_gen::weapons::{Tow, WeaponNode, WeaponPose};
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// How far a crushed car is pressed flat and how much wider it gets.
const FLAT: f32 = 0.78;
const SPREAD: f32 = 0.28;
/// How far a gun without power hangs down, in radians.
const DROOP: f32 = 0.2;

/// How low the barrel of a shell is drawn, in degrees. On these it would cut into the own deck or load
/// further down: measured on the models with every gun, all the way round. The shot leaves from the muzzle of
/// the simulation, and nobody sees the few degrees.
fn lowest(shell: Shell) -> f32 {
    match shell {
        Shell::Thimble => -7.0,
        Shell::Bulwark => -8.0,
        Shell::Ridgeback => -14.0,
        Shell::BigGulch => -17.0,
        _ => -90.0,
    }
}

/// The angle at which a barrel is drawn, up is positive, when the gun aims at `aim`. Radians.
pub fn barrel_pitch(shell: Shell, aim: f32) -> f32 {
    aim.max(lowest(shell).to_radians())
}

/// The root of the meshes: flattened by a crush. Negative values are the bounce back.
fn squashed(squash: f32) -> Transform {
    Transform::from_scale(Vec3::new(
        1.0 + SPREAD * squash,
        (1.0 - FLAT * squash).max(0.1),
        1.0 + SPREAD * squash,
    ))
}

type RigTransforms<'w, 's> = Query<'w, 's, &'static mut Transform, With<RigPart>>;

fn write(
    transforms: &mut RigTransforms,
    instance: &Instance,
    locals: impl IntoIterator<Item = Transform>,
) {
    for (node, local) in instance.nodes.iter().zip(locals) {
        // Most nodes never move, and an unchanged transform costs the renderer nothing.
        if let Some(mut at) = node.entity.and_then(|e| transforms.get_mut(e).ok()) {
            at.set_if_neq(local);
        }
    }
}

/// Poses a weapon. The model knows how its nodes move; only the base is ours. `sunk` is how far the
/// place it stands on has given way.
fn write_weapon(
    transforms: &mut RigTransforms,
    instance: &Instance,
    sunk: Vec3,
    offset: Transform,
    pose: &WeaponPose,
) {
    let Some(weapon) = &instance.model.weapon else {
        return;
    };
    let base = Transform::from_translation(sunk) * instance.base * offset;
    let locals = instance.model.nodes.iter().enumerate().map(|(i, node)| {
        let local = weapon.local(i, pose);
        if node.parent.is_none() {
            base * local
        } else {
            local
        }
    });
    write(transforms, instance, locals);
}

/// The simulation state that only matters for weapons and damage.
type Fittings = (
    Option<&'static Parts>,
    Option<&'static Status>,
    Option<&'static VehicleState>,
    Option<&'static SecondaryState>,
    Option<&'static PartOffsets>,
    Option<&'static Towed>,
);

/// Moves all rigs to the pose of this frame.
pub fn animate(
    mut commands: Commands,
    mut cars: Query<(&mut Rig, &mut Motion, Fittings)>,
    mut transforms: RigTransforms,
) {
    let fresh = Parts::default();
    for (mut rig, mut motion, (parts, status, state, secondary, offsets, towed)) in &mut cars {
        let motion = &mut *motion;
        let spec = rig.loadout.shell.spec();
        let pose = &motion.pose;
        let offsets = offsets.copied().unwrap_or_default();
        if let Ok(mut root) = transforms.get_mut(rig.root) {
            root.set_if_neq(squashed(motion.squash.x));
        }
        if let Ok(mut chassis) = transforms.get_mut(rig.chassis) {
            chassis.set_if_neq(offsets.body * leaning(spec, motion));
        }
        let parts = parts.unwrap_or(&fresh);
        let dented = rig.wear.body_dented;
        let sunk = |at: Vec3| match dented {
            true => rig.body.model.sink(at),
            false => Vec3::ZERO,
        };
        let body = pose_body(&rig.body.model, spec, motion, parts, dented);
        write(&mut transforms, &rig.body, body);
        let popped = rig.wear.popped();
        let gear = pose_gear(&rig.gear.model, spec, motion, popped, offsets.wheels);
        write(&mut transforms, &rig.gear, gear);

        // Without power the gun hangs. On a tank the turret turns, and the gun with it.
        let droop = status.map_or(0.0, |s| (s.emp * 4.0).min(1.0) * DROOP);
        let turret = rig.body.model.with_role(Role::Turret);
        let gun = WeaponPose {
            yaw: if turret.is_some() { 0.0 } else { pose.yaw },
            pitch: barrel_pitch(rig.loadout.shell, pose.pitch - droop),
            recoil: pose.recoil,
            spin: motion.barrels,
            charge: pose.charge,
            heat: state.map_or(0.0, |s| s.heat),
            ..default()
        };
        // A turret has sunk with the hull already, and the gun with it. What is left is the dent in its top.
        let below = match turret {
            Some(_) if !dented => Vec3::ZERO,
            Some(i) => {
                let pivot = rig.body.model.nodes[i].rest_global.translation;
                rig.body.model.sink_on_turret(spec.primary_mount - pivot)
            }
            None => sunk(spec.primary_mount),
        };
        write_weapon(&mut transforms, &rig.primary, below, offsets.primary, &gun);
        let weapon = rig.primary.model.weapon.as_ref();
        motion.barrel_rate = weapon.map_or(0.0, |w| w.spin_speed(&gun));
        let item = WeaponPose {
            charge: secondary.map_or(0.0, |s| s.lock_progress.max(s.active.min(1.0))),
            ammo: secondary.map_or(1.0, |s| f32::from(s.ammo) / f32::from(s.max_ammo.max(1))),
            open: motion.open,
            tow: towed.map_or(Tow::default(), |t| t.tow),
            ..default()
        };
        let below = sunk(rig.loadout.secondary.mount(rig.loadout.shell));
        write_weapon(
            &mut transforms,
            &rig.secondary,
            below,
            offsets.secondary,
            &item,
        );
        (rig.gun_pose, rig.item_pose) = (gun, item);
        let (fired, used) = (spent(&rig.primary, &gun), spent(&rig.secondary, &item));
        for (node, shown) in fired {
            rig.primary.show(&mut commands, node, shown);
        }
        for (node, shown) in used {
            rig.secondary.show(&mut commands, node, shown);
        }
    }
}

/// Rounds in a magazine or a breech that have to appear or disappear.
fn spent(instance: &Instance, pose: &WeaponPose) -> Vec<(usize, bool)> {
    let Some(weapon) = instance.model.weapon.as_ref().filter(|_| !instance.gone) else {
        return Vec::new();
    };
    let round = |i: &usize| matches!(weapon.jobs[*i], WeaponNode::Ammo(_) | WeaponNode::Loaded);
    (0..instance.nodes.len())
        .filter(|i| round(i) && instance.nodes[*i].entity.is_some())
        .map(|i| (i, weapon.shown(i, pose)))
        .filter(|(i, shown)| instance.nodes[*i].shown != *shown)
        .collect()
}

/// Gives every belt the shape that fits how far it has run.
pub fn run_belts(mut cars: Query<(&mut Rig, &Motion)>, mut lods: Query<&mut Lods, With<RigPart>>) {
    for (mut rig, motion) in &mut cars {
        let spec = rig.loadout.shell.spec();
        let model = rig.gear.model.clone();
        for (node, shape) in belt_shapes(&model, spec, motion) {
            rig.gear.reshape(node, shape, &mut lods);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_barrel_stays_out_of_the_own_deck() {
        let drawn = |shell, aim: f32| barrel_pitch(shell, aim.to_radians()).to_degrees();
        assert!((drawn(Shell::Thimble, -9.0) + 7.0).abs() < 1e-3);
        assert!((drawn(Shell::Ridgeback, -18.0) + 14.0).abs() < 1e-3);
        assert!((drawn(Shell::Ridgeback, -10.0) + 10.0).abs() < 1e-3);
        assert!((drawn(Shell::Slabside, -9.0) + 9.0).abs() < 1e-3);
        assert_eq!(barrel_pitch(Shell::Thimble, 0.4), 0.4);
    }

    #[test]
    fn a_crushed_car_is_flat_and_wide() {
        let flat = squashed(1.0);
        assert!(flat.scale.y < 0.3 && flat.scale.x > 1.2);
        assert!(
            squashed(-0.2).scale.y > 1.1,
            "and stretches when it pops back"
        );
    }
}
