//! A test room for the ray tracer, in the game's units (one unit is one centimetre).
//!
//! A Cornell-like box with a window, a sun patch, chrome, painted and plastic balls and small
//! lamps. Runs without a window and writes pictures, so lighting changes can be compared:
//!
//! ```text
//! cargo run --profile play -p render_rt --example solari_room -- --out captures/a.png
//! cargo run --profile play -p render_rt --example solari_room -- --mode reference --frames 2000 --out captures/ref.png
//! cargo run --profile play -p render_rt --example solari_room -- --average 200 --against captures/ref.png
//! ```
//!
//! Next to the picture it writes the linear light as `.npy`. `--help` lists everything. See
//! `docs/notes/rt-core.md` for what the pictures are for.

mod measure;
mod scene;
mod shot;
mod sky;

use argh::FromArgs;
use bevy::camera::{CameraMainTextureUsages, Exposure, Hdr};
use bevy::core_pipeline::tonemapping::{DebandDither, Tonemapping};
use bevy::diagnostic::{DiagnosticPath, DiagnosticsStore};
use bevy::light::EnvironmentMapLight;
use bevy::prelude::*;
use bevy::render::diagnostic::RenderDiagnosticsPlugin;
use bevy::render::render_resource::TextureUsages;
use room_solari::SolariPlugins;
use room_solari::pathtracer::{Pathtracer, PathtracingPlugin};
use room_solari::realtime::{SolariLighting, SplitPreviewMode};

/// Test room for the ray tracer
#[derive(FromArgs, Resource, Clone, Debug)]
pub struct Args {
    /// what to build: room, cavern or lamps (default room)
    #[argh(option, default = "String::from(\"room\")")]
    pub scene: String,
    /// full, split or reference (default full)
    #[argh(option, default = "String::from(\"full\")")]
    pub mode: String,
    /// picture file to write
    #[argh(option, default = "String::from(\"captures/solari_room.png\")")]
    pub out: String,
    /// frames to render before the picture (default 120; reference mode needs several hundred)
    #[argh(option, default = "120")]
    pub frames: u32,
    /// frames to average after that, for a picture without noise (default 1)
    #[argh(option, default = "1")]
    pub average: u32,
    /// an earlier picture to compare with; its .npy file has to be next to it
    #[argh(option)]
    pub against: Option<String>,
    /// picture size, for example 1280x720
    #[argh(option, default = "String::from(\"1280x720\")")]
    pub size: String,
    /// camera as "x,y,z:tx,ty,tz:fov_degrees"
    #[argh(option)]
    pub camera: Option<String>,
    /// longest chain of rays (default 2)
    #[argh(option, default = "2")]
    pub bounces: u32,
    /// shadow rays per pixel towards lamps and windows (default 1)
    #[argh(option, default = "1")]
    pub light_samples: u32,
    /// part of the name of the graphics card to use
    #[argh(option)]
    pub gpu: Option<String>,
    /// how many small lamps the lamps scene scatters (default 120)
    #[argh(option, default = "120")]
    pub lamps: usize,
    /// split preview: composite, diffuse, specular, diffuse_distance or specular_distance
    #[argh(option)]
    pub preview: Option<String>,
    /// print the GPU time of the lighting passes
    #[argh(switch)]
    pub timing: bool,
}

impl Args {
    pub fn size(&self) -> UVec2 {
        let parse = || {
            let (w, h) = self.size.split_once('x')?;
            Some(UVec2::new(w.parse().ok()?, h.parse().ok()?))
        };
        parse()
            .unwrap_or(UVec2::new(1280, 720))
            .max(UVec2::splat(16))
    }

    pub fn reference(&self) -> bool {
        self.mode == "reference"
    }
}

fn main() {
    let args: Args = argh::from_env();
    let mut app = App::new();
    app.insert_resource(ClearColor(Color::BLACK));
    shot::add_plugins(&mut app, &args);
    app.add_plugins((SolariPlugins, RenderDiagnosticsPlugin));
    if args.reference() {
        app.add_plugins(PathtracingPlugin);
    }
    app.insert_resource(args.clone())
        .add_systems(Startup, (setup_camera, scene::build))
        .add_systems(Last, report_timing);
    app.run();
}

/// Nits the sky cube map's value of 1 stands for.
const SKY_NITS: f32 = 6_000.0;

fn setup_camera(mut commands: Commands, args: Res<Args>, mut images: ResMut<Assets<Image>>) {
    let (eye, target, fov) = scene::camera(&args);
    let mut camera = commands.spawn((
        Camera3d::default(),
        Camera {
            clear_color: ClearColorConfig::Custom(Color::BLACK),
            ..default()
        },
        Projection::Perspective(PerspectiveProjection {
            fov: fov.to_radians(),
            ..default()
        }),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
        Hdr,
        Msaa::Off,
        CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
        Exposure { ev100: 9.6 },
        (Tonemapping::None, DebandDither::Disabled),
    ));
    let sky = images.add(sky::cube_map());
    camera.insert(EnvironmentMapLight {
        diffuse_map: sky.clone(),
        specular_map: sky,
        intensity: SKY_NITS,
        ..default()
    });
    if args.reference() {
        camera.insert(Pathtracer::default());
        return;
    }
    let preview = match args.preview.as_deref() {
        Some("composite") => SplitPreviewMode::Composite,
        Some("diffuse") => SplitPreviewMode::Diffuse,
        Some("specular") => SplitPreviewMode::Specular,
        Some("diffuse_distance") => SplitPreviewMode::DiffuseDistance,
        Some("specular_distance") => SplitPreviewMode::SpecularDistance,
        _ => SplitPreviewMode::Off,
    };
    let split = args.mode == "split";
    camera.insert(SolariLighting {
        light_samples: args.light_samples,
        max_bounces: args.bounces,
        split_output: split,
        split_preview: if split && preview == SplitPreviewMode::Off {
            SplitPreviewMode::Composite
        } else {
            preview
        },
        ..default()
    });
}

/// Prints the fastest of the last frames: the graphics card may be busy with other programs, which
/// only ever adds time.
fn report_timing(args: Res<Args>, diagnostics: Res<DiagnosticsStore>, mut frame: Local<u32>) {
    *frame += 1;
    if !args.timing || *frame != args.frames {
        return;
    }
    let mut total = 0.0;
    for (name, path) in [
        ("tlas build", "tlas_build"),
        ("light grid", "solari_lighting/light_grid"),
        ("world cache", "solari_lighting/world_cache"),
        ("lighting", "solari_lighting/lighting"),
    ] {
        let path = DiagnosticPath::new(format!("render/{path}/elapsed_gpu"));
        let fastest = diagnostics
            .get(&path)
            .and_then(|d| d.values().copied().min_by(f64::total_cmp));
        if let Some(value) = fastest {
            println!("{name:12} {value:6.2} ms");
            total += value;
        }
    }
    println!("{:12} {total:6.2} ms", "total");
}
