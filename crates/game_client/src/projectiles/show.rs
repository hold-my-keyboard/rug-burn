//! `--scene viewer --model shots`: one of each projectile, flying on the spot.

use crate::viewer::Studio;
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use core_sim::combat::SAW_RADIUS;
use core_sim::prelude::*;

const KINDS: [ProjectileKind; 6] = [
    ProjectileKind::Shell,
    ProjectileKind::Missile,
    ProjectileKind::Saw,
    ProjectileKind::Mine,
    ProjectileKind::GlueGlob,
    ProjectileKind::OilGlob,
];
const GAP: f32 = 2.3;
/// Noses towards the camera, a little to the side.
const TURN: f32 = 2.5;

/// Without a body in the physics world nothing moves them; only the looks run.
pub fn show(mut studio: Studio) {
    let half = GAP * (KINDS.len() - 1) as f32 / 2.0;
    for (n, kind) in KINDS.into_iter().enumerate() {
        let lies = kind == ProjectileKind::Mine;
        let shot = Projectile {
            armed: true,
            grounded: lies || kind == ProjectileKind::Saw,
            ..Projectile::new(kind, SlotId(0), 1.0)
        };
        let (height, speed) = if lies {
            (0.0, 0.0)
        } else {
            (SAW_RADIUS, 100.0)
        };
        let turn = Quat::from_rotation_y(TURN);
        studio.commands.spawn((
            shot,
            LinearVelocity(turn * Vec3::NEG_Z * speed),
            Transform::from_xyz(GAP * n as f32 - half, height, 0.0).with_rotation(turn),
        ));
    }
    let reach = Vec3::new(half + 1.0, 1.1, 1.0);
    let middle = Vec3::Y * 1.1;
    studio.set(middle - reach, middle + reach, Vec3::new(0.1, 0.35, 1.0));
}
