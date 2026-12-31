//! Pieces from [`asset_gen::catalog`] in the game's own renderer, from the height of a car.
//!
//! ```text
//! --scene viewer --model piece:dresser      in the real room, in the patch of sun on the floor
//! --scene viewer --model studio:dresser     on the viewer's table, to judge shape and material
//! ```
//!
//! In the room the piece stands at the origin and the room is moved around it, so `--camera` takes the
//! same numbers as the `piece_sheet` example. Things for a wall hang on the west wall, which is free from end
//! to end. On the table the front (-Z) is turned to the camera.

use arena_bedroom::plan::SUN_DIRECTION;
use asset_gen::catalog::{self, Entry, Mount};
use asset_gen::furniture::{self, Facing, OnWall, Opening, RoomSpec};
use asset_gen::prelude::*;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::state::AppState;
use client_cars::viewer::{AddViewerScene, Studio, Turntable, scene_details};
use core_sim::prelude::*;
use render_rt::prelude::*;
use std::f32::consts::PI;

/// The model that stands beside every piece, for the scale.
const YARDSTICK: &str = "vehicles/dustmite.glb";
/// Where the sun falls on the floor of the room.
const SUNNY_FLOOR: Vec3 = Vec3::new(-15.0, 0.0, -10.0);
/// Height of the middle of things that hang on a wall.
const EYE_LEVEL: f32 = 110.0;
/// Radians per second of the camera that circles in the room.
const ORBIT_SPEED: f32 = 0.25;
/// Where it starts, and the direction from which one sees the front of a piece.
const ORBIT_START: f32 = 4.0;
const IN_FRONT: f32 = 1.5 * PI;

/// Circles around the piece while no `--camera` is given.
#[derive(Component)]
struct Orbit {
    target: Vec3,
    /// Horizontal distance and height over the target.
    reach: Vec2,
    /// Radians it has gone so far.
    way: f32,
    /// To and fro in front of a wall, or it would go through that.
    swings: bool,
}

impl Orbit {
    fn angle(&self) -> f32 {
        if self.swings {
            IN_FRONT + (ORBIT_START - IN_FRONT) * self.way.cos()
        } else {
            ORBIT_START + self.way
        }
    }
}

/// The hole in a wall that this piece fills. The room is built with it, so there is nothing to hang up.
fn hole_of(name: &str) -> Option<OnWall> {
    let room = RoomSpec::default();
    let above_the_floor = |hole: Opening| {
        let x = hole.center().x;
        OnWall::new(x, 0.0, room.max.z, Facing::North)
    };
    match name {
        "window" | "blinds" => {
            let middle = room.window.center();
            Some(OnWall::new(middle.x, middle.y, room.min.z, Facing::South))
        }
        "door" => Some(above_the_floor(room.door)),
        "closet_doors" => Some(above_the_floor(room.closet)),
        _ => None,
    }
}

/// A place on the free wall for a piece with these corners: its middle at the height of the eyes. What has
/// nothing below its origin is measured from the floor, like the chart for the height of children.
fn on_the_free_wall(lo: Vec3, hi: Vec3) -> OnWall {
    let y = if lo.y > -1.0 {
        0.0
    } else {
        EYE_LEVEL - (lo.y + hi.y) / 2.0
    };
    OnWall::new(RoomSpec::default().min.x, y, 0.0, Facing::East)
}

/// The piece `--model` asks for, or a message with all names.
fn wanted(args: &Args) -> Option<Entry> {
    let name = scene_details(args);
    let found = catalog::find(name);
    if found.is_none() {
        let names = catalog::names().join(", ");
        error!("no piece `{name}`. There are: {names}");
    }
    found
}

fn size_of(name: &str, piece: &Piece) -> (Vec3, Vec3) {
    let (lo, hi) = furniture::bounds(piece).unwrap_or((Vec3::NEG_ONE, Vec3::ONE));
    let triangles: usize = piece.parts.iter().map(|p| p.mesh.triangle_count()).sum();
    info!("{name}: {lo:.1} to {hi:.1}, {triangles} triangles");
    (lo, hi)
}

fn on_the_table(mut studio: Studio) {
    let Some(entry) = wanted(&studio.args) else {
        return;
    };
    let piece = (entry.build)(Detail::Full);
    let (lo, hi) = size_of(entry.name, &piece);
    // Turned around its middle, so that it stays on the turntable's axis.
    let middle = (lo + hi).with_y(0.0) / 2.0;
    studio.set(lo - middle, hi - middle, Vec3::new(-0.62, 0.42, 1.0));
    let table = (
        Turntable,
        Transform::from_rotation(Quat::from_rotation_y(PI)),
        Visibility::default(),
    );
    let table = studio.commands.spawn(table).id();
    spawn(
        &mut studio,
        piece,
        Transform::from_translation(-middle),
        Some(table),
    );
}

fn in_the_room(mut studio: Studio, camera: Query<Entity, With<GameCamera>>) {
    let Some(entry) = wanted(&studio.args) else {
        return;
    };
    let piece = (entry.build)(Detail::Full);
    let (lo, hi) = size_of(entry.name, &piece);
    let hole = hole_of(entry.name);
    let place = match entry.mount {
        Mount::Room => Transform::IDENTITY,
        Mount::Wall => hole.unwrap_or_else(|| on_the_free_wall(lo, hi)).transform(),
        Mount::Floor => Transform::from_translation(SUNNY_FLOOR),
    };
    let around = Transform::from_matrix(place.to_matrix().inverse());
    if hole.is_none() {
        spawn(&mut studio, piece, Transform::IDENTITY, None);
    }
    if let (false, Some(room)) = (entry.mount == Mount::Room, catalog::find("room")) {
        spawn(&mut studio, (room.build)(Detail::Full), around, None);
    }
    outdoors(&mut studio, around);
    match entry.mount {
        Mount::Wall => {}
        Mount::Room => yardstick(&mut studio, Vec3::new(-30.0, 0.0, 40.0)),
        Mount::Floor => yardstick(&mut studio, Vec3::new(lo.x - 5.0, 0.0, lo.z - 4.0)),
    }
    if let (None, Ok(camera)) = (&studio.args.camera, camera.single()) {
        let size = (hi - lo).length();
        let target = match entry.mount {
            Mount::Room => Vec3::new(0.0, 60.0, 0.0),
            _ => (lo + hi) / 2.0,
        };
        studio.commands.entity(camera).insert(Orbit {
            target,
            reach: Vec2::new((size * 0.8).clamp(6.0, 170.0), size.min(120.0) * 0.12),
            way: 0.0,
            swings: entry.mount == Mount::Wall,
        });
    }
}

fn spawn(studio: &mut Studio, piece: Piece, at: Transform, on: Option<Entity>) {
    for part in piece.parts {
        let mesh = studio.meshes.add(part.mesh.mesh(part.surface.kind));
        let surface = studio.surfaces.get(part.surface);
        let name = Name::new(part.name.to_owned());
        let mut entity = studio
            .commands
            .spawn((name, visual(mesh, &surface), at * part.transform));
        if let Some(parent) = on {
            entity.insert(ChildOf(parent));
        }
    }
}

/// Sun and sky behind the window of the room, which has been moved by `around`.
fn outdoors(studio: &mut Studio, around: Transform) {
    let sun = Transform::default().looking_to(SUN_DIRECTION, Vec3::Y);
    studio.commands.spawn((
        DirectionalLight {
            illuminance: 60_000.0,
            shadow_maps_enabled: false,
            ..default()
        },
        around * sun,
    ));
    let (portal, window) = arena_bedroom::light::daylight();
    studio.commands.spawn((portal, around * window));
    // What one sees through the window.
    let sky = studio.surfaces.get(SurfaceKind::SkyBackdrop);
    let panel = rounded_box(Vec3::new(900.0, 420.0, 1.0), 0.5, 1);
    let mesh = studio.meshes.add(panel.mesh(SurfaceKind::SkyBackdrop));
    let at = Transform::from_xyz(96.0, 260.0, -430.0);
    studio.commands.spawn((visual(mesh, &sky), around * at));
}

/// A toy car, to compare sizes with.
fn yardstick(studio: &mut Studio, at: Vec3) {
    let path = asset_gen::assets_dir().join("models").join(YARDSTICK);
    let Ok(model) = load_glb(&path) else {
        return;
    };
    let size = model.bounds().map_or(Vec3::ONE, |(lo, hi)| hi - lo);
    let place = Transform::from_translation(at).with_rotation(Quat::from_rotation_y(0.6));
    let job = PaintJob::default();
    for (index, node) in model.nodes.iter().enumerate() {
        for primitive in node.lods.first().into_iter().flatten() {
            let surface = studio.surfaces.paint(primitive.surface, &job, size);
            let mesh = primitive.mesh.mesh(primitive.surface.kind);
            let mesh = studio.meshes.add(mesh);
            let at = place * model.global(index);
            studio.commands.spawn((visual(mesh, &surface), at));
        }
    }
}

fn orbit(time: Res<Time>, mut eyes: Query<(&mut Orbit, &mut Transform, &mut LensFocus)>) {
    for (mut orbit, mut eye, mut lens) in &mut eyes {
        orbit.way += time.delta_secs() * ORBIT_SPEED;
        let (sin, cos) = orbit.angle().sin_cos();
        let out = Vec3::new(cos * orbit.reach.x, orbit.reach.y, sin * orbit.reach.x);
        *eye = Transform::from_translation(orbit.target + out).looking_at(orbit.target, Vec3::Y);
        lens.distance = eye.translation.distance(orbit.target);
        lens.strength = 0.0;
    }
}

pub fn plugin(app: &mut App) {
    app.add_viewer_scene("piece", in_the_room)
        .add_viewer_scene("studio", on_the_table)
        .add_systems(Update, orbit.run_if(in_state(AppState::Viewer)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_for_a_wall_hang_between_floor_and_ceiling() {
        let room = RoomSpec::default();
        for entry in catalog::entries() {
            if entry.mount != Mount::Wall || hole_of(entry.name).is_some() {
                continue;
            }
            let (lo, hi) = furniture::bounds(&(entry.build)(Detail::Full)).unwrap();
            let y = on_the_free_wall(lo, hi).at.y;
            let name = entry.name;
            assert!(y + lo.y >= 0.0, "{name} goes into the floor");
            assert!(y + hi.y <= room.max.y, "{name} goes through the ceiling");
            // Seen from the front, the wall runs along x.
            assert!(
                hi.x.max(-lo.x) < room.max.z,
                "{name} is wider than the wall"
            );
        }
    }

    #[test]
    fn doors_and_windows_are_shown_in_their_holes() {
        let room = RoomSpec::default();
        let door = hole_of("door").unwrap();
        assert_eq!(door.at, Vec3::new(-53.0, 0.0, 210.0));
        assert_eq!(hole_of("blinds"), hole_of("window"));
        assert_eq!(hole_of("window").unwrap().at.z, room.min.z);
        assert_eq!(hole_of("pinboard"), None);
    }

    #[test]
    fn the_camera_stays_in_front_of_a_wall() {
        let at = |way, swings| {
            let orbit = Orbit {
                target: Vec3::ZERO,
                reach: Vec2::ONE,
                way,
                swings,
            };
            orbit.angle().sin()
        };
        for step in 0..100 {
            assert!(at(step as f32 * 0.1, true) < -0.7, "-Z is in front");
        }
        assert!(at(PI, false) > 0.7, "it goes round what stands free");
    }
}
