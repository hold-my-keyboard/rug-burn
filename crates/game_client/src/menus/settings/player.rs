//! The player's name and what is on the screen while driving.

use crate::menus::rows::{group, number, row, switch};
use crate::prefs::{HudPrefs, NAME_LENGTH, Profile, clean_name};
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::{ValueChange, observe};

pub(super) fn build(
    list: In<Entity>,
    mut commands: Commands,
    prefs: Res<HudPrefs>,
    profile: Res<Profile>,
) {
    commands.entity(*list).with_children(|rows| {
        rows.spawn(row(
            "Your name",
            "On the scoreboard, and for the others in a network game.",
            (
                text_field(
                    FieldSpec::new(profile.name.clone())
                        .most(NAME_LENGTH)
                        .empty_hint("Player")
                        .clean(clean_name),
                ),
                observe(|ev: On<FieldEdited>, mut profile: ResMut<Profile>| {
                    if ev.how.is_finished() {
                        profile.name.clone_from(&ev.text);
                    }
                }),
            ),
        ));
        rows.spawn(group("While driving"));
        rows.spawn(number(
            "Size",
            "Size of all instruments.",
            SliderSpec::new(0.6, 1.6, prefs.scale)
                .percent()
                .step(0.05)
                .width(340.0),
            |ev: On<ValueChange<f32>>, mut prefs: ResMut<HudPrefs>| prefs.scale = ev.value,
        ));
        rows.spawn(number(
            "Opacity",
            "How solid the instruments are.",
            SliderSpec::new(0.2, 1.0, prefs.opacity)
                .percent()
                .step(0.05)
                .width(340.0),
            |ev: On<ValueChange<f32>>, mut prefs: ResMut<HudPrefs>| prefs.opacity = ev.value,
        ));
        rows.spawn(switch(
            "Only the essentials",
            "Crosshair, damage and what the mode needs, nothing else.",
            prefs.minimal,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<HudPrefs>| prefs.minimal = ev.value,
        ));
        rows.spawn(switch(
            "Colour-blind help",
            "Teams differ by shape as well as by colour.",
            prefs.color_blind,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<HudPrefs>| prefs.color_blind = ev.value,
        ));
        rows.spawn(switch(
            "Performance overlay",
            "Frame times and what the graphics card is doing. F3 does the same.",
            prefs.telemetry,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<HudPrefs>| prefs.telemetry = ev.value,
        ));
    });
}
