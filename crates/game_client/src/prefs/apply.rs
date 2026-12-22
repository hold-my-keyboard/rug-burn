//! Turns [`GraphicsPrefs`] into the renderer's settings, the window and the frame limiter.

use super::{GraphicsPrefs, ScreenMode};
use crate::cli::Args;
use bevy::prelude::*;
use bevy::window::{
    Monitor, MonitorSelection, PresentMode, PrimaryWindow, Window, WindowMode, WindowResolution,
};
use render_rt::prelude::*;
use std::time::{Duration, Instant};

/// The operating system sleeps longer than asked for by up to this much; the rest is waited out
/// awake.
const SLEEP_SLACK: Duration = Duration::from_micros(1200);

/// How the window looks on screen, from the settings and the command line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPlan {
    pub mode: WindowMode,
    pub size: UVec2,
    pub present: PresentMode,
}

impl WindowPlan {
    pub fn new(prefs: &GraphicsPrefs, args: &Args) -> Self {
        // A size on the command line means a window of that size, for this run only.
        let windowed = args.size.is_some() || prefs.screen == ScreenMode::Windowed;
        Self {
            mode: if windowed {
                WindowMode::Windowed
            } else {
                WindowMode::BorderlessFullscreen(MonitorSelection::Current)
            },
            size: args.size.unwrap_or(prefs.window),
            present: if prefs.vsync {
                PresentMode::AutoVsync
            } else {
                PresentMode::AutoNoVsync
            },
        }
    }

    pub fn window(self) -> Window {
        Window {
            title: core_sim::brand::TITLE.into(),
            name: Some(core_sim::brand::FOLDER.into()),
            resolution: WindowResolution::new(self.size.x, self.size.y),
            mode: self.mode,
            present_mode: self.present,
            ..default()
        }
    }
}

/// Keeps the window as the settings say. The size is only set when it changes in the settings, so
/// dragging the window's edge keeps working.
fn follow_window(
    prefs: Res<GraphicsPrefs>,
    args: Res<Args>,
    mut last: Local<Option<WindowPlan>>,
    mut windows: Query<&mut Window, With<PrimaryWindow>>,
) {
    if !prefs.is_changed() {
        return;
    }
    let plan = WindowPlan::new(&prefs, &args);
    let before = last.replace(plan);
    let Some(before) = before else {
        // The window was opened with this plan.
        return;
    };
    let Ok(mut window) = windows.single_mut() else {
        return;
    };
    if plan.present != before.present {
        window.present_mode = plan.present;
    }
    if plan.mode != before.mode {
        window.mode = plan.mode;
    }
    let resized = plan.size != before.size || plan.mode != before.mode;
    if resized && plan.mode == WindowMode::Windowed {
        window
            .resolution
            .set_physical_resolution(plan.size.x, plan.size.y);
    }
}

/// Holds the frame back until its turn. Vsync does this by itself; the limiter is for screens
/// faster than anybody needs and for quiet fans.
fn limit_frames(prefs: Res<GraphicsPrefs>, args: Res<Args>, mut next: Local<Option<Instant>>) {
    if prefs.frame_limit == 0 || args.scripted() {
        *next = None;
        return;
    }
    let step = Duration::from_secs_f64(1.0 / f64::from(prefs.frame_limit.max(15)));
    let now = Instant::now();
    if let Some(due) = *next
        && due > now
    {
        let wait = due - now;
        if wait > SLEEP_SLACK {
            std::thread::sleep(wait - SLEEP_SLACK);
        }
        while Instant::now() < due {
            std::hint::spin_loop();
        }
    }
    // Count from the planned time, not from now, so small errors do not add up. After a hitch
    // start afresh instead of racing to catch up.
    let base = match *next {
        Some(due) if now < due + step => due,
        _ => Instant::now(),
    };
    *next = Some(base + step);
}

/// The renderer runs with what the player picked, unless the command line says otherwise.
fn follow_render(
    prefs: Res<GraphicsPrefs>,
    mut last: Local<Option<RenderSettings>>,
    mut settings: ResMut<RenderSettings>,
) {
    if !prefs.is_changed() || prefs.render == *last {
        return;
    }
    let first = last.is_none();
    last.clone_from(&prefs.render);
    // At the start the command line has already been worked in; see [`first_settings`].
    if first && settings.is_added() {
        return;
    }
    if let Some(chosen) = &prefs.render {
        settings.set_if_neq(chosen.clone());
    }
}

/// What the renderer starts with: what the player saved, or a tier, with the command line's changes
/// on top.
pub fn first_settings(args: &Args, prefs: &GraphicsPrefs) -> RenderSettings {
    let screen = WindowPlan::new(prefs, args).size;
    let settings = match (args.tier, &prefs.render) {
        (Some(tier), _) => RenderSettings::for_screen(tier, screen),
        (None, Some(saved)) => saved.clone(),
        (None, None) => RenderSettings::for_screen(QualityTier::Recommended, screen),
    };
    with_overrides(settings, args)
}

fn with_overrides(mut settings: RenderSettings, args: &Args) -> RenderSettings {
    settings.rt = args.rt.unwrap_or(settings.rt);
    if let Some(scale) = args.scale {
        settings.render_scale = scale.clamp(0.25, 1.0);
        settings.dynamic_fps = None;
    }
    settings
}

/// Nothing was ever changed in the settings: takes the tier that suits the graphics card and the
/// screen. Before anything else, because the textures are made in the size of the tier.
fn fit_to_computer(
    prefs: Res<GraphicsPrefs>,
    args: Res<Args>,
    capabilities: Res<RenderCapabilities>,
    windows: Query<&Window, With<PrimaryWindow>>,
    monitors: Query<&Monitor>,
    mut settings: ResMut<RenderSettings>,
) {
    if prefs.render.is_some() || args.tier.is_some() || args.scripted() {
        return;
    }
    let Ok(window) = windows.single() else { return };
    // A fullscreen window has its final size only after a moment.
    let size = if window.mode == WindowMode::Windowed {
        window.physical_size()
    } else {
        monitors
            .iter()
            .map(|m| UVec2::new(m.physical_width, m.physical_height))
            .fold(window.physical_size(), UVec2::max)
    };
    let tier = QualityTier::detect(&capabilities, size);
    info!(
        "{} at {} x {}: {} settings",
        capabilities.adapter,
        size.x,
        size.y,
        tier.label()
    );
    *settings = with_overrides(RenderSettings::for_screen(tier, size), &args);
}

/// Remembers what the picture is like before anything can lower it.
fn note_the_start(settings: Res<RenderSettings>, mut prefs: ResMut<GraphicsPrefs>) {
    prefs.fitted = Some(settings.clone());
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(PreStartup, (fit_to_computer, note_the_start).chain());
    app.add_systems(PreUpdate, (follow_render, follow_window))
        .add_systems(Last, limit_frames);
}
