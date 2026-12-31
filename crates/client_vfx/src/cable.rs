//! The line between the Skiff and the thing its claw holds, with the claw at the far end.

use asset_gen::prelude::*;
use bevy::prelude::*;
use client_cars::vehicles::Rig;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// The closed claw at the tip of the boom when it is out, from the vehicle's origin.
const TIP: Vec3 = Vec3::new(0.0, 1.37, -4.5);
const RADIUS: f32 = 0.05;
/// A line shorter than this is hidden inside the claw.
const SHORTEST: f32 = 0.8;
/// How many lines there can be at the same time: one for every car, if everybody drives a Skiff.
const LINES: u8 = 12;

/// Belongs to the car in this slot.
#[derive(Component, Clone, Copy)]
struct Cable(SlotId);

/// The claw sits at the end of the line instead of being stretched along it.
#[derive(Component)]
struct Claw;

/// One unit of steel line, upwards from the origin.
fn line() -> MeshData {
    lathe(
        &[
            Vec2::new(0.0, 0.0),
            Vec2::new(RADIUS, 0.0),
            Vec2::new(RADIUS, 1.0),
            Vec2::new(0.0, 1.0),
        ],
        8,
    )
}

/// A blunt grab, its mouth upwards at the origin.
fn claw() -> MeshData {
    lathe(
        &[
            Vec2::new(0.0, -0.75),
            Vec2::new(0.10, -0.75),
            Vec2::new(0.13, -0.50),
            Vec2::new(0.34, -0.38),
            Vec2::new(0.38, -0.16),
            Vec2::new(0.24, 0.0),
            Vec2::new(0.0, -0.10),
        ],
        12,
    )
}

fn fill(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut surfaces: Surfaces) {
    let kind = SurfaceKind::BrushedSteel;
    let shapes = [line(), claw()].map(|shape| meshes.add(shape.mesh(kind)));
    let steel = surfaces.get(kind);
    for slot in 0..LINES {
        for (index, shape) in shapes.iter().enumerate() {
            let mut part = commands.spawn((
                Cable(SlotId(slot)),
                // Too thin for rays: only the camera sees it.
                Mesh3d(shape.clone()),
                MeshMaterial3d(steel.toy.clone()),
                SurfaceOf(steel.surface),
                Visibility::Hidden,
            ));
            if index == 1 {
                part.insert(Claw);
            }
        }
    }
}

/// Stretches every line from its boom to its claw. It flies out and back with the boom.
fn stretch(
    mut commands: Commands,
    mut cars: Query<(&Vehicle, &VehicleState, &Transform, Option<&mut Rig>), Without<Cable>>,
    mut cables: Query<(&Cable, Has<Claw>, &mut Transform, &mut Visibility)>,
) {
    let mut lines: Vec<(SlotId, Vec3, Vec3)> = Vec::new();
    for (vehicle, state, at, rig) in &mut cars {
        if vehicle.shell != Shell::Skiff {
            continue;
        }
        let tip = at.transform_point(TIP);
        let way = (state.tool.hook - tip) * state.lift;
        let out = state.carrying && state.tool.hook != Vec3::ZERO && way.length() > SHORTEST;
        if out {
            lines.push((vehicle.slot, tip, way));
        }
        // It has only one claw: at the end of the line now, and not at the boom.
        if let Some(mut rig) = rig {
            rig.show_claw(&mut commands, !out);
        }
    }
    for (cable, is_claw, mut place, mut shown) in &mut cables {
        let line = lines.iter().find(|(slot, ..)| *slot == cable.0);
        let Some(&(_, tip, way)) = line else {
            shown.set_if_neq(Visibility::Hidden);
            continue;
        };
        let length = way.length();
        place.rotation = Quat::from_rotation_arc(Vec3::Y, way / length);
        if is_claw {
            place.translation = tip + way;
        } else {
            place.translation = tip;
            place.scale = Vec3::new(1.0, length, 1.0);
        }
        shown.set_if_neq(Visibility::Inherited);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, fill)
        .add_systems(PostUpdate, stretch.before(TransformSystems::Propagate));
}
