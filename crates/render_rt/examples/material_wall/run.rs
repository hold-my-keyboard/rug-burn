//! Runs the wall without a window, takes the pictures, prints what the frame costs.

use crate::Args;
use bevy::app::ScheduleRunnerPlugin;
use bevy::camera::RenderTarget;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::shader::Shader;
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use render_rt::prelude::*;
use std::time::Duration;

/// Where the shader files are among the embedded assets.
const EMBEDDED: &str = "embedded://render_rt/materials/";

#[derive(Resource)]
struct Target(Handle<Image>);

#[derive(Resource, Default)]
struct Progress {
    frame: u32,
    pending: usize,
    sums: HashMap<String, Sum>,
}

/// Finished pictures added up, as linear light.
#[derive(Default)]
struct Sum {
    frames: u32,
    light: Vec<f32>,
}

fn to_linear(byte: u8) -> f32 {
    Color::srgb_u8(byte, 0, 0).to_linear().red
}

impl Sum {
    fn add(&mut self, bytes: &[u8]) {
        let table: Vec<f32> = (0..=255).map(to_linear).collect();
        self.light.resize(bytes.len(), 0.0);
        for (sum, byte) in self.light.iter_mut().zip(bytes) {
            *sum += table[usize::from(*byte)];
        }
        self.frames += 1;
    }

    fn picture(&self) -> Vec<u8> {
        let scale = 1.0 / self.frames.max(1) as f32;
        let (pixels, _) = self.light.as_chunks::<4>();
        pixels
            .iter()
            .flat_map(|p| {
                Color::linear_rgb(p[0] * scale, p[1] * scale, p[2] * scale)
                    .to_srgba()
                    .to_u8_array_no_alpha()
            })
            .collect()
    }
}

pub fn build(app: &mut App, args: &Args) {
    app.add_plugins(
        DefaultPlugins
            .set(render_plugin(args.gpu.clone(), true))
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: ExitCondition::DontExit,
                ..default()
            })
            .disable::<WinitPlugin>(),
    )
    .add_plugins(ScheduleRunnerPlugin::run_loop(Duration::ZERO));
    let image = Image::new_target_texture(
        args.size.x,
        args.size.y,
        TextureFormat::Rgba8UnormSrgb,
        None,
    );
    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Target(handle))
        .init_resource::<Progress>()
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / 60.0,
        )))
        .add_plugins(RoomRenderPlugin)
        .add_systems(PostUpdate, aim)
        .add_systems(PreUpdate, shaders_from_disk)
        .add_systems(Last, advance);
}

fn aim(mut commands: Commands, target: Res<Target>, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderTarget::Image(target.0.clone().into()));
    }
}

/// Replaces the built-in shaders once all of them are loaded.
fn shaders_from_disk(
    args: Res<Args>,
    assets: Res<AssetServer>,
    mut shaders: ResMut<Assets<Shader>>,
    mut done: Local<bool>,
) {
    let Some(folder) = args.shaders.as_ref().filter(|_| !*done) else {
        return;
    };
    let Ok(files) = std::fs::read_dir(folder) else {
        error!("cannot read {folder}");
        *done = true;
        return;
    };
    let mut found = Vec::new();
    for file in files.flatten() {
        let name = file.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".wesl") {
            continue;
        }
        let path = format!("{EMBEDDED}{name}");
        let Some(handle) = assets.get_handle::<Shader>(&path) else {
            return;
        };
        if shaders.get(&handle).is_none() {
            return;
        }
        if let Ok(source) = std::fs::read_to_string(file.path()) {
            found.push((handle, Shader::from_wesl(source, path)));
        }
    }
    for (handle, shader) in found {
        let _ = shaders.insert(&handle, shader);
    }
    *done = true;
}

fn save(path: &str, size: UVec2, pixels: Vec<u8>) {
    if let Some(folder) = std::path::Path::new(path).parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(error) = image::save_buffer(path, &pixels, size.x, size.y, image::ColorType::Rgb8) {
        error!("{path}: {error}");
    }
}

fn advance(
    mut commands: Commands,
    args: Res<Args>,
    telemetry: Res<RenderTelemetry>,
    library: Res<SurfaceLibrary>,
    target: Res<Target>,
    mut progress: ResMut<Progress>,
    mut exit: MessageWriter<AppExit>,
) {
    // Frames only count when every surface looks its best.
    if library.pending() == 0 {
        progress.frame += 1;
    }
    let frame = progress.frame;
    if frame == 0 {
        return;
    }
    for (first, path) in &args.shots {
        if frame < *first || frame >= *first + args.average {
            continue;
        }
        progress.pending += 1;
        let (path, wanted) = (path.clone(), args.average);
        commands.spawn(Screenshot::image(target.0.clone())).observe(
            move |shot: On<ScreenshotCaptured>, mut progress: ResMut<Progress>| {
                progress.pending -= 1;
                let sum = progress.sums.entry(path.clone()).or_default();
                sum.add(shot.image.data.as_deref().unwrap_or_default());
                if sum.frames == wanted {
                    save(&path, shot.image.size(), sum.picture());
                }
            },
        );
    }
    if frame < args.frames || progress.pending > 0 {
        return;
    }
    println!(
        "{} | {} | {}x{} | {} draws, {} instances",
        telemetry.adapter,
        telemetry.rt.label(),
        telemetry.output_resolution.x,
        telemetry.output_resolution.y,
        telemetry.draw_calls,
        telemetry.instances,
    );
    for (name, ms) in &telemetry.passes {
        println!("  {ms:6.3} ms  {name}");
    }
    exit.write(AppExit::Success);
}
