//! Command line. Mostly for developers: scripted scenes, screenshots and benchmarks.

use argh::FromArgs;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::{QualityTier, RtMode};

/// RUG BURN
#[derive(FromArgs, Resource, Clone, Debug)]
pub struct Args {
    /// where to start: menu, match, garage, viewer or ui (default menu)
    #[argh(option, default = "Scene::Menu")]
    pub scene: Scene,

    /// menu page to open at the start: home, setup, lobby, settings or one of its pages, for example
    /// picture; in developer builds also room and results, filled with made-up players
    #[argh(option)]
    pub page: Option<String>,

    /// quality tier: raster, baseline, recommended or extreme (default: saved, or what suits the GPU)
    #[argh(option, from_str_fn(parse_tier))]
    pub tier: Option<QualityTier>,
    /// lighting: off, hybrid, full or reference (default: from the tier)
    #[argh(option, from_str_fn(parse_rt))]
    pub rt: Option<RtMode>,
    /// resolution of the picture in lines, for example 1440 (default: saved, or that of the screen)
    #[argh(option)]
    pub lines: Option<u32>,
    /// share of the pixels that are really drawn, per axis, for example 0.5; the upscaler works out
    /// the rest (default: saved, or 1)
    #[argh(option)]
    pub scale: Option<f32>,
    /// part of the name of the graphics card to use, for example 4090 (default: saved, or the fastest)
    #[argh(option)]
    pub gpu: Option<String>,
    /// for developers: folder like crates/render_rt/src whose shaders replace the built-in ones
    #[argh(option)]
    pub shaders: Option<String>,

    /// game mode: deathmatch, teams, king or race
    #[argh(option, from_str_fn(parse_mode))]
    pub mode: Option<GameMode>,
    /// vehicle to drive, for example brickhouse or "big gulch"
    #[argh(option, from_str_fn(parse_shell))]
    pub shell: Option<Shell>,
    /// humans and bots together, up to 12
    #[argh(option)]
    pub combatants: Option<u8>,
    /// bot skill: rookie, regular, veteran or nightmare
    #[argh(option, from_str_fn(parse_skill))]
    pub skill: Option<BotSkill>,
    /// random seed of the match
    #[argh(option)]
    pub seed: Option<u64>,
    /// length of the match in minutes, for example 0.5
    #[argh(option)]
    pub minutes: Option<f32>,
    /// let a bot drive the player's vehicle
    #[argh(switch)]
    pub autoplay: bool,

    /// host a network game on this UDP port, for example 6464
    #[argh(option)]
    pub host: Option<u16>,
    /// join a network game: address or address:port
    #[argh(option)]
    pub join: Option<String>,
    /// name to play under (default: the saved one)
    #[argh(option)]
    pub name: Option<String>,
    /// with --host: start the match when this many players are ready (default: wait for the button)
    #[argh(option, default = "0")]
    pub autostart: usize,

    /// model to show in the viewer scene, relative to assets/models, for example vehicles/dustmite.glb,
    /// or a piece made in code: piece:dresser (in the room), studio:dresser (between soft lights)
    #[argh(option)]
    pub model: Option<String>,
    /// fixed camera: "x,y,z:tx,ty,tz" or "x,y,z:tx,ty,tz:fov_degrees"
    #[argh(option)]
    pub camera: Option<String>,
    /// hide the user interface
    #[argh(switch)]
    pub no_ui: bool,
    /// no sound
    #[argh(switch)]
    pub mute: bool,
    /// write what would be heard to this WAV file instead of playing it, also with --mute
    #[argh(option)]
    pub sound: Option<String>,
    /// with --sound: also write every group of sounds (motors, music, announcer...) to its own file
    #[argh(switch)]
    pub stems: bool,

    /// render without a window
    #[argh(switch)]
    pub offscreen: bool,
    /// output size, for example 2560x1440; opens a window of that size instead of the saved one
    #[argh(option, from_str_fn(parse_size))]
    pub size: Option<UVec2>,
    /// save screenshots: "frame:file.png,frame:file.png"
    #[argh(option)]
    pub shots: Option<String>,
    /// film every frame into this video file, for example clip.mp4; needs --offscreen, --fixed-step
    /// and an installed ffmpeg
    #[argh(option)]
    pub film: Option<String>,
    /// first frame of the film (default 1)
    #[argh(option, default = "1")]
    pub film_from: u32,
    /// quit after this many frames
    #[argh(option)]
    pub frames: Option<u32>,
    /// advance the game by exactly 1/60 s per frame, however long the frame takes
    #[argh(switch)]
    pub fixed_step: bool,
    /// write frame and GPU timings to this JSON file when quitting
    #[argh(option)]
    pub bench: Option<String>,
    /// frames to run before measuring (default 180)
    #[argh(option, default = "180")]
    pub warmup: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scene {
    Menu,
    Match,
    Garage,
    Viewer,
    Ui,
}

impl std::str::FromStr for Scene {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        named(
            text,
            &[
                ("menu", Self::Menu),
                ("match", Self::Match),
                ("garage", Self::Garage),
                ("viewer", Self::Viewer),
                ("ui", Self::Ui),
            ],
        )
    }
}

/// Finds what a name stands for. Capital letters, blanks, dashes and underscores do not count. A
/// wrong name is answered with the right ones.
fn named<T: Copy>(text: &str, known: &[(&str, T)]) -> Result<T, String> {
    let plain = |s: &str| -> String {
        let letters = s.chars().filter(|c| c.is_alphanumeric());
        letters.flat_map(char::to_lowercase).collect()
    };
    known
        .iter()
        .find(|(name, _)| plain(name) == plain(text))
        .map(|(_, value)| *value)
        .ok_or_else(|| {
            let names: Vec<&str> = known.iter().map(|(name, _)| *name).collect();
            format!("there is no `{text}`, only {}", names.join(", "))
        })
}

fn parse_shell(text: &str) -> Result<Shell, String> {
    named(text, &Shell::ALL.map(|s| (s.slug(), s)))
}

fn parse_mode(text: &str) -> Result<GameMode, String> {
    named(
        text,
        &[
            ("deathmatch", GameMode::Deathmatch),
            ("teams", GameMode::TeamDemolition),
            ("king", GameMode::KingOfTheDresser),
            ("race", GameMode::RaceToKill),
        ],
    )
}

fn parse_skill(text: &str) -> Result<BotSkill, String> {
    named(text, &BotSkill::ALL.map(|s| (s.label(), s)))
}

fn parse_tier(text: &str) -> Result<QualityTier, String> {
    named(
        text,
        &[
            ("raster", QualityTier::Raster),
            ("baseline", QualityTier::Baseline),
            ("recommended", QualityTier::Recommended),
            ("extreme", QualityTier::Extreme),
        ],
    )
}

fn parse_rt(text: &str) -> Result<RtMode, String> {
    named(
        text,
        &[
            ("off", RtMode::Off),
            ("hybrid", RtMode::Hybrid),
            ("full", RtMode::Full),
            ("reference", RtMode::Reference),
        ],
    )
}

fn parse_size(text: &str) -> Result<UVec2, String> {
    let (w, h) = text.split_once('x').ok_or("write the size as 1920x1080")?;
    let number = |s: &str| s.parse::<u32>().map_err(|e| format!("{s}: {e}"));
    Ok(UVec2::new(number(w)?, number(h)?).max(UVec2::splat(16)))
}

impl Args {
    /// A test or benchmark is running, not a person: no saved settings, no waiting for animations,
    /// no frame limit.
    pub fn scripted(&self) -> bool {
        self.offscreen || self.shots.is_some() || self.bench.is_some() || self.frames.is_some()
    }

    /// Size of the picture when there is no window to ask.
    pub fn output_size(&self) -> UVec2 {
        self.size.unwrap_or(UVec2::new(1920, 1080))
    }

    /// Screenshots to take, by frame number.
    pub fn shot_list(&self) -> Vec<(u32, String)> {
        self.shots
            .iter()
            .flat_map(|s| s.split(','))
            .filter_map(|s| s.split_once(':'))
            .filter_map(|(frame, path)| Some((frame.trim().parse().ok()?, path.trim().to_owned())))
            .collect()
    }

    /// Position, target and field of view (radians) of the fixed camera.
    pub fn fixed_camera(&self) -> Option<(Vec3, Vec3, f32)> {
        let mut parts = self.camera.as_deref()?.split(':');
        let vector = |s: &str| {
            let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            <[f32; 3]>::try_from(v).ok().map(Vec3::from)
        };
        let eye = vector(parts.next()?)?;
        let target = vector(parts.next()?)?;
        let fov = parts
            .next()
            .and_then(|f| f.parse::<f32>().ok())
            .unwrap_or(40.0);
        Some((eye, target, fov.to_radians()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_read_the_way_people_write_them() {
        assert_eq!(parse_shell("big gulch"), Ok(Shell::BigGulch));
        assert_eq!(parse_shell("Big_Gulch"), Ok(Shell::BigGulch));
        assert_eq!(parse_mode("Race"), Ok(GameMode::RaceToKill));
        let trouble = parse_shell("big gulp").expect_err("there is no such car");
        assert!(trouble.contains("big_gulch"), "{trouble}");
    }
}
