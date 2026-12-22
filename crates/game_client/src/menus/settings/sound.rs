//! Volumes.

use crate::menus::rows::{number, switch};
use crate::prefs::AudioPrefs;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;

macro_rules! volume {
    ($label:literal, $help:literal, $prefs:expr, $field:ident) => {
        number(
            $label,
            $help,
            SliderSpec::new(0.0, 1.0, $prefs.$field)
                .percent()
                .step(0.05)
                .width(380.0),
            |ev: On<ValueChange<f32>>, mut prefs: ResMut<AudioPrefs>| prefs.$field = ev.value,
        )
    };
}

pub(super) fn build(list: In<Entity>, mut commands: Commands, prefs: Res<AudioPrefs>) {
    commands.entity(*list).with_children(|rows| {
        rows.spawn(volume!(
            "Everything",
            "On top of all the others.",
            prefs,
            master
        ));
        rows.spawn(volume!("Music", "The band in the toy radio.", prefs, music));
        rows.spawn(volume!(
            "Engines",
            "Motors, belts and hover fans.",
            prefs,
            engines
        ));
        rows.spawn(volume!(
            "Effects",
            "Weapons, crashes, tyres and explosions.",
            prefs,
            effects
        ));
        rows.spawn(volume!(
            "The room",
            "Birds outside, the clock, the fan.",
            prefs,
            world
        ));
        rows.spawn(volume!(
            "Menu and announcer",
            "Clicks, and the voice that counts down.",
            prefs,
            interface
        ));
        rows.spawn(switch(
            "Quiet in the background",
            "Silence while another window is in front.",
            prefs.mute_in_background,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<AudioPrefs>| {
                prefs.mute_in_background = ev.value;
            },
        ));
    });
}
