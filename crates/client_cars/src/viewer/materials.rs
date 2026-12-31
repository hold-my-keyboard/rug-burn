//! Every surface next to each other. Also gets textures and surface shaders ready behind the loading
//! screen.
//!
//! ```text
//! --scene viewer --model materials          the first eight kinds
//! --scene viewer --model materials:8        page 8: painted cars
//! --scene viewer --model materials:Chrome   one kind from close by
//! ```

use super::{AddViewerScene, Studio, scene_details};
use bevy::prelude::*;
use client_base::cli::{Args, Scene};
use client_base::state::{LoadPhase, WARM_UP_SPOT, WarmUpEntity};
use render_rt::materials::wall;
use render_rt::prelude::*;

/// Distance between the things that warm up the shaders.
const WARM_UP_STEP: f32 = 1.2;

fn show(mut studio: Studio) {
    let (lo, hi) = wall::view_box(scene_details(&studio.args));
    wall::build(
        &mut studio.commands,
        &mut studio.meshes,
        &mut studio.surfaces,
    );
    studio.set(lo, hi, Vec3::new(0.0, 0.3, 1.0));
}

/// Asks for every texture, also of things that only turn up later in a match.
fn fetch_textures(args: Res<Args>, mut library: ResMut<SurfaceLibrary>) {
    if !matches!(args.scene, Scene::Viewer | Scene::Ui) {
        library.request_all();
    }
}

/// Compiles the pipelines behind the loading screen instead of in the first seconds of a match.
fn warm_up(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut surfaces: Surfaces) {
    for (n, thing) in wall::one_of_each_family(&mut meshes, &mut surfaces)
        .into_iter()
        .enumerate()
    {
        let at = WARM_UP_SPOT + Vec3::new(n as f32 * WARM_UP_STEP - 5.0, 1.5, 0.0);
        commands.spawn((WarmUpEntity, thing, Transform::from_translation(at)));
    }
}

pub fn plugin(app: &mut App) {
    app.add_viewer_scene("materials", show)
        .add_systems(OnEnter(LoadPhase::Assets), fetch_textures)
        .add_systems(OnEnter(LoadPhase::WarmUp), warm_up);
}
