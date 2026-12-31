//! The Kid's Bedroom.
//!
//! [`ArenaPlugin`] spawns colliders, props, hazards and navigation data; with the `visuals` feature
//! it also spawns meshes and lights. The dedicated server uses it without visuals.
//!
//! The room itself is plain data, built by [`level::Level::build`]; this file only puts it into
//! the world. Everything solid is there after `Startup`; the looks follow from worker threads
//! (`look`), with [`Furnishing`] telling how far they are.

pub mod clothes;
#[cfg(feature = "visuals")]
mod dust;
#[cfg(feature = "visuals")]
mod hanging;
pub mod level;
#[cfg(feature = "visuals")]
pub mod light;
#[cfg(feature = "visuals")]
mod look;
mod movers;
pub mod plan;
mod props;
mod scenes;
#[cfg(feature = "visuals")]
mod view;

use asset_gen::prelude::Detail;
use bevy::prelude::*;
use bevy::scene::ScenePlugin;
use core_sim::pickups::Pickup;
use core_sim::prelude::*;
pub use level::world::solid_collider;
#[cfg(feature = "visuals")]
pub use look::Furnishing;
pub use props::toy_collider;

/// Tag for everything that belongs to the arena. A mesh or a lamp that carries it itself is part of
/// the fixed room, whose light can be worked out once; what moves hangs below an entity with the tag.
#[derive(Component, Clone, Copy, Debug, Default)]
#[cfg_attr(feature = "visuals", require(render_rt::prelude::FixedRoom))]
pub struct ArenaEntity;

pub struct ArenaPlugin;

impl Plugin for ArenaPlugin {
    fn build(&self, app: &mut App) {
        // The room is spawned as scenes. The game has the plugin for them, a server does not.
        if !app.is_plugin_added::<ScenePlugin>() {
            app.add_plugins(ScenePlugin);
        }
        app.add_systems(Startup, build_arena);
        movers::plugin(app);
        props::plugin(app);
        #[cfg(feature = "visuals")]
        {
            // A server that is built together with the game has the looks in it too, but no renderer.
            let looks = (light::spawn, dust::spawn, view::spawn);
            app.add_systems(
                Startup,
                looks.run_if(resource_exists::<render_rt::prelude::SurfaceLibrary>),
            )
            .add_plugins((hanging::plugin, look::plugin));
        }
    }
}

fn build_arena(mut commands: Commands, mut info: ResMut<ArenaInfo>) {
    let level = level::Level::build(Detail::SolidsOnly);
    for problem in &level.problems {
        warn!("arena data: {problem}");
    }
    for solid in &level.piece.solids {
        let Some(collider) = solid_collider(solid) else {
            continue;
        };
        commands.spawn_scene(scenes::solid(collider, solid.transform, solid.ground));
    }
    for volume in &level.volumes {
        commands.spawn_scene(scenes::hazard(*volume));
    }
    let toys = props::spawn(&mut commands, &level);
    let movers = movers::spawn(&mut commands, &level);
    commands.insert_resource(Tenants { toys, movers });
    for (index, pad) in level.info.pickups.iter().enumerate() {
        let pickup = Pickup {
            kind: pad.kind,
            pad: index as u16,
            air: pad.air,
            cooldown: 0.0,
        };
        commands.spawn_scene(scenes::pickup_pad(pickup, pad.position));
    }
    info!(
        "arena ready: {} solids, {} props, {} nav nodes",
        level.piece.solids.len(),
        level.props.len(),
        level.info.nav.nodes.len()
    );
    *info = level.info;
}

/// The entities of everything that moves, for whoever dresses them.
#[derive(Resource, Clone, Debug, Default)]
#[cfg_attr(
    not(feature = "visuals"),
    expect(dead_code, reason = "nobody dresses anything on a server")
)]
struct Tenants {
    /// All props of each kind of toy, in the order of [`level::Level::toys`].
    toys: Vec<Vec<Entity>>,
    /// Everything that moves by itself, what carries before what is carried.
    movers: Vec<Entity>,
}
