//! The shaders behind every surface: toy plastic, die-cast paint, carpet, wood, glass, glow.
//!
//! * `toy.rs` is the material, `recipe.rs` fills it: `recipe/kinds.rs` is the table with every kind of surface,
//!   `recipe/paint.rs` the paint shop.
//! * `state.rs` is what single instances add: damage, soot, lamps that switch.
//! * `sun.rs` tells paint where the sun stands.
//! * `textures.rs` fetches texture sets in the background, `noise.rs` makes the noise that most of them get
//!   on top.
//! * The `.wesl` files are the shader; `toy.wesl` is where it starts.
//! * `wall.rs` lines up a sample of everything to look at.

mod noise;
pub mod recipe;
pub mod state;
mod sun;
pub mod textures;
pub mod toy;
pub mod wall;

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::shader::load_shader_library;

pub(crate) fn plugin(app: &mut App) {
    load_shader_library!(app, "bindings.wesl");
    load_shader_library!(app, "noise.wesl");
    load_shader_library!(app, "gbuffer.wesl");
    load_shader_library!(app, "spot.wesl");
    load_shader_library!(app, "relief.wesl");
    load_shader_library!(app, "wear.wesl");
    load_shader_library!(app, "sticker.wesl");
    load_shader_library!(app, "paint.wesl");
    load_shader_library!(app, "solid.wesl");
    load_shader_library!(app, "glow.wesl");
    load_shader_library!(app, "clear.wesl");
    load_shader_library!(app, "pile.wesl");
    embedded_asset!(app, "toy.wesl");
    embedded_asset!(app, "forward.wesl");
    app.add_plugins(MaterialPlugin::<toy::ToyMaterial>::default())
        .add_plugins((noise::plugin, state::plugin, sun::plugin, textures::plugin));
}
