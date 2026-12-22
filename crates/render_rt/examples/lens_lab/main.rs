//! A bedroom at full size with blinds in the window, a dark place under the bed and small lights
//! on the wall, to judge the lens and the light in the air.
//!
//! ```text
//! cargo run -p render_rt --profile play --example lens_lab -- --rt off \
//!     --view 0 --shots "120:captures/lens.png" --frames 130
//! ```
//!
//! Always renders without a window. Arguments: `--rt off|hybrid|full|reference`,
//! `--view 0..6` (camera spot), `--shots "frame:file,..."`, `--frames N`, `--size 1920x1080`,
//! `--scale 0.67`, `--gpu 3090`, `--pan 6` (camera speed in units per second),
//! `--strength 0..1`, `--tilt 0..0.35` (lens), `--emp`, `--damage`, `--boost`, `--flash` (0 to 1),
//! `--off blur,bloom,volumetrics` (switch things off), `--on motion_blur`, `--live 1` (shaders
//! from the source folder instead of the compiled-in ones).

mod run;
mod scene;

use bevy::prelude::*;
use render_rt::prelude::*;

/// Command line, by hand: this is a test tool, not the game.
#[derive(Resource, Clone, Debug)]
pub struct Args {
    pub settings: RenderSettings,
    pub view: usize,
    pub shots: Vec<(u32, String)>,
    pub frames: u32,
    pub size: UVec2,
    pub gpu: Option<String>,
    pub pan: f32,
    pub strength: Option<f32>,
    pub tilt: Option<f32>,
    pub fx: ScreenFx,
    pub live: bool,
}

fn parse() -> Args {
    let mut args = Args {
        settings: RenderSettings {
            render_scale: 1.0,
            dynamic_fps: None,
            ..default()
        },
        view: 0,
        shots: Vec::new(),
        frames: 130,
        size: UVec2::new(1920, 1080),
        gpu: None,
        pan: 0.0,
        strength: None,
        tilt: None,
        fx: ScreenFx::default(),
        live: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let value = it.next().unwrap_or_default();
        let number = value.parse::<f32>().ok();
        match flag.as_str() {
            "--rt" => {
                let scale = args.settings.render_scale;
                args.settings = match value.as_str() {
                    "off" => RenderSettings::preset(QualityTier::Raster),
                    "hybrid" => RenderSettings::preset(QualityTier::Baseline),
                    "reference" => RenderSettings {
                        rt: RtMode::Reference,
                        ..default()
                    },
                    _ => RenderSettings::preset(QualityTier::Recommended),
                };
                args.settings.render_scale = scale;
                args.settings.dynamic_fps = None;
            }
            "--view" => args.view = value.parse().unwrap_or(0),
            "--shots" => {
                args.shots = value
                    .split(',')
                    .filter_map(|s| s.split_once(':'))
                    .filter_map(|(frame, path)| Some((frame.parse().ok()?, path.to_owned())))
                    .collect();
            }
            "--frames" => args.frames = value.parse().unwrap_or(130),
            "--size" => {
                if let Some((w, h)) = value.split_once('x') {
                    args.size = UVec2::new(w.parse().unwrap_or(1920), h.parse().unwrap_or(1080));
                }
            }
            "--scale" => args.settings.render_scale = number.unwrap_or(1.0),
            "--gpu" => args.gpu = Some(value),
            "--pan" => args.pan = number.unwrap_or(0.0),
            "--strength" => args.strength = number,
            "--tilt" => args.tilt = number,
            "--emp" => args.fx.emp = number.unwrap_or(1.0),
            "--damage" => args.fx.damage = number.unwrap_or(1.0),
            "--boost" => args.fx.boost = number.unwrap_or(1.0),
            "--flash" => args.fx.flash = number.unwrap_or(1.0),
            "--live" => args.live = true,
            "--off" | "--on" => {
                let on = flag == "--on";
                for name in value.split(',') {
                    match name {
                        "blur" => args.settings.lens_blur = on,
                        "bloom" => args.settings.bloom = on,
                        "volumetrics" => args.settings.volumetrics = on,
                        "motion_blur" => args.settings.motion_blur = on,
                        other => eprintln!("unknown switch {other}"),
                    }
                }
            }
            other => eprintln!("unknown argument {other}"),
        }
    }
    args
}

fn main() -> AppExit {
    let args = parse();
    let mut app = App::new();
    run::build(&mut app, &args);
    app.insert_resource(args.settings.clone());
    app.insert_resource(args);
    app.add_plugins(scene::plugin);
    app.run()
}
