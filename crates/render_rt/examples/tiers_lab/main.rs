//! A toy room to look at the lighting modes, switch between them, and measure them.
//!
//! ```text
//! cargo run -p render_rt --profile play --example tiers_lab -- --offscreen --rt off \
//!     --shots "120:captures/lab-raster.png" --frames 130
//! ```
//!
//! Arguments: `--rt off|hybrid|full|reference`, `--tier raster|baseline|recommended|extreme`,
//! `--size 1920x1080`, `--scale 0.67`, `--view 0..4` (camera spot), `--shots "frame:file,..."`,
//! `--frames N`, `--switch "frame:rt,frame:rt"` (change the mode while running), `--gpu 3090`,
//! `--offscreen`, `--lods` (put the cars in a row to watch levels of detail), `--bias 1.5` (the
//! `lod_bias`), `--set "ssr=0,ssao=0,contact=0,lamps=2,cascades=3,map=1024,lens=0"` to try single
//! settings, `--live-shaders` (raster and hybrid shaders from the source folder), `--no-occlusion`
//! (draw what is hidden, too), `--no-rays` (as on a card without ray tracing), `--memory` (what the
//! graphics memory is used for). Frames count from the moment the light of the room is worked out.

mod run;
mod scene;

use bevy::prelude::*;
use render_rt::prelude::*;

/// Command line, by hand: this is a test tool, not the game.
#[derive(Resource, Clone, Debug)]
pub struct Args {
    pub rt: Option<RtMode>,
    pub tier: QualityTier,
    pub size: UVec2,
    pub scale: Option<f32>,
    pub view: usize,
    pub shots: Vec<(u32, String)>,
    pub frames: Option<u32>,
    pub switches: Vec<(u32, RtMode)>,
    pub gpu: Option<String>,
    pub offscreen: bool,
    pub lods: bool,
    pub bias: Option<f32>,
    pub set: Vec<(String, u32)>,
    pub live_shaders: bool,
    pub no_occlusion: bool,
    pub no_rays: bool,
    pub memory: bool,
}

fn parse_mode(text: &str) -> Option<RtMode> {
    Some(match text {
        "off" => RtMode::Off,
        "hybrid" => RtMode::Hybrid,
        "full" => RtMode::Full,
        "reference" => RtMode::Reference,
        _ => return None,
    })
}

impl Args {
    fn parse() -> Self {
        let mut args = Self {
            rt: None,
            tier: QualityTier::Recommended,
            size: UVec2::new(1920, 1080),
            scale: None,
            view: 0,
            shots: Vec::new(),
            frames: None,
            switches: Vec::new(),
            gpu: None,
            offscreen: false,
            lods: false,
            bias: None,
            set: Vec::new(),
            live_shaders: false,
            no_occlusion: false,
            no_rays: false,
            memory: false,
        };
        let mut it = std::env::args().skip(1);
        while let Some(flag) = it.next() {
            let mut value = || it.next().unwrap_or_default();
            match flag.as_str() {
                "--rt" => args.rt = parse_mode(&value()),
                "--tier" => {
                    args.tier = match value().as_str() {
                        "raster" => QualityTier::Raster,
                        "baseline" => QualityTier::Baseline,
                        "extreme" => QualityTier::Extreme,
                        _ => QualityTier::Recommended,
                    }
                }
                "--size" => {
                    let text = value();
                    if let Some((w, h)) = text.split_once('x') {
                        args.size =
                            UVec2::new(w.parse().unwrap_or(1920), h.parse().unwrap_or(1080));
                    }
                }
                "--scale" => args.scale = value().parse().ok(),
                "--view" => args.view = value().parse().unwrap_or(0),
                "--shots" => {
                    args.shots = value()
                        .split(',')
                        .filter_map(|s| s.split_once(':'))
                        .filter_map(|(f, p)| Some((f.parse().ok()?, p.to_owned())))
                        .collect();
                }
                "--frames" => args.frames = value().parse().ok(),
                "--switch" => {
                    args.switches = value()
                        .split(',')
                        .filter_map(|s| s.split_once(':'))
                        .filter_map(|(f, m)| Some((f.parse().ok()?, parse_mode(m)?)))
                        .collect();
                }
                "--gpu" => args.gpu = Some(value()),
                "--live-shaders" => args.live_shaders = true,
                "--no-occlusion" => args.no_occlusion = true,
                "--no-rays" => args.no_rays = true,
                "--memory" => args.memory = true,
                "--offscreen" => args.offscreen = true,
                "--lods" => args.lods = true,
                "--set" => {
                    args.set = value()
                        .split(',')
                        .filter_map(|s| s.split_once('='))
                        .filter_map(|(k, v)| Some((k.to_owned(), v.parse().ok()?)))
                        .collect();
                }
                "--bias" => args.bias = value().parse().ok(),
                other => eprintln!("unknown argument {other}"),
            }
        }
        args
    }

    fn settings(&self) -> RenderSettings {
        let mut settings = RenderSettings::preset(self.tier);
        if let Some(rt) = self.rt {
            settings.rt = rt;
        }
        if let Some(scale) = self.scale {
            settings.render_scale = scale;
            settings.dynamic_fps = None;
        }
        if let Some(bias) = self.bias {
            settings.lod_bias = bias;
        }
        for (name, value) in &self.set {
            match name.as_str() {
                "ssr" => settings.ssr = *value > 0,
                "ssao" => settings.ssao = *value > 0,
                "contact" => settings.contact_shadows = *value > 0,
                "lamps" => settings.shadowed_lights = *value,
                "cascades" => settings.shadow_cascades = *value,
                "map" => settings.shadow_map_size = *value,
                "lens" => settings.lens_blur = *value > 0,
                other => eprintln!("unknown setting {other}"),
            }
        }
        settings
    }
}

fn main() -> AppExit {
    let args = Args::parse();
    let mut app = App::new();
    run::build(&mut app, &args);
    app.insert_resource(args.settings());
    app.insert_resource(args);
    app.add_plugins(scene::plugin);
    app.run()
}
