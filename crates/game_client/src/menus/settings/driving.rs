//! How the cars drive, how much the game helps with it, and where the camera sits.

use super::Rebuild;
use crate::menus::rows::{group, number, row};
use crate::prefs::DrivePrefs;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange, observe};

/// A share of what the game was tuned for: 100 % is the usual.
macro_rules! amount {
    ($label:literal, $help:literal, $prefs:expr, $field:ident, $range:ident) => {{
        let [least, most] = DrivePrefs::$range;
        number(
            $label,
            $help,
            SliderSpec::new(least, most, $prefs.$field)
                .percent()
                .step(0.05)
                .width(340.0),
            |ev: On<ValueChange<f32>>, mut prefs: ResMut<DrivePrefs>| prefs.$field = ev.value,
        )
    }};
}

pub(super) fn build(list: In<Entity>, mut commands: Commands, prefs: Res<DrivePrefs>) {
    commands.entity(*list).with_children(|rows| {
        rows.spawn(group("How all cars drive"));
        rows.spawn(amount!(
            "Speed",
            "Top speed, pull and boost of every car, the bots too.",
            prefs,
            speed,
            SPEED
        ));
        rows.spawn(amount!(
            "Grip",
            "How well the tyres hold. With less of it the cars slide.",
            prefs,
            grip,
            GRIP
        ));
        rows.spawn(amount!(
            "Steering",
            "How fast a car turns, and how quickly its wheels follow your keys.",
            prefs,
            steering,
            STEERING
        ));
        rows.spawn(amount!(
            "Weight",
            "How heavily the cars sit on the floor. More keeps them down over bumps and jumps.",
            prefs,
            weight,
            WEIGHT
        ));
        rows.spawn(amount!(
            "Bounce",
            "How far crashes, shots and blasts throw the cars. 0% is not at all.",
            prefs,
            bounce,
            BOUNCE
        ));
        rows.spawn(group("Help"));
        rows.spawn(amount!(
            "Lane help",
            "Steers a little toward the middle of a track until you steer against it. 0% is off.",
            prefs,
            lane_help,
            HELP
        ));
        rows.spawn(amount!(
            "Aim help",
            "Pulls the guns onto a car next to the crosshair, with the mouse too. 0% is off.",
            prefs,
            aim_help,
            HELP
        ));
        rows.spawn(group("Camera"));
        rows.spawn(amount!(
            "Height",
            "How high the camera sits. From higher up you see more of the way ahead.",
            prefs,
            camera_height,
            CAMERA_HEIGHT
        ));
        rows.spawn(amount!(
            "Distance",
            "How far the camera stays behind your car.",
            prefs,
            camera_distance,
            CAMERA_DISTANCE
        ));
        rows.spawn(row(
            "Back to normal",
            "Everything on this page the way the game came.",
            (
                button(ButtonSpec::new("Reset").small()),
                observe(
                    |_: On<Activate>, mut prefs: ResMut<DrivePrefs>, mut commands: Commands| {
                        *prefs = DrivePrefs::default();
                        commands.trigger(Rebuild);
                    },
                ),
            ),
        ));
    });
}
