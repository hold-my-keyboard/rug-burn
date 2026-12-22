//! The window, vsync and the frame limiter.

use super::Rebuild;
use crate::menus::rows::{choice, nearest, switch};
use crate::prefs::{GraphicsPrefs, ScreenMode};
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;
use bevy::window::Monitor;

const LIMITS: [u32; 10] = [0, 30, 60, 72, 90, 120, 144, 165, 240, 360];
/// Window sizes on offer, as far as they fit on the largest monitor.
const SIZES: [UVec2; 12] = [
    UVec2::new(1280, 720),
    UVec2::new(1600, 900),
    UVec2::new(1920, 1080),
    UVec2::new(2560, 1080),
    UVec2::new(2560, 1440),
    UVec2::new(3440, 1440),
    UVec2::new(3840, 1600),
    UVec2::new(3840, 2160),
    UVec2::new(5120, 1440),
    UVec2::new(5120, 2160),
    UVec2::new(5120, 2880),
    UVec2::new(7680, 2160),
];

/// The sizes that fit, with the current one among them whatever it is.
fn sizes(now: UVec2, monitors: &Query<&Monitor>) -> Vec<UVec2> {
    let largest = monitors
        .iter()
        .map(|m| UVec2::new(m.physical_width, m.physical_height))
        .fold(UVec2::ZERO, UVec2::max);
    let mut sizes: Vec<UVec2> = SIZES
        .into_iter()
        .filter(|s| largest == UVec2::ZERO || s.cmple(largest).all())
        .collect();
    if !sizes.contains(&now) {
        sizes.push(now);
        sizes.sort_by_key(|s| (s.x * s.y, s.x));
    }
    sizes
}

pub(super) fn build(
    list: In<Entity>,
    mut commands: Commands,
    prefs: Res<GraphicsPrefs>,
    monitors: Query<&Monitor>,
) {
    let windowed = prefs.screen == ScreenMode::Windowed;
    let sizes = sizes(prefs.window, &monitors);
    commands.entity(*list).with_children(|rows| {
        rows.spawn(choice(
            "Window",
            "Fullscreen keeps the resolution of your desktop.",
            ScreenMode::ALL
                .iter()
                .map(|m| m.label().to_owned())
                .collect(),
            usize::from(!windowed),
            |ev: On<StepperChanged>, mut prefs: ResMut<GraphicsPrefs>, mut commands: Commands| {
                if let Some(mode) = ScreenMode::ALL.get(ev.index) {
                    prefs.screen = *mode;
                    commands.trigger(Rebuild);
                }
            },
        ));
        if windowed {
            rows.spawn(choice(
                "Window size",
                "The menus keep to the middle on very wide screens.",
                sizes.iter().map(|s| format!("{} x {}", s.x, s.y)).collect(),
                sizes.iter().position(|s| *s == prefs.window).unwrap_or(0),
                |ev: On<StepperChanged>,
                 mut prefs: ResMut<GraphicsPrefs>,
                 monitors: Query<&Monitor>| {
                    if let Some(size) = self::sizes(prefs.window, &monitors).get(ev.index) {
                        prefs.window = *size;
                    }
                },
            ));
        }
        rows.spawn(switch(
            "Vertical sync",
            "Waits for the screen: no tearing, a little more delay.",
            prefs.vsync,
            |ev: On<ValueChange<bool>>, mut prefs: ResMut<GraphicsPrefs>| prefs.vsync = ev.value,
        ));
        rows.spawn(choice(
            "Frame limit",
            "Never draws faster than this. Keeps the computer cool and quiet.",
            LIMITS
                .iter()
                .map(|l| {
                    if *l == 0 {
                        "None".to_owned()
                    } else {
                        format!("{l} FPS")
                    }
                })
                .collect(),
            nearest(&LIMITS, prefs.frame_limit),
            |ev: On<StepperChanged>, mut prefs: ResMut<GraphicsPrefs>| {
                prefs.frame_limit = LIMITS.get(ev.index).copied().unwrap_or(0);
            },
        ));
    });
}
