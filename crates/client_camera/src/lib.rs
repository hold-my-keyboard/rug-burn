//! The camera.
//!
//! Every frame, after the cars have been moved to where they are drawn:
//!
//! 1. [`moments`] decides what to show ([`View`]).
//! 2. [`rig`] follows the car with springs and holds the view of the player.
//! 3. [`boom`] keeps the lens out of the furniture.
//! 4. [`aim`] looks along the aim line, which meets the picture above its middle ([`Aim`], for the
//!    crosshair).
//! 5. [`shake`] adds what the car feels, [`optics`] sets field of view and focus.
//!
//! The view itself is turned earlier in the frame, so that the simulation already aims where the
//! mouse points now ([`Sights`]). [`free`] is the flying camera for screenshots.

mod aim;
mod assist;
mod boom;
mod cover;
mod follow;
mod framing;
mod free;
mod hands;
mod moments;
mod optics;
#[cfg(feature = "dev")]
mod orbit;
#[cfg(test)]
mod ride;
mod rig;
mod senses;
mod shake;
#[cfg(feature = "dev")]
mod tv;

use bevy::camera::CameraUpdateSystems;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::input::GatherInput;
use client_base::math;
use client_base::state::MatchView;
use render_rt::prelude::*;

#[allow(unused_imports, reason = "the crosshair draws it")]
pub use aim::Lead;
pub use aim::{Aim, Sights};
pub use moments::View;
pub use rig::CameraRig;

/// Nearest thing that is drawn. Small, because the lens gets close to things.
const NEAR_PLANE: f32 = 0.1;

/// In `PostUpdate`: afterwards the camera, [`View`], [`CameraRig`] and [`Aim`] are those of this
/// frame.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MoveCamera;

fn spawn_camera(mut commands: Commands, args: Res<Args>) {
    let (eye, target, fov) = args.fixed_camera().unwrap_or((
        Vec3::new(150.0, 70.0, 150.0),
        Vec3::new(0.0, 10.0, 0.0),
        55f32.to_radians(),
    ));
    commands.spawn((
        Name::new("Camera"),
        GameCamera,
        IsDefaultUiCamera,
        Projection::Perspective(PerspectiveProjection {
            fov,
            near: NEAR_PLANE,
            far: 2000.0,
            ..default()
        }),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
        // A fixed camera is sharp where it looks. All others set their focus themselves, every frame.
        LensFocus {
            distance: eye.distance(target),
            range: (eye.distance(target) * 0.6).max(8.0),
            strength: 0.35,
            ..default()
        },
    ));
}

pub fn plugin(app: &mut App) {
    app.init_resource::<CameraRig>()
        .init_resource::<View>()
        .init_resource::<Aim>()
        .init_resource::<assist::Assist>()
        .init_resource::<moments::Director>()
        .init_resource::<free::FreeCamera>()
        .init_resource::<follow::Machinery>()
        .register_type::<CameraRig>()
        .register_type::<View>()
        .register_type::<Aim>()
        .configure_sets(
            PostUpdate,
            MoveCamera
                .before(TransformSystems::Propagate)
                .before(CameraUpdateSystems)
                .run_if(in_state(MatchView::Driving)),
        )
        .add_systems(Startup, spawn_camera)
        .add_systems(
            PreUpdate,
            (free::toggle, follow::turn_view)
                .chain()
                .after(GatherInput)
                .run_if(in_state(MatchView::Driving)),
        )
        .add_systems(
            PostUpdate,
            (
                follow::choose_view,
                follow::follow,
                aim::update_aim,
                senses::feel,
                follow::place,
                free::fly,
            )
                .chain()
                .in_set(MoveCamera),
        )
        .add_systems(OnExit(MatchView::Driving), follow::leave)
        .add_plugins(hands::plugin);
    #[cfg(feature = "dev")]
    if let Some(orbit) = orbit::Orbit::from_env() {
        app.insert_resource(orbit)
            .add_systems(PostUpdate, orbit::orbit.in_set(MoveCamera).after(free::fly));
    } else if let Some(tv) = tv::Tv::from_env() {
        app.insert_resource(tv)
            .add_systems(PostUpdate, tv::film.in_set(MoveCamera).after(free::fly));
    }
}
