//! Mouse, gamepad and what every key does.

use super::Rebuild;
use crate::rows::{group, number, row, switch};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange, observe};
use client_base::input::{BindGroup, Bindings, Control, Device, Listening, Rebound};
use client_base::prefs::ControlPrefs;
use client_ui::{self as ui, *};

/// Width of the buttons that show a key.
const KEY_WIDTH: f32 = 220.0;

macro_rules! amount {
    ($label:literal, $help:literal, $prefs:expr, $field:ident, $spec:expr) => {
        number(
            $label,
            $help,
            $spec($prefs.$field).width(340.0),
            |ev: On<ValueChange<f32>>, mut prefs: ResMut<ControlPrefs>| prefs.$field = ev.value,
        )
    };
}

pub(super) fn build(
    list: In<Entity>,
    mut commands: Commands,
    prefs: Res<ControlPrefs>,
    bindings: Res<Bindings>,
) {
    let speed = |now: f32| {
        SliderSpec::new(0.1, 3.0, now)
            .format(SliderFormat::Hundredths)
            .step(0.05)
    };
    let share = |now: f32| SliderSpec::new(0.0, 1.0, now).percent().step(0.05);
    commands.entity(*list).with_children(|rows| {
        rows.spawn(group("Aiming"));
        rows.spawn(amount!(
            "Mouse speed",
            "How far the view turns for the same move of the mouse.",
            prefs,
            mouse_speed,
            speed
        ));
        rows.spawn(amount!(
            "Stick speed",
            "How fast the right stick turns the view.",
            prefs,
            stick_speed,
            speed
        ));
        rows.spawn(switch(
            "Up is down",
            "Turns the up and down of the view around.",
            prefs.invert_y,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<ControlPrefs>| prefs.invert_y = ev.value,
        ));
        rows.spawn(switch(
            "Gamepad aim help",
            "With the stick the view slows down a little over a target.",
            prefs.aim_assist,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<ControlPrefs>| {
                prefs.aim_assist = ev.value;
            },
        ));
        rows.spawn(group("Feel"));
        rows.spawn(amount!(
            "Stick dead zone",
            "Raise it if the car steers while nobody touches the stick.",
            prefs,
            dead_zone,
            |now| SliderSpec::new(0.0, 0.5, now).percent().step(0.01)
        ));
        rows.spawn(amount!(
            "Rumble",
            "How strongly the gamepad shakes.",
            prefs,
            rumble,
            share
        ));
        rows.spawn(amount!(
            "Camera shake",
            "Hits and explosions shake the view.",
            prefs,
            shake,
            share
        ));
        for part in BindGroup::ALL {
            rows.spawn(group(part.label()));
            for control in Control::ALL.into_iter().filter(|c| c.group() == part) {
                rows.spawn(row(
                    control.label(),
                    "Left: keyboard and mouse. Right: gamepad. Press one, then the new key.",
                    (
                        Node {
                            column_gap: px(space::M),
                            ..default()
                        },
                        children![
                            key_button(&bindings, control, Device::Desk),
                            key_button(&bindings, control, Device::Pad),
                        ],
                    ),
                ));
            }
        }
        rows.spawn(row(
            "All keys as they were",
            "Brings back the keys the game came with.",
            (
                button(ButtonSpec::new("Reset").small()),
                observe(
                    |_: On<Activate>, mut bindings: ResMut<Bindings>, mut commands: Commands| {
                        bindings.reset();
                        commands.trigger(Rebuild);
                    },
                ),
            ),
        ));
    });
}

fn key_button(bindings: &Bindings, control: Control, device: Device) -> impl Bundle + use<> {
    let keys = bindings
        .text(control, device)
        .unwrap_or_else(|| "-".to_owned());
    (
        button(ButtonSpec::new(keys).small().wide(KEY_WIDTH)),
        observe(
            move |_: On<Activate>,
                  mut listening: ResMut<Listening>,
                  mut toasts: MessageWriter<Toast>| {
                if control.is_fixed(device) {
                    toasts.write(Toast::info("The stick cannot be changed"));
                } else {
                    listening.start(control, device);
                }
            },
        ),
    )
}

/// Covers the screen while a new key is awaited, and keeps the keys away from the menu.
#[derive(Component)]
struct Prompt;

fn prompt(control: Control, device: Device) -> impl Bundle {
    let what = match device {
        Device::Desk => "Press a key, a mouse button or turn the wheel",
        Device::Pad => "Press a button on the gamepad",
    };
    (
        Prompt,
        Name::new("Key prompt"),
        NavScope::COVER,
        GlobalZIndex(110),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(color::DIM),
        children![(
            card_with(|node| {
                node.align_items = AlignItems::Center;
                node.padding = UiRect::all(px(space::XL));
            }),
            children![
                display(control.label(), size::HEADING, color::ORANGE_DEEP),
                ui::text(what, Face::Bold, size::LABEL, color::INK),
                caption("Esc or Start cancels"),
            ],
        )],
    )
}

/// The prompt is there exactly as long as a key is awaited.
fn show_prompt(
    listening: Res<Listening>,
    prompts: Query<Entity, With<Prompt>>,
    mut commands: Commands,
) {
    match (listening.row(), prompts.iter().next()) {
        (Some((control, device)), None) => {
            commands.spawn(prompt(control, device));
        }
        (None, Some(prompt)) => commands.entity(prompt).despawn(),
        _ => {}
    }
}

fn announce(
    mut rebound: MessageReader<Rebound>,
    mut toasts: MessageWriter<Toast>,
    mut commands: Commands,
) {
    for change in rebound.read() {
        let Some(press) = change.press else { continue };
        commands.trigger(Rebuild);
        if let Some(loser) = change.taken_from {
            toasts.write(Toast::info(format!(
                "{} was taken from {}",
                press.label(),
                loser.label()
            )));
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    // After the menu has looked at this frame's keys: the one that ends the prompt must not press
    // anything behind it.
    app.add_systems(Update, (show_prompt, announce).after(Navigate));
}
