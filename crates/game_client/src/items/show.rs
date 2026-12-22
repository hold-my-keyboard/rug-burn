//! Viewer scenes for looking at tactical items and pickups.
//!
//! ```text
//! --scene viewer --model items:homing_missiles          an item on every shell that can carry it
//! --scene viewer --model items:homing_missiles,open     the same at work, with half the rounds left
//! --scene viewer --model items:cap_mines,skiff,thimble  only on these shells, which is much quicker
//! --scene viewer --model pickups                        every pickup on its pad, one of them taken
//! --scene viewer --model sentry                         a trailer that was left behind
//! --scene viewer --model sentry:bang                    the same, shot apart after two seconds
//! ```

use crate::vehicles::VehicleModel;
use crate::viewer::{AddViewerScene, Studio, scene_details};
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::combat::{DamageSource, SENTRY_BLAST, Sentry};
use core_sim::fx::FxCue;
use core_sim::layers::world_layers;
use core_sim::pickups::{Pickup, PickupKind};
use core_sim::prelude::*;
use std::f32::consts::PI;

/// Room for a long truck with its trailer, and the cars in one row.
const LANE: f32 = 8.5;
const ROW: f32 = 12.5;
const IN_A_ROW: usize = 4;
/// The camera looks from the side the item is bolted to, a little across.
const ACROSS: f32 = 0.5;

fn show_items(mut studio: Studio) {
    let words: Vec<_> = scene_details(&studio.args).split(',').collect();
    let named = |s: &SecondaryWeapon| words.contains(&s.slug());
    let item = SecondaryWeapon::ALL.into_iter().find(named);
    let item = item.unwrap_or(SecondaryWeapon::HomingMissiles);
    let mut state = SecondaryState::loaded(item);
    if words.contains(&"open") {
        state.active = 1.0;
        state.ammo = state.max_ammo.div_ceil(2);
    }
    let at_front = item.mount(Shell::Brickhouse).z < 0.0;
    let facing = Quat::from_rotation_y(if at_front { PI - ACROSS } else { ACROSS });
    let fitting: Vec<_> = Shell::ALL.into_iter().filter(|s| item.fits(*s)).collect();
    let named = |s: &&Shell| words.contains(&s.slug());
    let picked: Vec<_> = fitting.iter().filter(named).copied().collect();
    let shells = if picked.is_empty() { fitting } else { picked };
    let across = shells.len().min(IN_A_ROW) as f32;
    let rows = shells.len().div_ceil(IN_A_ROW) as f32;
    for (n, shell) in shells.into_iter().enumerate() {
        let (column, row) = ((n % IN_A_ROW) as f32, (n / IN_A_ROW) as f32);
        let at = Vec3::new(
            (column - (across - 1.0) / 2.0) * LANE,
            0.0,
            (row - (rows - 1.0) / 2.0) * ROW,
        );
        let build = Loadout {
            secondary: item,
            ..Loadout::stock(shell)
        };
        studio.commands.spawn((
            VehicleModel(build),
            state,
            Transform::from_translation(at).with_rotation(facing),
        ));
    }
    let reach = Vec3::new(across * LANE / 2.0, 0.0, rows * ROW / 2.0);
    studio.set(-reach, reach + Vec3::Y * 4.0, Vec3::new(0.0, 0.62, 1.0));
}

/// A sentry on show that blows up when these seconds are over.
#[derive(Component)]
struct Doomed(f32);

fn blow_up(
    mut commands: Commands,
    time: Res<Time>,
    mut sentries: Query<(Entity, &mut Doomed, &Transform)>,
    mut cues: MessageWriter<FxCue>,
) {
    for (entity, mut doomed, at) in &mut sentries {
        doomed.0 -= time.delta_secs();
        if doomed.0 > 0.0 {
            continue;
        }
        cues.write(FxCue::Explosion {
            source: DamageSource::Secondary(SecondaryWeapon::SentryTrailer),
            point: at.translation + Vec3::Y * 1.5,
            radius: SENTRY_BLAST,
        });
        commands.entity(entity).despawn();
    }
}

/// Pads and trailers look for the ground below them.
fn lay_floor(commands: &mut Commands) {
    commands.spawn((
        RigidBody::Static,
        Collider::cuboid(200.0, 1.0, 200.0),
        Transform::from_xyz(0.0, -0.5, 0.0),
        world_layers(),
    ));
}

fn show_pickups(mut studio: Studio) {
    lay_floor(&mut studio.commands);
    let kinds = [
        PickupKind::Repair,
        PickupKind::Ammo,
        PickupKind::Boost,
        PickupKind::Overcharge,
        PickupKind::Shield,
    ];
    let step = 6.2;
    for (n, kind) in kinds.into_iter().enumerate() {
        let x = (n as f32 - 2.0) * step;
        studio.commands.spawn((
            Pickup {
                kind,
                pad: n as u16,
                cooldown: 0.0,
            },
            Transform::from_xyz(x, 1.2, 0.0),
        ));
    }
    // One that somebody has just taken.
    studio.commands.spawn((
        Pickup {
            kind: PickupKind::Boost,
            pad: 9,
            cooldown: Pickup::respawn_seconds(PickupKind::Boost),
        },
        Transform::from_xyz(0.0, 1.2, 6.5),
    ));
    let reach = Vec3::new(step * 2.5, 0.0, 3.0);
    studio.set(
        -reach,
        reach + Vec3::new(0.0, 4.0, 6.0),
        Vec3::new(0.0, 0.32, 1.0),
    );
}

fn show_sentry(mut studio: Studio) {
    lay_floor(&mut studio.commands);
    let bang = scene_details(&studio.args) == "bang";
    let mut sentry = studio.commands.spawn((
        Sentry {
            owner: SlotId(0),
            time_left: 1e6,
            yaw: 0.35,
            pitch: 0.12,
            cooldown: 0.0,
            target: Some(SlotId(1)),
            disabled: 0.0,
        },
        Transform::from_rotation(Quat::from_rotation_y(PI - 0.6)),
    ));
    if bang {
        sentry.insert(Doomed(2.0));
    }
    let reach = Vec3::new(2.4, 0.0, 2.6) * if bang { 2.5 } else { 1.0 };
    studio.set(-reach, reach + Vec3::Y * 4.0, Vec3::new(0.0, 0.22, 1.0));
}

pub fn plugin(app: &mut App) {
    app.add_viewer_scene("items", show_items)
        .add_viewer_scene("pickups", show_pickups)
        .add_viewer_scene("sentry", show_sentry)
        .add_systems(Update, blow_up);
}
