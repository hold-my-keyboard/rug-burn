//! What the player has set, and what the game remembers between two starts.
//!
//! Every group is a resource of its own, so whoever reads the volumes does not wake up when the
//! mouse speed changes:
//!
//! | Resource | Written by | Read by |
//! | :-- | :-- | :-- |
//! | [`Profile`] | menus | lobby, match setup |
//! | [`GraphicsPrefs`] | settings screen | [`apply`]: becomes `RenderSettings` and the window |
//! | [`AudioPrefs`] | settings screen | `audio` |
//! | [`ControlPrefs`] | settings screen | `camera`, `input` |
//! | [`DrivePrefs`] | settings screen | [`feel`]: the cars; `camera`, `input` |
//! | [`HudPrefs`] | settings screen | `hud` |
//! | [`PlayerBuild`] | `garage` | matches, lobby, menu |
//! | [`Bindings`](crate::input::Bindings) | settings screen | `input` |
//!
//! Changing one of them is all there is to do: [`file`] notices and saves it to `settings.ron` in
//! the user's config folder a moment later. Scripted runs (`--offscreen`, `--shots`, `--bench`)
//! neither read nor write that file, so they give the same picture on every computer.

mod apply;
mod feel;
mod file;
mod limits;

use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;
use serde::{Deserialize, Serialize};

pub use apply::{WindowPlan, card, first_settings};
pub use file::{Remember, Saved};

/// Longest name a player can take.
pub const NAME_LENGTH: usize = 18;

/// The person playing.
#[derive(Resource, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct Profile {
    /// Shown over the car, in the kill feed and in the lobby.
    pub name: String,
    /// Where the last network game was.
    pub last_address: String,
    /// The rules used last on the match setup screen. A section of their own in the file.
    #[serde(skip)]
    pub rules: MatchConfig,
    /// The player's own rules while the command line has set others for this run. They go into the
    /// file instead.
    #[serde(skip)]
    pub kept_rules: Option<MatchConfig>,
    /// The same for the car they drive.
    #[serde(skip)]
    pub kept_build: Option<PlayerBuild>,
}

impl Default for Profile {
    fn default() -> Self {
        Self {
            name: "Player".into(),
            last_address: String::new(),
            rules: MatchConfig::default(),
            kept_rules: None,
            kept_build: None,
        }
    }
}

/// How the game fills the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Reflect, Serialize, Deserialize)]
pub enum ScreenMode {
    Windowed,
    /// The whole screen, without changing its resolution.
    #[default]
    Fullscreen,
}

impl ScreenMode {
    pub const ALL: [Self; 2] = [Self::Windowed, Self::Fullscreen];

    pub fn label(self) -> &'static str {
        match self {
            Self::Windowed => "Windowed",
            Self::Fullscreen => "Fullscreen",
        }
    }
}

/// Renderer and window.
#[derive(Resource, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct GraphicsPrefs {
    /// What the player picked. `None` until then: the game fits itself to the graphics card at
    /// every start.
    pub render: Option<RenderSettings>,
    /// What the game took by itself at this start. The first change in the settings starts from here
    /// and not from what runs: that can be lower for a while, see `crash::relief`.
    #[serde(skip)]
    pub fitted: Option<RenderSettings>,
    /// Name of the graphics card to use. `None` takes the fastest one.
    pub card: Option<String>,
    pub screen: ScreenMode,
    /// Size of the window in physical pixels when it is not fullscreen.
    pub window: UVec2,
    pub vsync: bool,
    /// Highest frame rate. 0 = no limit.
    pub frame_limit: u32,
}

impl Default for GraphicsPrefs {
    fn default() -> Self {
        Self {
            render: None,
            fitted: None,
            card: None,
            screen: ScreenMode::default(),
            window: UVec2::new(1920, 1080),
            vsync: true,
            frame_limit: 0,
        }
    }
}

impl GraphicsPrefs {
    /// The settings the player sees and changes. `running` stands in while nothing is known yet.
    pub fn chosen(&self, running: &RenderSettings) -> RenderSettings {
        let chosen = self.render.as_ref().or(self.fitted.as_ref());
        chosen.unwrap_or(running).clone()
    }
}

/// Volumes, each 0 to 1, as the sliders show them.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct AudioPrefs {
    /// On top of all the others.
    pub master: f32,
    pub music: f32,
    pub engines: f32,
    /// Weapons, impacts, tyres.
    pub effects: f32,
    /// The room: birds, clock, fan.
    pub world: f32,
    /// Menu clicks and the announcer.
    pub interface: f32,
    /// Silence while another window has the focus.
    pub mute_in_background: bool,
}

impl Default for AudioPrefs {
    fn default() -> Self {
        Self {
            master: 0.8,
            music: 0.6,
            engines: 0.8,
            effects: 0.9,
            world: 0.7,
            interface: 0.8,
            mute_in_background: true,
        }
    }
}

/// How it feels to steer and aim. Which key does what is `input`'s own table.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct ControlPrefs {
    /// Aim speed of the mouse, 1 = as designed.
    pub mouse_speed: f32,
    /// Aim speed of the right stick, 1 = as designed.
    pub stick_speed: f32,
    pub invert_y: bool,
    /// Share of a stick's travel that counts as centred.
    pub dead_zone: f32,
    /// Help with aiming, for the mouse and the stick. `DrivePrefs::aim_help` says how much.
    pub aim_assist: bool,
    /// Rumble strength, 0 = off.
    pub rumble: f32,
    /// Camera shake strength, 0 = off.
    pub shake: f32,
}

impl Default for ControlPrefs {
    fn default() -> Self {
        Self {
            mouse_speed: 1.0,
            stick_speed: 1.0,
            invert_y: false,
            dead_zone: 0.12,
            aim_assist: true,
            rumble: 0.8,
            shake: 1.0,
        }
    }
}

/// How the cars drive, how much the game helps with it, and where the camera sits. Every number is
/// a share of what the game was tuned for: 1 is as designed.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct DrivePrefs {
    /// Top speed, pull and boost. This and the next four are for every car in the match, the bots
    /// too, and only offline: see [`feel`].
    pub speed: f32,
    /// How well the tyres hold.
    pub grip: f32,
    /// How fast the cars turn and how quickly the wheels follow the keys.
    pub steering: f32,
    /// How heavily the cars sit on the ground.
    pub weight: f32,
    /// How much crashes, shots and blasts throw them around, 0 = not at all.
    pub bounce: f32,
    /// Pull of the steering toward the middle of a track, 0 = off.
    pub lane_help: f32,
    /// Pull of the guns toward the car next to the crosshair, 0 = off.
    pub aim_help: f32,
    /// How high the camera sits over the car.
    pub camera_height: f32,
    /// How far it stays behind.
    pub camera_distance: f32,
}

impl Default for DrivePrefs {
    fn default() -> Self {
        Self {
            speed: 1.0,
            grip: 1.0,
            steering: 1.0,
            weight: 1.0,
            bounce: 1.0,
            lane_help: 1.0,
            aim_help: 1.0,
            camera_height: 1.0,
            camera_distance: 1.0,
        }
    }
}

impl DrivePrefs {
    /// The part of it that the simulation knows about.
    pub fn feel(&self) -> Feel {
        Feel {
            speed: self.speed,
            grip: self.grip,
            steering: self.steering,
            weight: self.weight,
            bounce: self.bounce,
        }
    }
}

/// How much is on the screen while driving.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct HudPrefs {
    /// Size of all instruments, 1 = as designed.
    pub scale: f32,
    /// 0.2 to 1.
    pub opacity: f32,
    /// Only the crosshair, damage and what the mode needs.
    pub minimal: bool,
    /// Blue and orange teams with shapes instead of colours alone.
    pub color_blind: bool,
    /// The performance overlay (F3) is open from the start.
    pub telemetry: bool,
}

impl Default for HudPrefs {
    fn default() -> Self {
        Self {
            scale: 1.0,
            opacity: 1.0,
            minimal: false,
            color_blind: false,
            telemetry: false,
        }
    }
}

/// The build the player drives. The garage changes it; matches, the lobby and the menu show it.
#[derive(Resource, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(transparent)]
pub struct PlayerBuild(pub Loadout);

impl Default for PlayerBuild {
    fn default() -> Self {
        Self(Loadout::stock(Shell::Brickhouse))
    }
}

/// A name that is safe to show and to send: no control characters, not empty, not too long.
pub fn clean_name(name: &str) -> String {
    let name: String = name
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_LENGTH)
        .collect();
    let name = name.trim();
    if name.is_empty() {
        Profile::default().name
    } else {
        name.to_owned()
    }
}

/// Loads everything (or takes the defaults for a scripted run) and keeps it saved.
pub fn plugin(app: &mut App) {
    app.register_type::<Profile>()
        .register_type::<GraphicsPrefs>()
        .register_type::<AudioPrefs>()
        .register_type::<ControlPrefs>()
        .register_type::<DrivePrefs>()
        .register_type::<HudPrefs>()
        .register_type::<PlayerBuild>()
        .add_plugins((file::plugin, apply::plugin, feel::plugin));
}
