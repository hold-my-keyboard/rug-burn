//! How the scene is drawn: every field of [`RenderSettings`] that is a matter of taste or speed.

use super::Rebuild;
use crate::menus::rows::{choice, group, nearest, number, switch};
use crate::prefs::GraphicsPrefs;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::ValueChange;
use bevy::window::PrimaryWindow;
use render_rt::prelude::*;

const FRAME_RATES: [u32; 9] = [0, 30, 60, 90, 120, 144, 165, 240, 360];
/// Share of the pixels per side that are really drawn, in percent.
const UPSCALING: [(&str, u32); 5] = [
    ("Off", 100),
    ("Light, 85%", 85),
    ("Quality, 75%", 75),
    ("Balanced, 65%", 65),
    ("Performance, 50%", 50),
];
const TEXTURES: [u32; 4] = [256, 512, 1024, 2048];
const SHADOW_MAPS: [u32; 4] = [1024, 2048, 4096, 8192];

/// The lighting modes for players. `Reference` is for developers.
fn modes(capabilities: &RenderCapabilities) -> &'static [RtMode] {
    if capabilities.ray_queries {
        &[RtMode::Off, RtMode::Hybrid, RtMode::Full]
    } else {
        &[RtMode::Off]
    }
}

fn mode_label(mode: RtMode) -> &'static str {
    match mode {
        RtMode::Off => "Shadow maps",
        RtMode::Hybrid => "Some rays",
        RtMode::Full => "All rays",
        RtMode::Reference => "Reference",
    }
}

/// Changes one field, now and for the next start.
fn edit(
    prefs: &mut GraphicsPrefs,
    settings: &RenderSettings,
    change: impl FnOnce(&mut RenderSettings),
) {
    let mut wanted = prefs.chosen(settings);
    change(&mut wanted);
    prefs.render = Some(wanted.sanitized());
}

/// An on/off field of the settings as a row.
macro_rules! switch_row {
    ($label:literal, $help:literal, $now:expr, $field:ident) => {
        switch(
            $label,
            $help,
            $now.$field,
            |ev: On<ValueChange<bool>>,
             mut prefs: ResMut<GraphicsPrefs>,
             now: Res<RenderSettings>| {
                edit(&mut prefs, &now, |s| s.$field = ev.value);
            },
        )
    };
}

pub(super) fn build(
    list: In<Entity>,
    mut commands: Commands,
    prefs: Res<GraphicsPrefs>,
    running: Res<RenderSettings>,
    capabilities: Res<RenderCapabilities>,
    windows: Query<&Window, With<PrimaryWindow>>,
) {
    let screen = windows
        .single()
        .map_or(UVec2::new(1920, 1080), Window::physical_size);
    // What is chosen, not what a mode falls back to on this card.
    let now = prefs.chosen(&running);
    let mode = now.effective_rt(&capabilities);
    commands.entity(*list).with_children(|rows| {
        tier_rows(rows, &prefs, &now, &capabilities, screen);
        rows.spawn(group("Performance"));
        resolution_rows(rows, &now, screen);
        rows.spawn(group("Light"));
        light_rows(rows, &now, mode, &capabilities);
        rows.spawn(group("Lens and air"));
        rows.spawn(switch_row!(
            "Miniature lens",
            "The macro lens of a toy photographer, for menus and garage: soft in front and behind.",
            now,
            lens_blur
        ));
        rows.spawn(switch_row!(
            "Lens while driving",
            "The same while you drive. Off: everything near and far is sharp.",
            now,
            lens_blur_driving
        ));
        rows.spawn(switch_row!(
            "Film grain",
            "The fine noise of a film over the whole picture.",
            now,
            film_grain
        ));
        rows.spawn(switch_row!(
            "Sunbeams",
            "Light and dust in the air.",
            now,
            volumetrics
        ));
        rows.spawn(switch_row!(
            "Glow",
            "Bright lamps and explosions bleed a little light.",
            now,
            bloom
        ));
        rows.spawn(switch_row!(
            "Motion blur",
            "Fast things smear, as on film.",
            now,
            motion_blur
        ));
        rows.spawn(group("Detail"));
        detail_rows(rows, &now);
    });
}

fn tier_rows(
    rows: &mut ChildSpawnerCommands,
    prefs: &GraphicsPrefs,
    now: &RenderSettings,
    capabilities: &RenderCapabilities,
    screen: UVec2,
) {
    let mut options = vec!["Automatic".to_owned()];
    options.extend(QualityTier::ALL.map(|t| t.label().to_owned()));
    let mut index = 0;
    if prefs.render.is_some() {
        let tier = QualityTier::ALL.iter().position(|t| *t == now.tier);
        index = tier.map_or(0, |i| i + 1);
        if *now != RenderSettings::for_computer(now.tier, capabilities, screen) {
            options.push("My own mix".to_owned());
            index = options.len() - 1;
        }
    }
    rows.spawn(choice(
        "Quality",
        format!(
            "Sets everything below at once. Automatic: what suits your graphics card, {}.",
            if capabilities.adapter.is_empty() {
                "unknown"
            } else {
                &capabilities.adapter
            }
        ),
        options,
        index,
        move |ev: On<StepperChanged>,
              mut prefs: ResMut<GraphicsPrefs>,
              mut settings: ResMut<RenderSettings>,
              capabilities: Res<RenderCapabilities>,
              mut commands: Commands| {
            let fitted = |tier| RenderSettings::for_computer(tier, &capabilities, screen);
            match ev.index.checked_sub(1).map(|i| QualityTier::ALL.get(i)) {
                None => {
                    // Nothing to remember: the game picks again at every start.
                    prefs.render = None;
                    *settings = fitted(QualityTier::detect(&capabilities));
                    prefs.fitted = Some(settings.clone());
                }
                Some(Some(tier)) => prefs.render = Some(fitted(*tier)),
                Some(None) => return,
            }
            commands.trigger(Rebuild);
        },
    ));
}

/// The entry for a number of lines in the list of resolutions; 0 lines are those of the screen.
fn resolution_index(sizes: &[UVec2], lines: u32) -> usize {
    if lines == 0 {
        return 0;
    }
    let all: Vec<u32> = sizes.iter().map(|s| s.y).collect();
    nearest(&all, lines)
}

fn resolution_rows(rows: &mut ChildSpawnerCommands, now: &RenderSettings, screen: UVec2) {
    let sizes = RenderSettings::resolutions(screen);
    rows.spawn(choice(
        "Resolution",
        "Pixels of the picture. Fewer are faster, and stretched to fill the screen.",
        sizes.iter().map(|s| format!("{} x {}", s.x, s.y)).collect(),
        resolution_index(&sizes, now.resolution),
        move |ev: On<StepperChanged>,
              mut prefs: ResMut<GraphicsPrefs>,
              now: Res<RenderSettings>,
              mut commands: Commands| {
            let Some(size) = sizes.get(ev.index) else {
                return;
            };
            // The first is the screen's own, whatever screen that is next time.
            let lines = if ev.index == 0 { 0 } else { size.y };
            edit(&mut prefs, &now, |s| s.resolution = lines);
            commands.trigger(Rebuild);
        },
    ));
    let percent = (now.render_scale * 100.0).round() as u32;
    rows.spawn(choice(
        "Upscaling",
        "Draws only a share of these pixels per side and works out the rest: faster, but softer.",
        UPSCALING.map(|(label, _)| label.to_owned()).to_vec(),
        nearest(&UPSCALING.map(|(_, share)| share), percent),
        |ev: On<StepperChanged>,
         mut prefs: ResMut<GraphicsPrefs>,
         now: Res<RenderSettings>,
         mut commands: Commands| {
            if let Some((_, share)) = UPSCALING.get(ev.index) {
                edit(&mut prefs, &now, |s| {
                    s.render_scale = *share as f32 / 100.0;
                });
                commands.trigger(Rebuild);
            }
        },
    ));
    let target = now.dynamic_fps.map_or(0, |f| f.round() as u32);
    rows.spawn(choice(
        "Hold frame rate",
        "Upscales by itself, but only for as long as the picture gets slower than this.",
        FRAME_RATES
            .iter()
            .map(|f| {
                if *f == 0 {
                    "Off".to_owned()
                } else {
                    format!("{f} FPS")
                }
            })
            .collect(),
        nearest(&FRAME_RATES, target),
        |ev: On<StepperChanged>,
         mut prefs: ResMut<GraphicsPrefs>,
         now: Res<RenderSettings>,
         mut commands: Commands| {
            let rate = FRAME_RATES.get(ev.index).copied().unwrap_or(0);
            edit(&mut prefs, &now, |s| {
                s.dynamic_fps = (rate > 0).then_some(rate as f32);
            });
            commands.trigger(Rebuild);
        },
    ));
    if now.dynamic_fps.is_some() {
        rows.spawn(number(
            "Lowest share",
            "It never draws fewer pixels per side than this to hold the frame rate.",
            SliderSpec::new(0.25, 1.0, now.min_render_scale)
                .percent()
                .step(0.05)
                .width(320.0),
            |ev: On<ValueChange<f32>>,
             mut prefs: ResMut<GraphicsPrefs>,
             now: Res<RenderSettings>| {
                edit(&mut prefs, &now, |s| s.min_render_scale = ev.value);
            },
        ));
    }
}

fn light_rows(
    rows: &mut ChildSpawnerCommands,
    now: &RenderSettings,
    mode: RtMode,
    capabilities: &RenderCapabilities,
) {
    let modes = modes(capabilities);
    rows.spawn(choice(
        "Ray tracing",
        if capabilities.ray_queries {
            "All rays: light, shadows and reflections as in a real room. Some rays: about twice as \
             fast. Shadow maps: fastest."
                .to_owned()
        } else {
            format!(
                "This graphics card cannot trace rays (missing: {}).",
                capabilities.missing.join(", ")
            )
        },
        modes.iter().map(|m| mode_label(*m).to_owned()).collect(),
        modes.iter().position(|m| *m == mode).unwrap_or(0),
        |ev: On<StepperChanged>,
         mut prefs: ResMut<GraphicsPrefs>,
         now: Res<RenderSettings>,
         capabilities: Res<RenderCapabilities>,
         mut commands: Commands| {
            if let Some(mode) = self::modes(&capabilities).get(ev.index) {
                edit(&mut prefs, &now, |s| s.rt = *mode);
                commands.trigger(Rebuild);
            }
        },
    ));
    if mode == RtMode::Full {
        rows.spawn(number(
            "Light bounces",
            "How often light goes from wall to wall.",
            SliderSpec::new(1.0, 4.0, now.bounces as f32)
                .step(1.0)
                .width(320.0),
            |ev: On<ValueChange<f32>>,
             mut prefs: ResMut<GraphicsPrefs>,
             now: Res<RenderSettings>| {
                edit(&mut prefs, &now, |s| s.bounces = ev.value.round() as u32);
            },
        ));
    }
    if mode == RtMode::Hybrid {
        rows.spawn(number(
            "Ray resolution",
            "50% sends out rays from one of every four pixels.",
            SliderSpec::new(0.5, 1.0, now.rt_resolution)
                .percent()
                .step(0.05)
                .width(320.0),
            |ev: On<ValueChange<f32>>,
             mut prefs: ResMut<GraphicsPrefs>,
             now: Res<RenderSettings>| {
                edit(&mut prefs, &now, |s| s.rt_resolution = ev.value);
            },
        ));
    }
    if mode != RtMode::Off {
        rows.spawn(switch_row!(
            "Clean up noise",
            "Turns the grainy rays into a smooth picture.",
            now,
            denoise
        ));
    }
    if mode == RtMode::Off {
        rows.spawn(number(
            "Sun shadow steps",
            "With more steps the sun's shadows stay sharp from near to far.",
            SliderSpec::new(1.0, 4.0, now.shadow_cascades as f32)
                .step(1.0)
                .width(320.0),
            |ev: On<ValueChange<f32>>,
             mut prefs: ResMut<GraphicsPrefs>,
             now: Res<RenderSettings>| {
                edit(&mut prefs, &now, |s| {
                    s.shadow_cascades = ev.value.round() as u32;
                });
            },
        ));
        rows.spawn(switch_row!(
            "Soft corners",
            "Darkens where things touch and in crevices.",
            now,
            ssao
        ));
        rows.spawn(switch_row!(
            "Contact shadows",
            "Fine shadows right under small things.",
            now,
            contact_shadows
        ));
        rows.spawn(switch_row!(
            "Reflections",
            "Shiny floors mirror what is on the screen.",
            now,
            ssr
        ));
    }
    if mode != RtMode::Full {
        rows.spawn(choice(
            "Shadow detail",
            "Size of the shadow maps.",
            SHADOW_MAPS.iter().map(ToString::to_string).collect(),
            nearest(&SHADOW_MAPS, now.shadow_map_size),
            |ev: On<StepperChanged>, mut prefs: ResMut<GraphicsPrefs>, now: Res<RenderSettings>| {
                if let Some(size) = SHADOW_MAPS.get(ev.index) {
                    edit(&mut prefs, &now, |s| s.shadow_map_size = *size);
                }
            },
        ));
        rows.spawn(number(
            "Lamps with shadows",
            "How many lamps and headlights throw shadows at the same time.",
            SliderSpec::new(0.0, 16.0, now.shadowed_lights as f32)
                .step(1.0)
                .width(320.0),
            |ev: On<ValueChange<f32>>,
             mut prefs: ResMut<GraphicsPrefs>,
             now: Res<RenderSettings>| {
                edit(&mut prefs, &now, |s| {
                    s.shadowed_lights = ev.value.round() as u32;
                });
            },
        ));
    }
}

fn detail_rows(rows: &mut ChildSpawnerCommands, now: &RenderSettings) {
    rows.spawn(choice(
        "Surface detail",
        "Size of the textures. Takes effect at the next start.",
        TEXTURES.iter().map(ToString::to_string).collect(),
        nearest(&TEXTURES, now.texture_size),
        |ev: On<StepperChanged>, mut prefs: ResMut<GraphicsPrefs>, now: Res<RenderSettings>| {
            if let Some(size) = TEXTURES.get(ev.index) {
                edit(&mut prefs, &now, |s| s.texture_size = *size);
            }
        },
    ));
    rows.spawn(number(
        "Model detail",
        "How far away models keep their full shape.",
        SliderSpec::new(0.5, 3.0, now.lod_bias)
            .format(SliderFormat::Times)
            .step(0.25)
            .width(320.0),
        |ev: On<ValueChange<f32>>, mut prefs: ResMut<GraphicsPrefs>, now: Res<RenderSettings>| {
            edit(&mut prefs, &now, |s| s.lod_bias = ev.value);
        },
    ));
    rows.spawn(number(
        "Particles",
        "Smoke, sparks, fluff and splinters.",
        SliderSpec::new(0.1, 2.0, now.particles)
            .format(SliderFormat::Times)
            .step(0.1)
            .width(320.0),
        |ev: On<ValueChange<f32>>, mut prefs: ResMut<GraphicsPrefs>, now: Res<RenderSettings>| {
            edit(&mut prefs, &now, |s| s.particles = ev.value);
        },
    ));
}
