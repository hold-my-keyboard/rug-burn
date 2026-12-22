//! Renders into an image, saves the frames asked for and quits.

use crate::Args;
use bevy::app::AppExit;
use bevy::camera::RenderTarget;
use bevy::diagnostic::DiagnosticsStore;
use bevy::prelude::*;
use bevy::render::render_resource::{PollType, TextureFormat};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::render::{Render, RenderApp, RenderSystems};
use render_rt::prelude::*;

/// Number of the frame being drawn, from 1.
#[derive(Resource, Default)]
pub struct Frame(pub u32);

#[derive(Resource)]
struct Target(Handle<Image>);

#[derive(Resource, Default)]
struct Pending(usize);

/// GPU times worth a closer look: these are also printed pass by pass, with the best frame of the last
/// few seconds, which other programs on the same card disturb least.
const SPLIT: [&str; 2] = ["render/denoise/", "render/upscale/"];

pub fn plugin(app: &mut App) {
    let size = app.world().resource::<Args>().size;
    let image = Image::new_target_texture(size.x, size.y, TextureFormat::Rgba8UnormSrgb, None);
    let handle = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    app.insert_resource(Target(handle))
        .init_resource::<Frame>()
        .init_resource::<Pending>()
        .add_systems(First, |mut frame: ResMut<Frame>| frame.0 += 1)
        .add_systems(PostUpdate, aim)
        .add_systems(Last, save);
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.add_systems(Render, hold_back.in_set(RenderSystems::Cleanup));
    }
}

fn aim(mut commands: Commands, target: Res<Target>, cameras: Query<Entity, Added<Camera>>) {
    for camera in &cameras {
        commands
            .entity(camera)
            .insert(RenderTarget::Image(target.0.clone().into()));
    }
}

/// One frame in flight, like a window has.
fn hold_back(
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut last: Local<Option<wgpu::SubmissionIndex>>,
) {
    if let Some(previous) = last.replace(queue.submit([])) {
        let _ = device.poll(PollType::Wait {
            submission_index: Some(previous),
            timeout: None,
        });
    }
}

fn save(
    mut commands: Commands,
    args: Res<Args>,
    frame: Res<Frame>,
    target: Res<Target>,
    telemetry: Res<RenderTelemetry>,
    diagnostics: Res<DiagnosticsStore>,
    mut pending: ResMut<Pending>,
    mut exit: MessageWriter<AppExit>,
) {
    let last = args.from + args.count;
    if (args.from..last).contains(&frame.0) {
        let _ = std::fs::create_dir_all(&args.out);
        let path = format!("{}/{:04}.png", args.out, frame.0);
        pending.0 += 1;
        commands
            .spawn(Screenshot::image(target.0.clone()))
            .observe(save_to_disk(path))
            .observe(|_: On<ScreenshotCaptured>, mut pending: ResMut<Pending>| pending.0 -= 1);
    }
    if frame.0 >= last && pending.0 == 0 {
        if args.bench {
            println!("frame {:.2} ms", telemetry.frame_ms);
            for (name, ms) in &telemetry.passes {
                println!("{ms:7.3}  {name}");
            }
            for diagnostic in diagnostics.iter() {
                let path = diagnostic.path().as_str();
                if let Some(name) = path.strip_suffix("/elapsed_gpu")
                    && SPLIT.iter().any(|part| name.starts_with(part))
                    && let Some(best) = diagnostic.values().copied().min_by(f64::total_cmp)
                {
                    println!("{best:7.3}  {name}, best frame");
                }
            }
        }
        exit.write(AppExit::Success);
    }
}
