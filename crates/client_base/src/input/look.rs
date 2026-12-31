//! How far the player turns the view: mouse and right stick into angles.

use super::curves::AimStick;
use super::{Action, Controls, Grip};
use crate::prefs::ControlPrefs;
use bevy::prelude::*;
use leafwing_input_manager::prelude::*;

/// Radians per count of the mouse at normal speed: a mouse of 800 counts per inch turns all the way
/// around in nine centimetres.
const MOUSE: f32 = 0.0022;

/// What mouse and stick ask of the view this frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Resource)]
pub struct LookInput {
    /// Radians to turn by: x to the left, y up. The mouse says where to look.
    pub mouse: Vec2,
    /// Radians per second to turn with. The stick says how fast to get there.
    pub stick: Vec2,
    /// The stick was used last, not the mouse. The view then swings back sooner. Both get help with
    /// aiming, but only the stick slows down on a target.
    pub by_stick: bool,
}

pub(super) fn gather(
    time: Res<Time>,
    grip: Res<Grip>,
    prefs: Res<ControlPrefs>,
    controls: Query<&ActionState<Action>, With<Controls>>,
    mut stick: Local<AimStick>,
    mut look: ResMut<LookInput>,
) {
    let mut now = LookInput {
        by_stick: look.by_stick,
        ..default()
    };
    if let (true, Ok(actions)) = (grip.is_held(), controls.single()) {
        let flip = Vec2::new(1.0, if prefs.invert_y { -1.0 } else { 1.0 });
        let counts = actions.axis_pair(&Action::Look);
        now.mouse = -counts * MOUSE * prefs.mouse_speed * flip;
        let lean = actions.axis_pair(&Action::LookStick);
        let rate = stick.rate(lean, prefs.dead_zone, time.delta_secs());
        now.stick = rate * prefs.stick_speed * flip;
        if now.mouse != Vec2::ZERO {
            now.by_stick = false;
        } else if now.stick != Vec2::ZERO {
            now.by_stick = true;
        }
    }
    look.set_if_neq(now);
}
