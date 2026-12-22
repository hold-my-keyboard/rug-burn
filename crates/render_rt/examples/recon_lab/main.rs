//! A test bench for the denoiser and the upscaler.
//!
//! Renders one of a few difficult little scenes without a window, moved by frame number only, and
//! writes consecutive frames. `--freeze N` stops all motion at frame N and lets the picture settle,
//! which gives the picture that the moving run should have shown at that frame.
//!
//! ```text
//! cargo run --profile play -p render_rt --example recon_lab -- --view chase --from 120 --count 4 \
//!     --scale 0.67 --out captures/lab/chase
//! ```

mod capture;
mod scene;

use argh::FromArgs;
use bevy::app::ScheduleRunnerPlugin;
use bevy::asset::io::embedded::EmbeddedAssetRegistry;
use bevy::prelude::*;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use render_rt::prelude::*;
use std::path::Path;
use std::time::Duration;

/// Test bench for the denoiser and the upscaler.
#[derive(FromArgs, Resource, Clone, Debug)]
pub struct Args {
    /// floor, chase, pass, turn, wires, pan, chrome, cavern or flash
    #[argh(option, default = "String::from(\"floor\")")]
    pub view: String,
    /// light nothing and show surfaces by their own glow: no noise, only the upscaler at work
    #[argh(switch)]
    pub glow: bool,
    /// output size
    #[argh(option, default = "UVec2::new(1920, 1080)", from_str_fn(parse_size))]
    pub size: UVec2,
    /// internal resolution scale
    #[argh(option, default = "0.67")]
    pub scale: f32,
    /// lighting: full, hybrid, off or reference
    #[argh(option, default = "String::from(\"full\")")]
    pub rt: String,
    /// show the raw rays
    #[argh(switch)]
    pub raw: bool,
    /// first frame to save
    #[argh(option, default = "120")]
    pub from: u32,
    /// how many consecutive frames to save
    #[argh(option, default = "1")]
    pub count: u32,
    /// stop all motion at this frame
    #[argh(option)]
    pub freeze: Option<u32>,
    /// folder for the pictures
    #[argh(option, default = "String::from(\"captures/lab\")")]
    pub out: String,
    /// part of the graphics card's name
    #[argh(option)]
    pub gpu: Option<String>,
    /// print GPU times when done
    #[argh(switch)]
    pub bench: bool,
    /// folder with `denoise` and `upscale`, to try other shaders than those of the build
    #[argh(option)]
    pub shaders: Option<String>,
}

fn parse_size(text: &str) -> Result<UVec2, String> {
    let (w, h) = text.split_once('x').ok_or("write the size as 1920x1080")?;
    let number = |s: &str| s.parse::<u32>().map_err(|e| format!("{s}: {e}"));
    Ok(UVec2::new(number(w)?, number(h)?))
}

/// Puts the shader files in `root` in place of the ones that were compiled in.
fn use_shaders(app: &App, root: &Path) {
    let registry = app.world().resource::<EmbeddedAssetRegistry>();
    let server = app.world().resource::<AssetServer>();
    for folder in ["denoise", "upscale"] {
        let source = root.join(folder);
        for file in std::fs::read_dir(source).into_iter().flatten().flatten() {
            let path = file.path();
            if path.extension().is_some_and(|e| e == "wesl")
                && let Ok(text) = std::fs::read(&path)
            {
                let name = Path::new("render_rt").join(folder).join(file.file_name());
                registry.insert_asset(path, &name, text);
                // The compiled-in version may be on its way already.
                server.reload(format!("embedded://{}", name.display()));
            }
        }
    }
}

fn main() {
    let args: Args = argh::from_env();
    let mut settings = RenderSettings::preset(QualityTier::Recommended);
    settings.render_scale = args.scale;
    settings.dynamic_fps = None;
    settings.denoise = !args.raw;
    settings.lens_blur = false;
    settings.bloom = false;
    settings.volumetrics = false;
    settings.rt = match args.rt.as_str() {
        "off" => RtMode::Off,
        "hybrid" => RtMode::Hybrid,
        "reference" => RtMode::Reference,
        _ => RtMode::Full,
    };

    let shaders = args.shaders.clone();
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK))
        .add_plugins(
            DefaultPlugins
                .set(render_plugin(args.gpu.clone(), true))
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO))
        .insert_resource(settings)
        .insert_resource(args)
        .add_plugins((RoomRenderPlugin, scene::plugin, capture::plugin));
    if let Some(root) = shaders {
        use_shaders(&app, Path::new(&root));
    }
    app.run();
}
