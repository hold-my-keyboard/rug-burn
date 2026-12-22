//! How the scene is drawn: every field of [`RenderSettings`] that is a matter of taste or speed.

use super::Rebuild;
use crate::menus::rows::{choice, group, nearest, number, row, switch};
use crate::prefs::GraphicsPrefs;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange, observe};
use bevy::window::PrimaryWindow;
use render_rt::prelude::*;

const FRAME_RATES: [u32; 9] = [0, 30, 60, 90, 120, 144, 165, 240, 360];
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
        rows.spawn(group("Resolution"));
        resolution_rows(rows, &now);
        rows.spawn(group("Light"));
        light_rows(rows, &now, mode, &capabilities);
        rows.spawn(group("Lens and air"));
        rows.spawn(switch_row!(
            "Miniature lens",
            "The macro lens of a toy photographer: sharp on your car, soft in front and behind.",
            now,
            lens_blur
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
    let mut options: Vec<String> = QualityTier::ALL
        .iter()
        .map(|t| t.label().to_owned())
        .collect();
    let mut index = QualityTier::ALL
        .iter()
        .position(|t| *t == now.tier)
        .unwrap_or(0);
    if *now != RenderSettings::for_screen(now.tier, screen) {
        options.push("My own mix".to_owned());
        index = options.len() - 1;
    }
    rows.spawn(choice(
        "Quality",
        format!(
            "Sets everything below at once. Your graphics card: {}.",
            if capabilities.adapter.is_empty() {
                "unknown"
            } else {
                &capabilities.adapter
            }
        ),
        options,
        index,
        move |ev: On<StepperChanged>, mut prefs: ResMut<GraphicsPrefs>, mut commands: Commands| {
            if let Some(tier) = QualityTier::ALL.get(ev.index) {
                prefs.render = Some(RenderSettings::for_screen(*tier, screen));
                commands.trigger(Rebuild);
            }
        },
    ));
    if prefs.render.is_some() {
        rows.spawn(row(
            "Fit to this computer",
            "Forgets your changes and picks what suits your graphics card and screen.",
            (
                button(ButtonSpec::new("Fit").small()),
                observe(
                    move |_: On<Activate>,
                          mut prefs: ResMut<GraphicsPrefs>,
                          mut settings: ResMut<RenderSettings>,
                          capabilities: Res<RenderCapabilities>,
                          mut commands: Commands| {
                        prefs.render = None;
                        let tier = QualityTier::detect(&capabilities, screen);
                        *settings = RenderSettings::for_screen(tier, screen);
                        prefs.fitted = Some(settings.clone());
                        commands.trigger(Rebuild);
                    },
                ),
            ),
        ));
    }
}

fn resolution_rows(rows: &mut ChildSpawnerCommands, now: &RenderSettings) {
    rows.spawn(number(
        "Render scale",
        "How many pixels are really drawn, per side. The upscaler fills in the rest.",
        SliderSpec::new(0.25, 1.0, now.render_scale)
            .percent()
            .step(0.05)
            .width(320.0),
        |ev: On<ValueChange<f32>>, mut prefs: ResMut<GraphicsPrefs>, now: Res<RenderSettings>| {
            edit(&mut prefs, &now, |s| s.render_scale = ev.value);
        },
    ));
    let target = now.dynamic_fps.map_or(0, |f| f.round() as u32);
    rows.spawn(choice(
        "Hold frame rate",
        "Lowers the render scale by itself for as long as the picture gets slower than this.",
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
            "Lowest scale",
            "It never goes below this to hold the frame rate.",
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
            "All rays: light, shadows and reflections as in a real room. Some rays: faster. \
             Shadow maps: fastest."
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
            "50% traces one ray for every four pixels.",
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
