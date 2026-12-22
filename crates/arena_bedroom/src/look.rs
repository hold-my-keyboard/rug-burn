//! What the room looks like. Worker threads make the meshes and their simpler versions while the
//! loading screen shows; then the finished parts move in a few at a time, so no frame has to wait.
//!
//! The solids are there from the first moment on (`lib.rs`). A part belongs to the room, to a kind of
//! toy (every prop of that kind gets it) or to something that moves.

use crate::level::{Level, Motion, MoverDef};
use crate::movers::Mover;
use crate::{ArenaEntity, Tenants};
use asset_gen::prelude::*;
use asset_gen::simplify;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use core_sim::arena::PropHome;
use render_rt::prelude::*;
use std::collections::VecDeque;

/// Versions of every mesh, from fine to coarse.
const LEVELS: usize = 4;
/// Meshes with fewer triangles have only one version.
const SIMPLE: usize = 160;
/// Triangles that move in per frame, at most.
const PER_FRAME: usize = 200_000;
/// Turns of the rollers in a booster, in radians per second.
const ROLLER_SPEED: f32 = 21.0;

/// How far the room's looks are, for the loading screen. Finished when both numbers are equal.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Furnishing {
    pub done: usize,
    pub all: usize,
    /// While this is set the parts are not handed to the workers. There are thousands of them, and a
    /// loading screen would stand in line behind them.
    pub wait: bool,
}

impl Default for Furnishing {
    fn default() -> Self {
        Self {
            done: 0,
            all: 1,
            wait: false,
        }
    }
}

impl Furnishing {
    pub fn finished(&self) -> bool {
        self.done >= self.all
    }
}

/// Whose looks a part belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    Room,
    Toy(usize),
    Mover(usize),
}

/// One part, ready for the renderer.
struct Baked {
    owner: Owner,
    name: &'static str,
    surface: Surface,
    at: Transform,
    levels: Vec<Mesh>,
    radius: f32,
    triangles: usize,
    motion: Option<Motion>,
}

#[derive(Resource)]
enum Work {
    Modelling(Task<Vec<(Owner, PiecePart)>>),
    Baking(VecDeque<Task<Baked>>),
}

/// Marks a prop whose looks are switched off.
#[derive(Component)]
struct Unseen;

/// A server that is built together with the game has this too, but no surfaces and nobody to see it.
pub fn plugin(app: &mut App) {
    let seen = resource_exists::<SurfaceLibrary>;
    let arrive = move_in.run_if(resource_exists::<Work>);
    app.init_resource::<Furnishing>()
        .add_systems(Startup, start.run_if(seen))
        .add_systems(Update, (arrive, hide).run_if(seen));
}

fn start(mut commands: Commands) {
    let task = AsyncComputeTaskPool::get().spawn(async { parts(Level::build(Detail::Full)) });
    commands.insert_resource(Work::Modelling(task));
    // The light of the room waits until all of it is there.
    commands.insert_resource(RoomUnfinished);
}

/// Every part of the room with its owner. The numbers match those of [`Tenants`].
fn parts(level: Level) -> Vec<(Owner, PiecePart)> {
    fn moving(def: MoverDef, next: &mut usize, out: &mut Vec<(Owner, PiecePart)>) {
        let owner = Owner::Mover(*next);
        *next += 1;
        out.extend(def.piece.parts.into_iter().map(|p| (owner, p)));
        if let Some(carried) = def.carries {
            moving(*carried, next, out);
        }
    }
    let mut out: Vec<_> = level
        .piece
        .parts
        .into_iter()
        .map(|p| (Owner::Room, p))
        .collect();
    let mut next = 0;
    for def in level.movers {
        moving(def, &mut next, &mut out);
    }
    for (i, def) in level.toys.into_iter().enumerate() {
        out.extend(def.toy.piece.parts.into_iter().map(|p| (Owner::Toy(i), p)));
    }
    out
}

/// Turning parts of a track are named after their axis; the positive way carries cars forward.
fn roller(name: &str) -> Option<Motion> {
    let axis = if name.starts_with("Spin_X") {
        Vec3::X
    } else if name.starts_with("Spin_Y") {
        Vec3::Y
    } else {
        return None;
    };
    Some(Motion::Spin {
        axis,
        speed: ROLLER_SPEED,
    })
}

fn bake(owner: Owner, part: PiecePart) -> Baked {
    let PiecePart {
        name,
        mut mesh,
        surface,
        transform: mut at,
        ..
    } = part;
    let motion = roller(name);
    // The renderer measures distances from the origin of a mesh, so that has to be in its middle.
    if motion.is_none() {
        let lo = mesh.positions.iter().copied().fold(Vec3::MAX, Vec3::min);
        let hi = mesh.positions.iter().copied().fold(Vec3::MIN, Vec3::max);
        let middle = (lo + hi) / 2.0;
        if middle.is_finite() {
            for p in &mut mesh.positions {
                *p -= middle;
            }
            at.translation = at.transform_point(middle);
        }
    }
    let radius = mesh
        .positions
        .iter()
        .map(|p| p.length())
        .fold(0.0, f32::max);
    let triangles = mesh.triangle_count();
    // Letters are nothing but thin strokes: with fewer triangles whole strokes go and titles turn into scribble.
    let mut levels = if triangles > SIMPLE && name != "print" {
        simplify::levels(&mesh, LEVELS)
    } else {
        vec![mesh]
    };
    levels.dedup_by(|a, b| a.indices.len() == b.indices.len());
    Baked {
        owner,
        name,
        surface,
        at,
        levels: levels.iter().map(|m| m.mesh(surface.kind)).collect(),
        radius,
        triangles,
        motion,
    }
}

/// Hands the parts to the workers, then takes them over one by one.
fn move_in(
    mut commands: Commands,
    mut work: ResMut<Work>,
    mut progress: ResMut<Furnishing>,
    tenants: Res<Tenants>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Surfaces,
) {
    match &mut *work {
        Work::Modelling(task) => {
            if progress.wait {
                return;
            }
            let Some(parts) = block_on(poll_once(task)) else {
                return;
            };
            progress.all = parts.len().max(1);
            let pool = AsyncComputeTaskPool::get();
            let tasks = parts
                .into_iter()
                .map(|(owner, part)| pool.spawn(async move { bake(owner, part) }))
                .collect();
            *work = Work::Baking(tasks);
        }
        Work::Baking(tasks) => {
            let mut triangles = 0;
            while triangles < PER_FRAME
                && let Some(task) = tasks.front_mut()
            {
                let Some(part) = block_on(poll_once(task)) else {
                    break;
                };
                tasks.pop_front();
                triangles += part.triangles;
                progress.done += 1;
                settle(&mut commands, &tenants, &mut meshes, &mut surfaces, part);
            }
            if tasks.is_empty() {
                progress.done = progress.all;
                commands.remove_resource::<Work>();
                commands.remove_resource::<RoomUnfinished>();
                info!("the room looks finished: {} parts", progress.all);
            }
        }
    }
}

/// Spawns one part wherever it belongs.
fn settle(
    commands: &mut Commands,
    tenants: &Tenants,
    meshes: &mut Assets<Mesh>,
    surfaces: &mut Surfaces,
    part: Baked,
) {
    let surface: SurfaceHandle = surfaces.get(part.surface);
    let levels: Vec<Handle<Mesh>> = part.levels.into_iter().map(|m| meshes.add(m)).collect();
    let mut spawn = |parent: Option<Entity>| {
        let mut entity = commands.spawn((Name::new(part.name), part.at));
        if levels.len() > 1 {
            entity.insert(visual_lods(levels.clone(), part.radius, &surface));
        } else if let Some(only) = levels.first() {
            entity.insert(visual(only.clone(), &surface));
        }
        if let Some(motion) = part.motion {
            entity.insert(Mover {
                home: part.at,
                motion,
            });
        }
        match parent {
            Some(parent) => entity.insert(ChildOf(parent)),
            None => entity.insert(ArenaEntity),
        };
        // What turns all the time is no part of the light that is worked out once.
        if part.motion.is_some() {
            entity.remove::<FixedRoom>();
        }
    };
    match part.owner {
        Owner::Room => spawn(None),
        Owner::Mover(i) => spawn(tenants.movers.get(i).copied()),
        Owner::Toy(i) => {
            for prop in tenants.toys.get(i).into_iter().flatten() {
                spawn(Some(*prop));
            }
        }
    }
}

type Showing<'a> = (Entity, &'a PropHome, Ref<'a, Children>, Has<Unseen>);

/// What is broken or on its way home is neither seen nor reflected.
fn hide(mut commands: Commands, props: Query<Showing, Or<(Changed<PropHome>, Changed<Children>)>>) {
    for (prop, home, parts, unseen) in &props {
        let gone = home.returns_in > 0.0;
        // Parts that just moved in are shown, whatever the prop is.
        if gone == unseen && !(gone && parts.is_changed()) {
            continue;
        }
        for part in &*parts {
            commands.entity(*part).queue(set_shown(!gone));
        }
        if gone {
            commands.entity(prop).insert(Unseen);
        } else {
            commands.entity(prop).remove::<Unseen>();
        }
    }
}
