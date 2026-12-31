//! `settings.ron` in the user's config folder.
//!
//! Each group is a section of its own. A section that cannot be read (an old version, a typo after
//! editing by hand) falls back to its defaults and says so in the log; the others still count.
//! Numbers that make no sense are brought into range, see `limits.rs`.

use super::{
    AudioPrefs, ControlPrefs, DrivePrefs, GraphicsPrefs, HudPrefs, PlayerBuild, Profile, clean_name,
};
use crate::input::Bindings;
use bevy::app::{AppExit, OnAppExitSystems};
use bevy::prelude::*;
use bevy::tasks::IoTaskPool;
use core_sim::prelude::MatchConfig;
use ron::value::RawValue;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Seconds after the last change before the file is written: dragging a slider is one save.
const SETTLE: f32 = 0.8;

/// Everything in the file. Read before the window opens, because the window depends on it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub profile: Profile,
    pub graphics: GraphicsPrefs,
    pub audio: AudioPrefs,
    pub controls: ControlPrefs,
    pub driving: DrivePrefs,
    pub bindings: Bindings,
    pub hud: HudPrefs,
    pub build: PlayerBuild,
}

/// A section that falls back to its defaults by itself when it cannot be read.
#[derive(Default)]
struct Lenient<T>(T);

impl<'de, T: DeserializeOwned + Default> Deserialize<'de> for Lenient<T> {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let raw = Box::<RawValue>::deserialize(from)?;
        Ok(Self(raw.into_rust().unwrap_or_else(|error| {
            let name = std::any::type_name::<T>();
            let name = name.rsplit("::").next().unwrap_or(name);
            // Read before the log is set up, so it goes straight to the terminal.
            eprintln!("settings: {name} is not readable ({error}), using the defaults");
            T::default()
        })))
    }
}

/// The file as text in.
#[derive(Deserialize, Default)]
#[serde(default)]
struct Sections {
    profile: Lenient<Profile>,
    rules: Lenient<MatchConfig>,
    graphics: Lenient<GraphicsPrefs>,
    audio: Lenient<AudioPrefs>,
    controls: Lenient<ControlPrefs>,
    driving: Lenient<DrivePrefs>,
    bindings: Lenient<Bindings>,
    hud: Lenient<HudPrefs>,
    build: Lenient<PlayerBuild>,
}

/// The file as text out.
#[derive(Serialize)]
struct Written<'a> {
    profile: &'a Profile,
    rules: &'a MatchConfig,
    graphics: &'a GraphicsPrefs,
    audio: &'a AudioPrefs,
    controls: &'a ControlPrefs,
    driving: &'a DrivePrefs,
    bindings: &'a Bindings,
    hud: &'a HudPrefs,
    build: &'a PlayerBuild,
}

impl Saved {
    fn parse(text: &str) -> Result<Self, String> {
        let parts: Sections = ron::from_str(text).map_err(|e| e.to_string())?;
        let mut saved = Self {
            profile: Profile {
                rules: parts.rules.0.normalized(),
                ..parts.profile.0
            },
            graphics: parts.graphics.0.repaired(),
            audio: parts.audio.0.repaired(),
            controls: parts.controls.0.repaired(),
            driving: parts.driving.0.repaired(),
            bindings: parts.bindings.0.repaired(),
            hud: parts.hud.0.repaired(),
            build: parts.build.0,
        };
        saved.profile.name = clean_name(&saved.profile.name);
        saved.build.0 = saved.build.0.sanitized();
        Ok(saved)
    }

    /// What the command line has set for this run is left out, the player's own takes its place.
    fn print(&self) -> String {
        let written = Written {
            profile: &self.profile,
            rules: self
                .profile
                .kept_rules
                .as_ref()
                .unwrap_or(&self.profile.rules),
            graphics: &self.graphics,
            audio: &self.audio,
            controls: &self.controls,
            driving: &self.driving,
            bindings: &self.bindings,
            hud: &self.hud,
            build: self.profile.kept_build.as_ref().unwrap_or(&self.build),
        };
        ron::ser::to_string_pretty(&written, ron::ser::PrettyConfig::default()).unwrap_or_default()
    }

    /// The player's file, or the defaults on the first start. A file that is broken as a whole is
    /// kept next to it as `settings.broken.ron`.
    pub fn read() -> Self {
        let Some(path) = path() else {
            return Self::default();
        };
        let Ok(text) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        Self::parse(&text).unwrap_or_else(|error| {
            eprintln!(
                "{} is damaged ({error}); starting with defaults",
                path.display()
            );
            let _ = std::fs::rename(&path, path.with_extension("broken.ron"));
            Self::default()
        })
    }

    /// Puts every group into the world.
    pub fn insert(self, app: &mut App) {
        app.insert_resource(self.profile)
            .insert_resource(self.graphics)
            .insert_resource(self.audio)
            .insert_resource(self.controls)
            .insert_resource(self.driving)
            .insert_resource(self.bindings)
            .insert_resource(self.hud)
            .insert_resource(self.build);
    }
}

fn path() -> Option<PathBuf> {
    dirs::config_dir().map(|folder| folder.join(core_sim::brand::FOLDER).join("settings.ron"))
}

/// Writes next to the file and renames, so a crash never leaves half of it.
fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let temporary = path.with_extension("ron.tmp");
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path)
}

/// Present only when settings are remembered, which scripted runs do not do.
#[derive(Resource)]
pub struct Remember;

fn save(
    time: Res<Time<Real>>,
    groups: (
        Res<Profile>,
        Res<GraphicsPrefs>,
        Res<AudioPrefs>,
        Res<ControlPrefs>,
        Res<DrivePrefs>,
        Res<Bindings>,
        Res<HudPrefs>,
        Res<PlayerBuild>,
    ),
    mut exits: MessageReader<AppExit>,
    mut wait: Local<Option<Timer>>,
    mut last: Local<Option<String>>,
) {
    let (profile, graphics, audio, controls, driving, bindings, hud, build) = groups;
    let changed = profile.is_changed()
        || graphics.is_changed()
        || audio.is_changed()
        || controls.is_changed()
        || driving.is_changed()
        || bindings.is_changed()
        || hud.is_changed()
        || build.is_changed();
    if changed {
        *wait = Some(Timer::new(Duration::from_secs_f32(SETTLE), TimerMode::Once));
    }
    let leaving = exits.read().count() > 0;
    let due = match wait.as_mut() {
        Some(timer) => timer.tick(time.delta()).is_finished() || leaving,
        None => false,
    };
    if !due {
        return;
    }
    *wait = None;
    let text = Saved {
        profile: profile.clone(),
        graphics: graphics.clone(),
        audio: *audio,
        controls: *controls,
        driving: *driving,
        bindings: bindings.clone(),
        hud: *hud,
        build: build.clone(),
    }
    .print();
    // The resources count as changed in the first frame, and some writes change nothing.
    if last.as_ref() == Some(&text) {
        return;
    }
    *last = Some(text.clone());
    let Some(path) = path() else { return };
    let store = move || {
        if let Err(error) = write(&path, &text) {
            warn!("cannot save the settings to {}: {error}", path.display());
        }
    };
    if leaving {
        store();
    } else {
        IoTaskPool::get().spawn(async move { store() }).detach();
    }
}

pub(super) fn plugin(app: &mut App) {
    // After the window has asked to close: what was changed a moment before is saved as well.
    app.add_systems(
        Last,
        save.in_set(OnAppExitSystems)
            .run_if(resource_exists::<Remember>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::prelude::*;
    use render_rt::prelude::*;

    fn unusual() -> Saved {
        Saved {
            profile: Profile {
                name: "Ada".into(),
                last_address: "10.0.0.5:6464".into(),
                ..default()
            },
            graphics: GraphicsPrefs {
                render: Some(RenderSettings::preset(QualityTier::Extreme)),
                frame_limit: 144,
                ..default()
            },
            audio: AudioPrefs {
                music: 0.0,
                ..default()
            },
            driving: DrivePrefs {
                speed: 0.85,
                bounce: 0.0,
                camera_height: 1.4,
                ..default()
            },
            build: PlayerBuild(Loadout::stock(Shell::Skiff)),
            ..default()
        }
    }

    #[test]
    fn settings_survive_the_file() {
        let saved = unusual();
        assert_eq!(Saved::parse(&saved.print()).unwrap(), saved);
    }

    #[test]
    fn rules_of_the_command_line_are_not_saved() {
        let mut saved = unusual();
        let own = saved.profile.rules.clone();
        saved.profile.rules = MatchConfig::for_mode(GameMode::RaceToKill);
        saved.profile.kept_rules = Some(own.clone());
        assert_eq!(Saved::parse(&saved.print()).unwrap().profile.rules, own);
    }

    #[test]
    fn the_car_of_the_command_line_is_not_saved() {
        let mut saved = unusual();
        let own = saved.build.clone();
        saved.build = PlayerBuild(Loadout::stock(Shell::Dustmite));
        saved.profile.kept_build = Some(own.clone());
        assert_eq!(Saved::parse(&saved.print()).unwrap().build, own);
    }

    #[test]
    fn a_broken_section_does_not_take_the_others_with_it() {
        let text = unusual()
            .print()
            .replace("frame_limit: 144", "frame_limit: \"lots\"");
        let saved = Saved::parse(&text).unwrap();
        assert_eq!(saved.graphics, GraphicsPrefs::default());
        assert_eq!(saved.profile.name, "Ada");
        assert_eq!(saved.audio.music, 0.0);
    }

    #[test]
    fn rules_of_an_older_version_do_not_cost_the_name() {
        let text = unusual()
            .print()
            .replace("combatants", "number_of_cars_in_version_1");
        let saved = Saved::parse(&text).unwrap();
        assert_eq!(saved.profile.rules, MatchConfig::default());
        assert_eq!(saved.profile.name, "Ada");
    }

    #[test]
    fn missing_parts_take_their_defaults() {
        assert_eq!(Saved::parse("()").unwrap(), Saved::default());
        let saved = Saved::parse("(audio: (master: 0.25))").unwrap();
        assert_eq!(saved.audio.master, 0.25);
        assert_eq!(saved.audio.engines, AudioPrefs::default().engines);
        assert_eq!(saved.driving, DrivePrefs::default(), "from before the page");
        let saved = Saved::parse("(driving: (lane_help: 0.5))").unwrap();
        assert_eq!((saved.driving.lane_help, saved.driving.speed), (0.5, 1.0));
        assert!(Saved::parse("not a settings file").is_err());
    }

    #[test]
    fn nonsense_written_by_hand_does_no_harm() {
        let wild = Saved {
            profile: Profile {
                rules: MatchConfig {
                    combatants: 200,
                    minutes: f32::NAN,
                    laps: 0,
                    ..default()
                },
                ..default()
            },
            graphics: GraphicsPrefs {
                render: Some(RenderSettings {
                    render_scale: f32::NAN,
                    bounces: 0,
                    ..default()
                }),
                window: UVec2::new(0, 99_999),
                ..default()
            },
            audio: AudioPrefs {
                master: 80.0,
                music: f32::INFINITY,
                ..default()
            },
            controls: ControlPrefs {
                mouse_speed: -3.0,
                dead_zone: 1.0,
                ..default()
            },
            driving: DrivePrefs {
                speed: 50.0,
                grip: f32::NAN,
                bounce: -1.0,
                camera_distance: 0.0,
                ..default()
            },
            hud: HudPrefs {
                scale: 0.0,
                opacity: f32::NAN,
                ..default()
            },
            ..default()
        };
        let saved = Saved::parse(&wild.print()).unwrap();
        assert_eq!(
            saved.profile.rules,
            saved.profile.rules.clone().normalized()
        );
        assert_eq!(saved.graphics.window, UVec2::new(640, 16384));
        let render = saved.graphics.render.unwrap();
        assert_eq!((render.render_scale, render.bounces), (1.0, 1));
        assert_eq!(saved.audio.master, 1.0);
        assert_eq!(saved.audio.music, AudioPrefs::default().music);
        assert_eq!(saved.controls.mouse_speed, 0.1);
        assert_eq!(saved.controls.dead_zone, 0.5);
        assert_eq!((saved.hud.scale, saved.hud.opacity), (0.6, 1.0));
        assert_eq!(
            saved.driving,
            DrivePrefs {
                speed: 1.6,
                bounce: 0.0,
                camera_distance: 0.7,
                ..default()
            }
        );
    }

    #[test]
    fn names_are_cleaned() {
        assert_eq!(clean_name("  Bob\n\u{7} "), "Bob");
        assert_eq!(clean_name("   "), "Player");
        assert_eq!(clean_name(&"x".repeat(80)).len(), super::super::NAME_LENGTH);
    }
}
