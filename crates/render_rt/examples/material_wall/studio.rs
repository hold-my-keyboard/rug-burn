//! Real cars on varnished boards under big soft boxes, set up like our reference picture from an
//! offline renderer: same lights, same lens, same places. Whatever looks worse here is our fault.

use asset_gen::prelude::*;
use asset_gen::wheels::{rim_style, running_gear};
use bevy::mesh::Mesh;
use bevy::prelude::*;
use core_sim::loadout::StripePattern;
use core_sim::prelude::*;
use core_sim::vehicle::Wheels;
use render_rt::prelude::*;
use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d};

/// Nits of a surface that the reference picture calls 1.0, at the exposure of the game's camera.
const UNIT_NITS: f32 = 931.0;
/// Direction the sun shines in.
const SUN: Vec3 = Vec3::new(0.671, -0.555, 0.492);
/// Turn of the floor boards.
const BOARD_YAW: f32 = 1.082;
const BOARD: Vec2 = Vec2::new(8.5, 78.0);
/// Different boards. More of them only cost memory.
const CUTS: usize = 13;

struct Car {
    model: &'static str,
    shell: Shell,
    place: Vec2,
    yaw: f32,
    color: [u8; 3],
}

const CARS: [Car; 7] = [
    car(
        "brickhouse",
        Shell::Brickhouse,
        0.4,
        -4.6,
        -28.0,
        [0xb0, 0x14, 0x18],
    ),
    car(
        "dustmite",
        Shell::Dustmite,
        -6.4,
        -6.0,
        24.0,
        [0xc8, 0x7a, 0x1a],
    ),
    car(
        "zipline",
        Shell::Zipline,
        6.6,
        -6.4,
        -40.0,
        [0x18, 0xa0, 0xa6],
    ),
    car(
        "big_gulch",
        Shell::BigGulch,
        -7.4,
        4.4,
        22.0,
        [0x15, 0x46, 0xb0],
    ),
    car(
        "thimble",
        Shell::Thimble,
        0.6,
        6.2,
        14.0,
        [0x5f, 0x7a, 0x35],
    ),
    car(
        "forkful",
        Shell::Forkful,
        8.4,
        3.6,
        -26.0,
        [0xd0, 0x8a, 0x18],
    ),
    car(
        "longhaul",
        Shell::Longhaul,
        -5.0,
        18.0,
        30.0,
        [0x4a, 0x24, 0x68],
    ),
];

const fn car(model: &'static str, shell: Shell, x: f32, z: f32, yaw: f32, color: [u8; 3]) -> Car {
    Car {
        model,
        shell,
        place: Vec2::new(x, z),
        yaw,
        color,
    }
}

/// A soft box: middle, direction of its light, width and height, colour, brightness.
const BOXES: [(Vec3, Vec3, Vec2, Vec3, f32); 5] = [
    (
        Vec3::new(-34.0, 24.0, 11.0),
        Vec3::new(0.809, -0.547, -0.214),
        Vec2::new(13.0, 22.0),
        Vec3::new(0.93, 0.96, 1.0),
        10.0,
    ),
    (
        Vec3::new(-34.0, 24.0, -4.0),
        Vec3::new(0.82, -0.554, 0.145),
        Vec2::new(13.0, 22.0),
        Vec3::new(0.93, 0.96, 1.0),
        10.0,
    ),
    (
        Vec3::new(-34.0, 24.0, -19.0),
        Vec3::new(0.737, -0.499, 0.455),
        Vec2::new(13.0, 22.0),
        Vec3::new(0.93, 0.96, 1.0),
        10.0,
    ),
    (
        Vec3::new(4.0, 34.0, 8.0),
        Vec3::new(-0.116, -0.986, -0.116),
        Vec2::new(46.0, 12.0),
        Vec3::new(1.0, 0.97, 0.92),
        5.2,
    ),
    (
        Vec3::new(30.0, 14.0, 34.0),
        Vec3::new(-0.68, -0.272, -0.68),
        Vec2::new(26.0, 10.0),
        Vec3::new(0.8, 0.89, 1.0),
        9.8,
    ),
];

/// Walls of a grey studio, so that nothing reflects a black void. Middle, direction, size. They leave
/// the way of the sun free.
const WALLS: [(Vec3, Vec3, Vec2); 5] = [
    (
        Vec3::new(0.0, 60.0, 130.0),
        Vec3::NEG_Z,
        Vec2::new(300.0, 120.0),
    ),
    (
        Vec3::new(130.0, 60.0, 0.0),
        Vec3::NEG_X,
        Vec2::new(300.0, 120.0),
    ),
    (
        Vec3::new(-130.0, 25.0, 0.0),
        Vec3::X,
        Vec2::new(300.0, 50.0),
    ),
    (
        Vec3::new(0.0, 25.0, -130.0),
        Vec3::Z,
        Vec2::new(300.0, 50.0),
    ),
    (
        Vec3::new(40.0, 120.0, 40.0),
        Vec3::NEG_Y,
        Vec2::new(200.0, 200.0),
    ),
];
const WALL_COLOR: Vec3 = Vec3::new(0.30, 0.34, 0.40);
const WALL_LIGHT: f32 = 0.22;

/// Eye, target and vertical field of view of the reference picture (2560 x 1080).
pub fn view() -> (Vec3, Vec3, f32) {
    let eye = Vec3::new(-3.4, 5.6, -23.5);
    (eye, eye + Vec3::new(0.149, -0.176, 0.973) * 20.0, 27.5)
}

fn job(color: [u8; 3]) -> PaintJob {
    PaintJob {
        base: color,
        accent: [0xe6, 0xe0, 0xcc],
        stripes: StripePattern::None,
        flake: 200,
        roughness: 90,
        clearcoat: 255,
        weathering: 12,
        ..default()
    }
}

/// Spawns the cars. `only` leaves all other cars out.
pub fn build(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    surfaces: &mut Surfaces,
    only: Option<&str>,
) {
    for car in &CARS {
        if only.is_none_or(|name| name == car.model) {
            spawn_car(commands, meshes, surfaces, car);
        }
    }
}

/// Spawns the boards of the reference picture, or one big slab of something else.
pub fn floor(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    surfaces: &mut Surfaces,
    kind: Option<SurfaceKind>,
) {
    let Some(kind) = kind else {
        boards(commands, meshes, surfaces);
        return;
    };
    let slab = rounded_box(Vec3::new(120.0, 0.9, 120.0), 0.05, 2).mesh(kind);
    let handle = surfaces.get(kind);
    commands.spawn((
        visual(meshes.add(slab), &handle),
        Transform::from_xyz(0.0, -0.9, 0.0),
    ));
}

/// Spawns sun, soft boxes and walls.
pub fn light(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    // The camera does not see the soft boxes themselves, only what they do.
    let mut panel = |middle: Vec3, light: Vec3, size: Vec2, nits: Vec3, seen: bool| {
        let up = if light.y.abs() > 0.9 {
            Vec3::Z
        } else {
            Vec3::Y
        };
        let mesh = Mesh::from(Rectangle::from_size(size))
            .with_generated_tangents()
            .unwrap_or_else(|_| Mesh::from(Rectangle::from_size(size)));
        let mesh = meshes.add(mesh);
        let material = plain.add(StandardMaterial {
            base_color: Color::BLACK,
            emissive: LinearRgba::rgb(nits.x, nits.y, nits.z),
            ..default()
        });
        let place = Transform::from_translation(middle).looking_to(-light, up);
        let mut panel = commands.spawn((
            RaytracingMesh3d(mesh.clone()),
            RaytracingMaterial3d(material.clone()),
            place,
        ));
        if seen {
            panel.insert((Mesh3d(mesh), MeshMaterial3d(material)));
        }
    };
    for (middle, light, size, color, bright) in BOXES {
        panel(middle, light, size, color * bright * UNIT_NITS, false);
    }
    for (middle, light, size) in WALLS {
        panel(
            middle,
            light,
            size,
            WALL_COLOR * WALL_LIGHT * UNIT_NITS,
            true,
        );
    }
    commands.spawn((
        DirectionalLight {
            illuminance: 3.2 * UNIT_NITS,
            color: Color::linear_rgb(1.0, 0.86, 0.68),
            ..default()
        },
        Transform::default().looking_to(SUN, Vec3::Y),
    ));
}

/// One mesh per surface, baked into body space like the game does it.
fn spawn_car(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    surfaces: &mut Surfaces,
    car: &Car,
) {
    let path = asset_gen::assets_dir()
        .join("models/vehicles")
        .join(format!("{}.glb", car.model));
    let model = match load_glb(&path) {
        Ok(model) => model,
        Err(error) => {
            warn!("{error}");
            return;
        }
    };
    let mut parts: Vec<(Surface, MeshData)> = Vec::new();
    for (index, node) in model.nodes.iter().enumerate() {
        let place = model.global(index);
        for primitive in node.lods.first().into_iter().flatten() {
            match parts.iter_mut().find(|(s, _)| *s == primitive.surface) {
                Some((_, mesh)) => mesh.append(&primitive.mesh, place),
                None => parts.push((primitive.surface, primitive.mesh.transformed(place))),
            }
        }
    }
    let paint = job(car.color);
    let gear = running_gear(car.shell, Drivetrain::Slick, rim_style(car.shell, &paint));
    let wheels = Wheels::default();
    for part in gear.parts.iter().filter(|p| p.shows(false)) {
        let place = gear.anchor_pose(part.anchor, &wheels, 0) * part.pose(0.0, 0.0);
        let Some(mesh) = part.shapes.first().and_then(|s| s.lods.first()) else {
            continue;
        };
        match parts.iter_mut().find(|(s, _)| *s == part.surface) {
            Some((_, all)) => all.append(mesh, place),
            None => parts.push((part.surface, mesh.transformed(place))),
        }
    }
    let (lo, hi) = model.bounds().unwrap_or((Vec3::NEG_ONE, Vec3::ONE));
    let at = Transform::from_xyz(car.place.x, 0.0, car.place.y)
        .with_rotation(Quat::from_rotation_y(car.yaw.to_radians()));
    for (surface, mesh) in parts {
        let handle = surfaces.paint(surface, &paint, hi - lo);
        commands.spawn((
            visual(meshes.add(mesh.mesh(surface.kind)), &handle),
            at,
            PaintDamage::default(),
        ));
    }
}

fn boards(commands: &mut Commands, meshes: &mut Assets<Mesh>, surfaces: &mut Surfaces) {
    let half = Vec3::new(BOARD.x / 2.0 - 0.02, 0.9, BOARD.y / 2.0 - 0.02);
    // Every board is cut from another place of the tree.
    let cuts: Vec<Handle<Mesh>> = (0..CUTS)
        .map(|cut| {
            let mut board = rounded_box(half, 0.05, 2);
            let shift = Vec2::new(cut as f32 * 37.7, cut as f32 * 61.3);
            board.uvs.iter_mut().for_each(|uv| *uv += shift);
            meshes.add(board.mesh(SurfaceKind::Floorboards))
        })
        .collect();
    let handle = surfaces.get(SurfaceKind::Floorboards);
    let turn = Quat::from_rotation_y(BOARD_YAW);
    for row in -14..=14_i32 {
        for piece in -2..=2_i32 {
            let shift = (row * 37 % 100) as f32 / 100.0;
            let at = Vec3::new(
                row as f32 * BOARD.x,
                -half.y,
                (piece as f32 + shift) * BOARD.y,
            );
            let cut = (row * 5 + piece * 3).rem_euclid(CUTS as i32) as usize;
            commands.spawn((
                visual(cuts[cut].clone(), &handle),
                Transform::from_translation(turn * at).with_rotation(turn),
            ));
        }
    }
}
