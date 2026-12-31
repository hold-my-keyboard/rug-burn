//! The order in which the graphics card gets its shaders.
//!
//! Bevy stops the whole game until the shader that copies the finished picture into the window is
//! compiled. The big ray tracing shaders are asked for at the same moment, so that small one would
//! stand in line behind them, and the window would stay black for seconds. [`hold_back`] therefore
//! keeps all shaders to itself that the loading screen does not need, until that is on screen.
//!
//! Models, textures and furniture are made by the same threads that compile. They wait as well, see
//! [`LoadPhase::Window`](client_base::state::LoadPhase::Window).

use bevy::prelude::*;
use bevy::render::render_resource::{CachedPipelineState, PipelineCache};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::shader::{Shader, ShaderImport};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// The loading screen is made with the shaders of these crates.
const FIRST: [&str; 4] = [
    "bevy_ui",
    "bevy_core_pipeline",
    "bevy_render",
    "bevy_sprite",
];
/// Some shaders of those crates need the ones for the lighting. They wait together with them.
const LIGHTING: &str = "bevy_pbr";
/// The loading screen counts as complete when for this many frames no further shader got ready. One
/// that came later would have to wait for everything else.
const STEADY_FRAMES: u32 = 10;
/// Seconds after which the others get their turn in any case.
const LONGEST: f32 = 2.0;

/// Shaders counted in the render world.
#[derive(Resource, Clone, Default)]
pub struct ShaderBacklog(Arc<Counts>);

#[derive(Default)]
struct Counts {
    waiting: AtomicU32,
    ready: AtomicU32,
}

impl ShaderBacklog {
    /// Shaders that the graphics driver has not finished compiling.
    pub fn waiting(&self) -> u32 {
        self.0.waiting.load(Ordering::Relaxed)
    }

    fn ready(&self) -> u32 {
        self.0.ready.load(Ordering::Relaxed)
    }
}

fn count(cache: Res<PipelineCache>, backlog: Res<ShaderBacklog>) {
    let waiting = cache.waiting_pipelines().count();
    let ready = cache
        .pipelines()
        .filter(|p| matches!(p.state, CachedPipelineState::Ok(_)))
        .count();
    backlog.0.waiting.store(waiting as u32, Ordering::Relaxed);
    backlog.0.ready.store(ready as u32, Ordering::Relaxed);
}

#[derive(Resource, Default)]
pub(super) struct HeldBack {
    shaders: Vec<(AssetId<Shader>, Shader)>,
    /// Shaders that were ready in the last frame, and for how many frames it is that number.
    ready: u32,
    steady: u32,
    seconds: f32,
    released: bool,
}

/// Whether the loading screen has its shaders. Without a renderer nobody waits for them.
pub(super) fn window_is_ready(held: Option<Res<HeldBack>>) -> bool {
    held.is_none_or(|held| held.released)
}

/// Whether the loading screen can be drawn with this shader.
fn comes_first(shader: &Shader) -> bool {
    let lit = |import: &ShaderImport| match import {
        ShaderImport::Custom(name) | ShaderImport::AssetPath(name) => name.starts_with(LIGHTING),
    };
    FIRST.iter().any(|name| shader.path.contains(name)) && !shader.imports.iter().any(lit)
}

/// Takes the shaders out of the assets before the renderer hears of them, and puts them back later.
/// To the renderer they look like files that take a little longer to load.
fn hold_back(
    time: Res<Time<Real>>,
    backlog: Res<ShaderBacklog>,
    mut shaders: ResMut<Assets<Shader>>,
    mut held: ResMut<HeldBack>,
) {
    // The first frame also counts the time in which the room was built.
    held.seconds += time.delta_secs().min(0.1);
    let ready = backlog.ready();
    let same = ready > 0 && ready == held.ready;
    held.steady = if same { held.steady + 1 } else { 0 };
    held.ready = ready;
    if held.steady >= STEADY_FRAMES || held.seconds > LONGEST {
        debug!(
            "the loading screen has its {ready} shaders after {:.2} s, {} others follow",
            held.seconds,
            held.shaders.len()
        );
        for (id, shader) in std::mem::take(&mut held.shaders) {
            // Fails if nobody wants the shader any more.
            let _ = shaders.insert(id, shader);
        }
        held.released = true;
        return;
    }
    let others: Vec<_> = shaders
        .iter()
        .filter(|(_, shader)| !comes_first(shader))
        .map(|(id, _)| id)
        .collect();
    for id in others {
        if let Some(shader) = shaders.remove_untracked(id) {
            held.shaders.push((id, shader));
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    let backlog = ShaderBacklog::default();
    app.insert_resource(backlog.clone());
    // Without a renderer nobody asks for shaders.
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .insert_resource(backlog)
        .add_systems(Render, count.in_set(RenderSystems::Cleanup));
    app.init_resource::<HeldBack>().add_systems(
        Update,
        hold_back.run_if(|held: Res<HeldBack>| !held.released),
    );
}
