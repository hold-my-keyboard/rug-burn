//! The garden behind the window: a picture made in Blender (`tools/blender/room/window_view.py`) on a big
//! screen some metres away, so that it moves against the window frame like the real thing. Mirrors and window
//! panes show it too; everything else is lit by the sky portal in the window.

use crate::ArenaEntity;
use crate::plan::WINDOW;
use bevy::asset::RenderAssetUsages;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use render_rt::prelude::RaytracingMesh3d;

/// Brightness of the whitest cloud in nits: as bright as a photographer would let it get.
const WHITE: f32 = 2_600.0;
/// Where the picture was taken from, seen from the middle of the window: this far inside the room.
const EYE: f32 = 250.0;
/// How far the screen is from there, and the height of its horizon over the floor.
const DISTANCE: f32 = 1_050.0;
const HORIZON: f32 = 120.0;
/// From the script: horizontal field of view, height by width, and how far the picture is shifted up.
const FIELD: f32 = 84.0;
const ASPECT: f32 = 0.75;
const SHIFT: f32 = 0.17;

pub fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let window = WINDOW.center();
    let eye = Vec3::new(window.x, HORIZON, WINDOW.max.z + EYE);
    let picture = materials.add(StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(WHITE, WHITE, WHITE),
        emissive_texture: Some(assets.load("textures/window_view.png")),
        perceptual_roughness: 1.0,
        reflectance: 0.0,
        cull_mode: None,
        ..default()
    });
    let screen = meshes.add(screen());
    commands
        .spawn_scene(bsn! {
            Name("Garden behind the window")
            ArenaEntity
            Transform::from_translation(eye)
        })
        // Only to look at: the light comes from the sky portal in the window.
        .insert((
            Mesh3d(screen.clone()),
            RaytracingMesh3d(screen),
            MeshMaterial3d(picture),
            NotShadowCaster,
            NotShadowReceiver,
        ));
}

/// Part of an upright cylinder around the eye, so that the sides are as far away as the middle.
/// Beyond its edges the picture goes on mirrored, for those who look out at a steep angle; below it
/// the lawn just goes on.
fn screen() -> Mesh {
    const COLUMNS: u32 = 48;
    const REACH: f32 = 82.0;
    let half = (FIELD / 2.0).to_radians();
    let width = 2.0 * half.tan();
    let tall = ASPECT * width;
    let (low, high) = (SHIFT * width - tall / 2.0, SHIFT * width + tall / 2.0);
    let rows = [
        (low - 2.5 * tall, 0.995),
        (low, 0.995),
        (high, 0.0),
        (high + 0.8 * tall, 0.8),
    ];
    let (mut positions, mut normals, mut tangents) = (vec![], vec![], vec![]);
    let (mut uvs, mut indices) = (vec![], vec![]);
    let per_column = rows.len() as u32;
    for i in 0..=COLUMNS {
        let angle = (REACH * (2.0 * i as f32 / COLUMNS as f32 - 1.0)).to_radians();
        let (sin, cos) = angle.sin_cos();
        // A flat picture on a round screen: its rays keep their directions.
        let shown = if angle.abs() > half {
            angle.signum() * (2.0 * half - angle.abs())
        } else {
            angle
        };
        for (slope, v) in rows {
            positions.push([
                sin * DISTANCE,
                slope * shown.cos() * DISTANCE,
                -cos * DISTANCE,
            ]);
            normals.push([-sin, 0.0, cos]);
            tangents.push([cos, 0.0, sin, -1.0]);
            uvs.push([shown.tan() / width + 0.5, v]);
        }
        if i < COLUMNS {
            for row in 0..per_column - 1 {
                let a = i * per_column + row;
                let b = a + per_column;
                indices.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
    .with_inserted_attribute(Mesh::ATTRIBUTE_TANGENT, tangents)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
    // Ray tracing takes no other kind of index.
    .with_inserted_indices(Indices::U32(indices))
}
