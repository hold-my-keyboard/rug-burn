//! The room without ray tracing (`RtMode::Off`), and the light both simpler modes share: the baked
//! light of the room, the deferred lighting pass and what it needs from the screen.

pub mod bake;
pub mod half;
pub mod lighting;
mod near;
mod shadows;

pub use lighting::RoomLightingSystems;

pub(crate) fn plugin(app: &mut bevy::app::App) {
    app.add_plugins((
        bake::plugin,
        lighting::plugin,
        half::plugin,
        near::plugin,
        shadows::plugin,
    ));
}
