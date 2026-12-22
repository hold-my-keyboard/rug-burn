//! Light that has bounced around the room, worked out once and kept on disk.
//!
//! When the room is complete, its triangles, the sun and the lamps go to a background thread. There
//! rays bounce until the light has settled, into a grid of ambient light ([`volume`]) and a few
//! pictures for reflections ([`probes`]). It takes some seconds on the first start and nothing
//! afterwards: the result is stored under a key made from the triangles, colours and lights. Until
//! it is ready the room has its even ambient light.
//!
//! The raster and hybrid modes light everything with it (`room_lighting.wesl`). Full ray tracing and
//! the path tracer never read it, so while one of them runs nothing is baked.
//!
//! What belongs to the room is marked with [`FixedRoom`]. Cars, toys, pickups and the lamps of
//! explosions differ from match to match: with them in it the light would be baked again and again and
//! never be found on the disk.

pub mod gather;
pub mod images;
mod patches;
pub mod probes;
pub mod trace;
pub mod volume;

use crate::capabilities::RenderCapabilities;
use crate::raster::bake::trace::{BakeScene, Tracer};
use crate::raster::bake::volume::LightVolume;
use crate::settings::RenderSettings;
use bevy::prelude::*;
use bevy::render::extract_resource::ExtractResource;
use bevy::tasks::{AsyncComputeTaskPool, Task, futures::check_ready};
use bytemuck::{Pod, Zeroable};
use std::hash::{Hash, Hasher};
use std::time::Instant;

/// Bump when the solver changes what it stores.
const VERSION: u32 = 7;
/// Distance between the points of the grid in units. A car is 6 long.
const CELL: f32 = 8.0;

/// Marks what belongs to the room for good: walls, furniture, and the lamps in it. As soon as one
/// thing carries it, only things that carry it count for the baked light. In a world without any
/// (the labs) everything counts that stands still.
#[derive(Component, Clone, Copy, Debug, Default, Reflect)]
#[reflect(Component, Default)]
pub struct FixedRoom;

/// There for as long as parts of the room are still on their way. Its light waits for the last one,
/// or an empty room would be baked first and the first match would begin in that light.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct RoomUnfinished;

/// There while somebody plays: work that is still going on in the background then leaves all but two
/// threads to the game, or the picture would stutter.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct KeepQuiet;

/// The light of the room, ready for the graphics card. Exists once the bake is done.
#[derive(Resource, Clone, Debug, ExtractResource)]
#[extract_app(bevy::render::RenderApp)]
pub struct RoomLight {
    /// Ambient cubes: three slabs along z for the axes, each with the positive sides first in y.
    pub light: Handle<Image>,
    /// How far every point sees along the six axes, and whether it is inside something.
    pub reach: Handle<Image>,
    /// Cube map array, one cube per place.
    pub probes: Handle<Image>,
    pub places: Vec<Vec3>,
    pub min: Vec3,
    pub cell: Vec3,
    pub size: UVec3,
}

/// What the rays have found out.
pub struct Baked {
    pub volume: LightVolume,
    pub probes: Vec<probes::Probe>,
}

#[derive(Resource, Default)]
struct BakeTask(Option<Task<images::Pictures>>);

/// How far the bake is, for loading screens and tests.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BakeState {
    /// The room is still being built, or the way it is lit needs no baked light.
    #[default]
    Waiting,
    Working,
    /// The light is there, or there is no room to light.
    Done,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<BakeTask>()
        .init_resource::<BakeState>()
        .init_resource::<gather::Settling>()
        .register_type::<FixedRoom>()
        .add_systems(
            Update,
            (
                keep_quiet,
                (gather::watch, start)
                    .chain()
                    .run_if(wanted)
                    .run_if(not(resource_exists::<RoomUnfinished>)),
                finish,
            )
                .chain(),
        );
}

fn keep_quiet(quiet: Option<Res<KeepQuiet>>) {
    trace::keep_quiet(quiet.is_some());
}

/// Whether anything on the screen is lit with the baked light. Asked every frame: the light is made
/// when somebody switches to such a mode in the middle of a match, too.
fn wanted(settings: Res<RenderSettings>, card: Res<RenderCapabilities>) -> bool {
    settings.effective_rt(&card).uses_room_lighting()
}

fn start(settled: gather::Settled, mut task: ResMut<BakeTask>, mut state: ResMut<BakeState>) {
    if *state == BakeState::Waiting && settled.is_empty() {
        *state = BakeState::Done;
    }
    let Some(scene) = settled.take() else { return };
    *state = BakeState::Working;
    // A bake that is still running for an older room is dropped.
    let work = async move { images::pack(&bake(&scene)) };
    task.0 = Some(AsyncComputeTaskPool::get().spawn(work));
}

fn finish(
    mut commands: Commands,
    mut task: ResMut<BakeTask>,
    mut state: ResMut<BakeState>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(pictures) = task.0.as_mut().and_then(check_ready) else {
        return;
    };
    task.0 = None;
    *state = BakeState::Done;
    commands.insert_resource(pictures.upload(&mut images));
}

/// Loads the light of this room or works it out.
pub fn bake(scene: &BakeScene) -> Baked {
    let key = key(scene);
    if let Some(baked) = asset_gen::cache::load(&key).and_then(|bytes| Baked::from_bytes(&bytes)) {
        info!("room light: loaded");
        return baked;
    }
    let begin = Instant::now();
    let tracer = Tracer::new(scene);
    let volume = volume::solve(scene, &tracer, CELL);
    let solved = begin.elapsed();
    let probes = probes::capture(&tracer, &volume, &probes::places(&volume));
    let took = begin.elapsed();
    let baked = Baked { volume, probes };
    asset_gen::cache::store(&key, &baked.to_bytes());
    info!(
        "room light: baked {} triangles, {} lamps into {} points in {:.1} s and {} reflection probes in {:.1} s",
        scene.triangles.len(),
        scene.lamps.len(),
        baked.volume.light.len(),
        solved.as_secs_f32(),
        baked.probes.len(),
        (took - solved).as_secs_f32(),
    );
    baked
}

/// Names everything the result depends on.
fn key(scene: &BakeScene) -> String {
    let mut hasher = std::hash::DefaultHasher::new();
    (VERSION, CELL.to_bits(), volume::REACH_CELLS.to_bits()).hash(&mut hasher);
    // A hundredth of a unit is far below what the grid can see.
    let mut point = |v: Vec3| (v * 100.0).round().as_ivec3().to_array().hash(&mut hasher);
    for t in &scene.triangles {
        t.iter().for_each(|v| point(*v));
    }
    point(scene.min);
    point(scene.max);
    let mut floats = |values: &[f32]| {
        for v in values {
            v.to_bits().hash(&mut hasher);
        }
    };
    for s in &scene.surfaces {
        floats(&s.albedo.to_array());
        floats(&s.emission.to_array());
        floats(&[f32::from(u8::from(s.lights_room))]);
    }
    for l in &scene.lamps {
        floats(&l.position.to_array());
        floats(&l.intensity.to_array());
        let (direction, inner, outer) = l.cone.unwrap_or_default();
        floats(&direction.to_array());
        floats(&[l.range, inner, outer]);
    }
    for s in &scene.suns {
        floats(&s.to_sun.to_array());
        floats(&s.illuminance.to_array());
    }
    for w in &scene.windows {
        for v in [
            w.center, w.half_u, w.half_v, w.inward, w.zenith, w.horizon, w.ground,
        ] {
            floats(&v.to_array());
        }
    }
    floats(&scene.sky.to_array());
    scene.surface_of.hash(&mut hasher);
    format!("room light {:016x}", hasher.finish())
}

/// Start of the file.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Header {
    min: [f32; 3],
    cell: [f32; 3],
    size: [u32; 3],
    probes: u32,
}

impl Baked {
    fn to_bytes(&self) -> Vec<u8> {
        let v = &self.volume;
        let header = Header {
            min: v.min.to_array(),
            cell: v.cell.to_array(),
            size: v.size.to_array(),
            probes: self.probes.len() as u32,
        };
        let mut bytes = bytemuck::bytes_of(&header).to_vec();
        // The graphics card gets 32 bits per colour, so the file keeps no more than that.
        let pack = |bytes: &mut Vec<u8>, colors: &[Vec3]| {
            for c in colors {
                bytes.extend(images::rgb9e5(*c).to_le_bytes());
            }
        };
        for faces in &v.light {
            pack(&mut bytes, faces);
        }
        bytes.extend(v.reach.iter().flatten());
        bytes.extend(v.solid.iter().map(|s| u8::from(*s)));
        for probe in &self.probes {
            bytes.extend(bytemuck::bytes_of(&probe.position.to_array()));
            for face in &probe.faces {
                pack(&mut bytes, face);
            }
        }
        bytes
    }

    fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (header, mut rest) = bytes.split_at_checked(size_of::<Header>())?;
        let header: Header = bytemuck::pod_read_unaligned(header);
        let size = UVec3::from_array(header.size);
        let count = (size.x as usize)
            .checked_mul(size.y as usize)?
            .checked_mul(size.z as usize)?;
        let mut take = |len: usize| {
            let (part, left) = rest.split_at_checked(len)?;
            rest = left;
            Some(part)
        };
        let unpack = |bytes: &[u8]| -> Vec<Vec3> {
            bytes
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| images::from_rgb9e5(u32::from_le_bytes(*b)))
                .collect()
        };
        let light = unpack(take(count.checked_mul(24)?)?)
            .as_chunks::<6>()
            .0
            .to_vec();
        let reach = take(count.checked_mul(6)?)?.as_chunks::<6>().0.to_vec();
        let solid = take(count)?.iter().map(|s| *s != 0).collect();
        let mut probes = Vec::new();
        for _ in 0..header.probes.min(probes::MAX_PROBES as u32) {
            let position: [f32; 3] = bytemuck::pod_read_unaligned(take(12)?);
            let mut faces = Vec::new();
            for _ in 0..6 {
                faces.push(unpack(take(probes::face_len() * 4)?));
            }
            probes.push(probes::Probe {
                position: position.into(),
                faces,
            });
        }
        Some(Self {
            volume: LightVolume {
                min: header.min.into(),
                cell: header.cell.into(),
                size,
                light,
                reach,
                solid,
            },
            probes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::RtMode;

    #[test]
    fn a_stored_bake_comes_back_the_same() {
        let mut volume = LightVolume::new(Vec3::splat(-10.0), Vec3::new(20.0, 10.0, 6.0), 8.0);
        for (i, faces) in volume.light.iter_mut().enumerate() {
            faces[i % 6] = Vec3::new(1.0, 0.5, i as f32);
        }
        volume.reach[3][2] = 17;
        volume.solid[5] = true;
        let probe = probes::Probe {
            position: Vec3::new(1.0, 2.0, 3.0),
            faces: vec![vec![Vec3::new(4.0, 2.0, 1.0); probes::face_len()]; 6],
        };
        let baked = Baked {
            volume,
            probes: vec![probe],
        };
        let bytes = baked.to_bytes();
        let back = Baked::from_bytes(&bytes).unwrap();
        assert_eq!(back.probes, baked.probes);
        assert_eq!(back.volume.reach, baked.volume.reach);
        assert_eq!(back.volume.solid, baked.volume.solid);
        for (a, b) in back.volume.light.iter().zip(&baked.volume.light) {
            for (a, b) in a.iter().zip(b) {
                assert!(a.distance(*b) <= 0.01 * b.length() + 1e-4, "{a} is not {b}");
            }
        }
        // A file that was cut short is made again instead of crashing.
        for len in [0, 10, 60, bytes.len() / 2, bytes.len() - 1] {
            assert!(Baked::from_bytes(&bytes[..len]).is_none());
        }
    }

    #[test]
    fn the_key_follows_what_the_light_depends_on() {
        let scene = BakeScene {
            triangles: vec![[Vec3::ZERO, Vec3::X, Vec3::Y]],
            surface_of: vec![0],
            surfaces: vec![trace::BakeSurface::default()],
            ..default()
        };
        let before = key(&scene);
        assert_eq!(before, key(&scene.clone()));
        let mut moved = scene.clone();
        moved.triangles[0][0].x = 0.5;
        assert_ne!(before, key(&moved));
        let mut lit = scene.clone();
        lit.sky = Vec3::ONE;
        assert_ne!(before, key(&lit));
    }

    /// More frames than it takes to believe that a world stays empty.
    const LONG: u32 = 600;

    /// A world without anything in it, on a card that can trace rays.
    fn empty_world(rt: RtMode) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, plugin))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Assets<Image>>()
            .insert_resource(RenderCapabilities {
                ray_queries: true,
                ..default()
            })
            .insert_resource(RenderSettings { rt, ..default() });
        app
    }

    fn state_later(app: &mut App) -> BakeState {
        for _ in 0..LONG {
            app.update();
        }
        *app.world().resource::<BakeState>()
    }

    #[test]
    fn nothing_is_baked_for_full_ray_tracing() {
        let mut app = empty_world(RtMode::Full);
        assert_eq!(state_later(&mut app), BakeState::Waiting);
        // Until somebody chooses another mode in the menu.
        app.world_mut().resource_mut::<RenderSettings>().rt = RtMode::Hybrid;
        assert_eq!(state_later(&mut app), BakeState::Done);
        // A card without rays shows the raster mode, whatever is chosen.
        let mut app = empty_world(RtMode::Full);
        app.insert_resource(RenderCapabilities::default());
        assert_eq!(state_later(&mut app), BakeState::Done);
    }

    #[test]
    fn the_light_waits_for_the_last_piece_of_furniture() {
        let mut app = empty_world(RtMode::Off);
        app.insert_resource(RoomUnfinished);
        assert_eq!(state_later(&mut app), BakeState::Waiting);
        app.world_mut().remove_resource::<RoomUnfinished>();
        assert_eq!(state_later(&mut app), BakeState::Done);
    }
}
