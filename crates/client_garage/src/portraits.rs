//! The pictures on the part cards and in the shelf of builds: drawings of the real models, made on
//! worker threads. Those of the parts start when somebody opens the garage for the first time, those
//! of builds when a row asks for one with [`BuildPicture`].

use super::cards::PartPicture;
use super::parts::Part;
use asset_gen::garage::portrait::{Angle, Portrait, Subject, cast, draw};
use bevy::asset::RenderAssetUsages;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use bevy::tasks::futures_lite::future;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};
use core_sim::prelude::*;

/// Size of a drawing in pixels: twice its size in design pixels, for large screens.
const SIZE: (usize, usize) = (284, 192);
/// The same for a build in the shelf.
const SMALL: (usize, usize) = (192, 112);
/// Drawings of builds that are kept. The oldest go first.
const KEPT: usize = 60;

/// Drawings that are done, and those still being made.
#[derive(Resource, Default)]
struct Portraits {
    images: HashMap<Part, Handle<Image>>,
    tasks: Vec<(Part, Task<Portrait>)>,
    started: bool,
    builds: Vec<(Loadout, Handle<Image>)>,
    /// One drawing of a build at a time: the parts are more urgent.
    drawing: Option<(Loadout, Task<Portrait>)>,
}

/// A frame that wants a drawing of this whole car.
#[derive(Component, Clone, Debug)]
pub struct BuildPicture(pub Loadout);

/// Asks for all of them, most wanted first.
fn start(mut portraits: ResMut<Portraits>) {
    if portraits.started {
        return;
    }
    portraits.started = true;
    let pool = AsyncComputeTaskPool::get_or_init(Default::default);
    for part in Part::all() {
        let task = pool.spawn(async move {
            let (subject, angle) = subject(part);
            draw(&subject, angle, SIZE.0, SIZE.1)
        });
        portraits.tasks.push((part, task));
    }
}

/// What to draw for a part, and from where.
fn subject(part: Part) -> (Subject, Angle) {
    match part {
        Part::Shell(shell) => cast::shell(shell),
        Part::Drivetrain(drivetrain) => cast::drivetrain(drivetrain),
        Part::Primary(weapon) => cast::primary(weapon),
        Part::Secondary(weapon) => cast::secondary(weapon),
        Part::Core(core) => cast::power_core(core),
    }
}

fn image_of(picture: Portrait) -> Image {
    Image::new(
        Extent3d {
            width: picture.width as u32,
            height: picture.height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        picture.rgba,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Finished drawings become images.
fn collect(mut portraits: ResMut<Portraits>, mut images: ResMut<Assets<Image>>) {
    let Portraits {
        images: done,
        tasks,
        builds,
        drawing,
        ..
    } = &mut *portraits;
    tasks.retain_mut(|(part, task)| {
        let Some(picture) = block_on(future::poll_once(task)) else {
            return true;
        };
        done.insert(*part, images.add(image_of(picture)));
        false
    });
    if let Some((_, task)) = drawing
        && let Some(picture) = block_on(future::poll_once(task))
        && let Some((build, _)) = drawing.take()
    {
        if builds.len() >= KEPT {
            builds.remove(0);
        }
        builds.push((build, images.add(image_of(picture))));
    }
}

/// Whether two builds look the same. The name and the file do not matter.
fn same_look(a: &Loadout, b: &Loadout) -> bool {
    a.shell == b.shell
        && a.drivetrain == b.drivetrain
        && a.primary == b.primary
        && a.secondary == b.secondary
        && a.paint.base == b.paint.base
        && a.paint.accent == b.paint.accent
}

/// Hangs a drawing into its frame as soon as both are there.
fn hang(
    mut portraits: ResMut<Portraits>,
    frames: Query<(Entity, &PartPicture), Without<Hung>>,
    builds: Query<(Entity, &BuildPicture), Without<Hung>>,
    mut commands: Commands,
) {
    let mut put = |entity: Entity, image: &Handle<Image>| {
        commands.entity(entity).insert(Hung).with_child((
            ImageNode::new(image.clone()),
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            Pickable::IGNORE,
        ));
    };
    for (entity, PartPicture(part)) in &frames {
        if let Some(image) = portraits.images.get(part) {
            put(entity, image);
        }
    }
    let mut wanted = None;
    for (entity, BuildPicture(build)) in &builds {
        match portraits.builds.iter().find(|(b, _)| same_look(b, build)) {
            Some((_, image)) => put(entity, image),
            None => {
                wanted.get_or_insert(build);
            }
        }
    }
    if let Some(build) = wanted
        && portraits.drawing.is_none()
        && portraits.tasks.is_empty()
    {
        let build = build.clone();
        let car = build.clone();
        let task = AsyncComputeTaskPool::get().spawn(async move {
            let (subject, angle) = cast::car(&car);
            draw(&subject, angle, SMALL.0, SMALL.1)
        });
        portraits.drawing = Some((build, task));
    }
}

/// This frame has its picture.
#[derive(Component)]
struct Hung;

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Portraits>()
        .add_systems(OnEnter(client_base::state::AppState::Garage), start)
        .add_systems(
            Update,
            (collect.run_if(waiting), hang).chain().run_if(super::open),
        );
}

fn waiting(portraits: Res<Portraits>) -> bool {
    !portraits.tasks.is_empty() || portraits.drawing.is_some()
}
