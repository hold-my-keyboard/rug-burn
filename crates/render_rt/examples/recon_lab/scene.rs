//! The scenes: a corner of a room with everything that is hard on a denoiser or an upscaler.

use crate::Args;
use crate::capture::Frame;
use asset_gen::mesh::{MeshData, lathe, rounded_box};
use asset_gen::prelude::*;
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use render_rt::prelude::*;
use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d};
use std::f32::consts::{PI, TAU};

/// Glow that ends up mid-grey at the game's exposure, for `--glow`.
const GLOW: f32 = 1_600.0;
/// Edge length of the generated test textures.
const TEXTURE: u32 = 1024;

/// The toy car that drives through the scene.
#[derive(Component)]
struct Car;

/// Spins with the distance the car has driven.
#[derive(Component)]
struct Wheel;

/// A lamp that is switched on and off in the `flash` view.
#[derive(Component)]
struct Flash;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, (make_patterns, build, repaint).chain())
        .add_systems(Update, (drive, flash));
}

/// Seconds of motion so far. Follows the frame number, so every run shows the same thing.
fn motion_time(args: &Args, frame: &Frame) -> f32 {
    frame.0.min(args.freeze.unwrap_or(u32::MAX)) as f32 / 60.0
}

/// Where the car is and how fast it goes, in units per second along -Z.
fn car_speed(view: &str) -> f32 {
    match view {
        "chase" => 55.0,
        "pass" => 60.0,
        "cavern" => 14.0,
        _ => 0.0,
    }
}

fn car_transform(view: &str, time: f32) -> Transform {
    let travelled = car_speed(view) * time;
    match view {
        // Crosses the picture from left to right around frame 120.
        "pass" => Transform::from_xyz(travelled - 120.0, 0.0, 0.0)
            .with_rotation(Quat::from_rotation_y(-PI / 2.0)),
        "chase" | "cavern" => Transform::from_xyz(0.0, 0.0, 110.0 - travelled),
        _ => Transform::from_xyz(0.0, 0.0, 0.0).with_rotation(Quat::from_rotation_y(0.7)),
    }
}

fn camera_transform(view: &str, time: f32) -> Transform {
    let look = |eye: Vec3, at: Vec3| Transform::from_translation(eye).looking_at(at, Vec3::Y);
    match view {
        "chase" | "cavern" => {
            let car = car_transform(view, time).translation;
            look(
                car + Vec3::new(3.0, 7.5, 17.0),
                car + Vec3::new(0.0, 1.5, -4.0),
            )
        }
        "pass" => look(Vec3::new(0.0, 7.0, 24.0), Vec3::new(0.0, 1.5, 0.0)),
        "turn" => {
            let yaw = 1.2 * (time * 1.5).sin();
            Transform::from_xyz(-6.0, 6.0, 22.0).with_rotation(Quat::from_euler(
                EulerRot::YXZ,
                yaw,
                -0.12,
                0.0,
            ))
        }
        "wires" => look(Vec3::new(-20.0, 9.0, 12.0), Vec3::new(-20.0, 7.0, -30.0)),
        "pan" => {
            let x = -28.0 + time * 6.0;
            look(Vec3::new(x, 9.0, 12.0), Vec3::new(x, 7.0, -30.0))
        }
        "chrome" => {
            let angle = 0.9 + time * 0.5;
            look(
                Vec3::new(angle.sin() * 11.0, 4.0, angle.cos() * 11.0),
                Vec3::new(0.0, 1.8, 0.0),
            )
        }
        _ => look(Vec3::new(9.0, 7.0, 15.0), Vec3::new(1.0, 0.8, 0.0)),
    }
}

fn drive(
    args: Res<Args>,
    frame: Res<Frame>,
    mut cars: Query<&mut Transform, (With<Car>, Without<Wheel>, Without<GameCamera>)>,
    mut wheels: Query<&mut Transform, (With<Wheel>, Without<GameCamera>)>,
    mut cameras: Query<&mut Transform, With<GameCamera>>,
) {
    let time = motion_time(&args, &frame);
    for mut car in &mut cars {
        car.set_if_neq(car_transform(&args.view, time));
    }
    for mut wheel in &mut wheels {
        let rotation = Quat::from_rotation_x(-car_speed(&args.view) * time / 1.1);
        let turned = wheel.with_rotation(rotation);
        wheel.set_if_neq(turned);
    }
    for mut camera in &mut cameras {
        // The reference path tracer starts over whenever the camera is touched.
        camera.set_if_neq(camera_transform(&args.view, time));
    }
}

/// On for ten frames in every forty: muzzle flashes and explosions.
fn flash(args: Res<Args>, frame: Res<Frame>, mut lamps: Query<&mut Transform, With<Flash>>) {
    let time = frame.0.min(args.freeze.unwrap_or(u32::MAX));
    let on = args.view == "flash" && time % 40 < 10;
    for mut lamp in &mut lamps {
        let place = lamp.translation.with_y(if on { 9.0 } else { -500.0 });
        let moved = lamp.with_translation(place);
        lamp.set_if_neq(moved);
    }
}

/// The two patterned materials.
#[derive(Resource)]
struct Patterns {
    floor: Handle<StandardMaterial>,
    wall: Handle<StandardMaterial>,
}

/// Remembers what an entity is made of, so `--glow` can repaint it.
#[derive(Component)]
struct MadeOf(Surface);

fn make_patterns(
    mut commands: Commands,
    args: Res<Args>,
    mut images: ResMut<Assets<Image>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let mut material = |pattern| {
        let image = Some(images.add(test_texture(pattern)));
        materials.add(if args.glow {
            StandardMaterial {
                emissive: LinearRgba::rgb(GLOW, GLOW, GLOW),
                emissive_texture: image,
                ..matt_black()
            }
        } else {
            StandardMaterial {
                base_color_texture: image,
                perceptual_roughness: 0.55,
                ..default()
            }
        })
    };
    commands.insert_resource(Patterns {
        floor: material(floor_pattern),
        wall: material(wall_pattern),
    });
}

fn matt_black() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::BLACK,
        reflectance: 0.0,
        perceptual_roughness: 1.0,
        ..default()
    }
}

/// `--glow`: everything shows its colour by itself.
fn repaint(
    mut commands: Commands,
    args: Res<Args>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    things: Query<(Entity, &MadeOf)>,
) {
    if !args.glow {
        return;
    }
    for (entity, made_of) in &things {
        let material = materials.add(StandardMaterial {
            emissive: look(made_of.0).color * GLOW,
            ..matt_black()
        });
        commands.entity(entity).insert((
            MeshMaterial3d(material.clone()),
            RaytracingMaterial3d(material),
        ));
    }
}

struct Builder<'w, 's, 'a> {
    commands: Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    surfaces: Surfaces<'w>,
}

impl Builder<'_, '_, '_> {
    fn put(&mut self, mesh: &MeshData, kind: SurfaceKind, rgb: [u8; 3], at: Transform) -> Entity {
        let surface = Surface::tinted(kind, rgb);
        let mesh = self.meshes.add(mesh.mesh(kind));
        let look = self.surfaces.get(surface);
        self.commands
            .spawn((visual(mesh, &look), MadeOf(surface), at))
            .id()
    }

    /// `tile` is how many units one repeat of the pattern covers.
    fn patterned(
        &mut self,
        mesh: &MeshData,
        material: &Handle<StandardMaterial>,
        tile: f32,
        at: Transform,
    ) {
        let mut data = mesh.clone();
        for uv in &mut data.uvs {
            *uv *= SurfaceKind::WallPaint.tile() / tile;
        }
        let mesh = self.meshes.add(data.mesh(SurfaceKind::WallPaint));
        self.commands.spawn((
            Mesh3d(mesh.clone()),
            RaytracingMesh3d(mesh),
            MeshMaterial3d(material.clone()),
            RaytracingMaterial3d(material.clone()),
            at,
        ));
    }
}

fn build(
    args: Res<Args>,
    commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    patterns: Res<Patterns>,
    surfaces: Surfaces,
) {
    let mut b = Builder {
        commands,
        meshes: &mut meshes,
        surfaces,
    };
    let slab = |x: f32, y: f32, z: f32| rounded_box(Vec3::new(x, y, z), 0.02, 1);
    let at = Transform::from_xyz;

    b.patterned(
        &slab(160.0, 2.0, 160.0),
        &patterns.floor,
        24.0,
        at(0.0, -2.0, 0.0),
    );
    b.patterned(
        &slab(160.0, 30.0, 2.0),
        &patterns.wall,
        30.0,
        at(0.0, 30.0, -62.0),
    );
    b.patterned(
        &slab(2.0, 60.0, 160.0),
        &patterns.wall,
        30.0,
        at(162.0, 60.0, 0.0),
    );

    // Blind slats and wires in front of the wall: thinner and thinner things.
    for i in 0..16 {
        let y = 1.0 + i as f32 * 1.1;
        b.put(
            &slab(9.0, 0.06, 0.4),
            SurfaceKind::BlindSlat,
            [255; 3],
            at(-34.0, y, -28.0).with_rotation(Quat::from_rotation_x(0.6)),
        );
    }
    for i in 0..14 {
        let radius = 0.30 * 0.78f32.powi(i);
        let wire = lathe(&[Vec2::new(radius, 0.0), Vec2::new(radius, 18.0)], 10);
        let x = -22.0 + i as f32 * 1.3;
        let lean = if i % 2 == 0 { 0.0 } else { 0.25 };
        b.put(
            &wire,
            SurfaceKind::BrushedSteel,
            [255; 3],
            at(x, 0.0, -24.0).with_rotation(Quat::from_rotation_z(lean)),
        );
    }

    car(&mut b);
    balls(&mut b);

    // A low roof with a dark space under it, and a glowing lamp inside.
    b.put(
        &slab(22.0, 1.0, 20.0),
        SurfaceKind::WalnutDark,
        [255; 3],
        at(-90.0, 14.0, -20.0),
    );
    if args.view == "cavern" {
        b.put(
            &slab(30.0, 1.0, 130.0),
            SurfaceKind::WalnutDark,
            [255; 3],
            at(0.0, 13.0, 0.0),
        );
        b.put(
            &slab(1.0, 7.0, 130.0),
            SurfaceKind::WalnutDark,
            [255; 3],
            at(-30.0, 6.0, 0.0),
        );
        b.put(
            &slab(1.0, 7.0, 130.0),
            SurfaceKind::WalnutDark,
            [255; 3],
            at(30.0, 6.0, 0.0),
        );
        for z in [-60.0, 0.0, 60.0] {
            b.put(
                &rounded_box(Vec3::splat(3.0), 0.4, 2),
                SurfaceKind::BrickPlastic,
                [40, 90, 210],
                at(-9.0, 3.0, z),
            );
            b.put(
                &rounded_box(Vec3::splat(2.0), 0.4, 2),
                SurfaceKind::BrickPlastic,
                [220, 180, 30],
                at(10.0, 2.0, z + 24.0),
            );
        }
    }
    let bulb = b.put(
        &sphere(0.8),
        SurfaceKind::LampBulb,
        [255, 170, 80],
        at(6.0, -500.0, 4.0),
    );
    b.commands.entity(bulb).insert(Flash);

    if !args.glow {
        b.commands.spawn((
            DirectionalLight {
                illuminance: 14_000.0,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::default().looking_to(Vec3::new(-0.42, -0.62, 0.46), Vec3::Y),
        ));
        // The bright window, off to the side.
        b.put(
            &slab(0.5, 40.0, 50.0),
            SurfaceKind::SkyBackdrop,
            [255; 3],
            at(-150.0, 45.0, 0.0),
        );
    }

    let fov = 50f32.to_radians();
    b.commands.spawn((
        GameCamera,
        Projection::Perspective(PerspectiveProjection {
            fov,
            near: 0.1,
            far: 2000.0,
            ..default()
        }),
        camera_transform(&args.view, 0.0),
    ));
}

fn sphere(radius: f32) -> MeshData {
    let profile: Vec<Vec2> = (0..=24)
        .map(|i| {
            let a = -PI / 2.0 + PI * i as f32 / 24.0;
            Vec2::new(a.cos() * radius, a.sin() * radius)
        })
        .collect();
    lathe(&profile, 48)
}

fn balls(b: &mut Builder) {
    let row = [
        (SurfaceKind::Chrome, [255, 255, 255]),
        (SurfaceKind::BodyPaint, [30, 70, 200]),
        (SurfaceKind::BrickPlastic, [235, 190, 20]),
        (SurfaceKind::Copper, [255, 255, 255]),
        (SurfaceKind::TireRubber, [255, 255, 255]),
    ];
    for (i, (kind, rgb)) in row.into_iter().enumerate() {
        b.put(
            &sphere(1.4),
            kind,
            rgb,
            Transform::from_xyz(-7.0 + 3.6 * i as f32, 1.4, -9.0),
        );
    }
}

/// A plain toy truck: painted boxes, chrome bumpers, a roll cage of thin bars, spoked wheels.
fn car(b: &mut Builder) {
    let root = b
        .commands
        .spawn((Car, Transform::default(), Visibility::default()))
        .id();
    let mut children = Vec::new();
    let mut add = |b: &mut Builder, mesh: &MeshData, kind, rgb, at| {
        children.push(b.put(mesh, kind, rgb, at));
    };
    let red = [200, 26, 20];
    let at = Transform::from_xyz;
    let block = |x: f32, y: f32, z: f32, r: f32| rounded_box(Vec3::new(x, y, z), r, 4);
    use SurfaceKind as K;
    add(
        b,
        &block(1.7, 0.55, 4.0, 0.2),
        K::BodyPaint,
        red,
        at(0.0, 1.45, 0.0),
    );
    add(
        b,
        &block(1.45, 0.6, 1.3, 0.25),
        K::BodyPaint,
        red,
        at(0.0, 2.5, -0.6),
    );
    add(
        b,
        &block(1.5, 0.35, 1.0, 0.1),
        K::WindowTint,
        [255; 3],
        at(0.0, 2.55, -0.6),
    );
    add(
        b,
        &block(1.8, 0.22, 0.18, 0.15),
        K::Chrome,
        [255; 3],
        at(0.0, 1.1, -4.15),
    );
    add(
        b,
        &block(1.8, 0.22, 0.18, 0.15),
        K::Chrome,
        [255; 3],
        at(0.0, 1.1, 4.15),
    );
    for side in [-1.0, 1.0] {
        add(
            b,
            &sphere(0.28),
            K::HeadlightLens,
            [255; 3],
            at(side * 1.2, 1.55, -3.95),
        );
        add(
            b,
            &sphere(0.2),
            K::TaillightLens,
            [255; 3],
            at(side * 1.3, 1.55, 3.98),
        );
    }
    // The roll cage over the bed.
    let bar = |length: f32| lathe(&[Vec2::new(0.07, 0.0), Vec2::new(0.07, length)], 10);
    for x in [-1.3, 1.3] {
        for z in [1.0, 3.4] {
            add(b, &bar(1.7), K::Chrome, [255; 3], at(x, 1.9, z));
        }
        add(
            b,
            &bar(2.4),
            K::Chrome,
            [255; 3],
            at(x, 3.6, 1.0).with_rotation(Quat::from_rotation_x(PI / 2.0)),
        );
    }
    for z in [1.0, 3.4] {
        add(
            b,
            &bar(2.6),
            K::Chrome,
            [255; 3],
            at(1.3, 3.6, z).with_rotation(Quat::from_rotation_z(PI / 2.0)),
        );
    }
    for (x, z) in [(-1.75, -2.5), (1.75, -2.5), (-1.75, 2.5), (1.75, 2.5)] {
        let tyre = lathe(
            &[
                Vec2::new(0.7, -0.4),
                Vec2::new(1.05, -0.4),
                Vec2::new(1.1, -0.3),
                Vec2::new(1.1, 0.3),
                Vec2::new(1.05, 0.4),
                Vec2::new(0.7, 0.4),
                Vec2::new(0.7, -0.4),
            ],
            40,
        )
        .transformed(Transform::from_rotation(Quat::from_rotation_z(PI / 2.0)));
        let wheel = b.put(&tyre, K::TireRubber, [255; 3], at(x, 1.1, z));
        b.commands.entity(wheel).insert(Wheel);
        for spoke in 0..5 {
            let angle = spoke as f32 / 5.0 * TAU;
            let rotation = Quat::from_rotation_x(angle);
            let part = b.put(
                &block(0.3, 0.09, 0.36, 0.04),
                K::Chrome,
                [255; 3],
                Transform::from_translation(rotation * Vec3::Z * 0.36).with_rotation(rotation),
            );
            b.commands.entity(wheel).add_child(part);
        }
        children.push(wheel);
    }
    b.commands.entity(root).add_children(&children);
}

/// Dark lines between planks, small print and fine grain.
fn floor_pattern(uv: Vec2) -> Vec3 {
    let plank = (uv.y * 4.0).floor();
    let along = uv.x + plank * 0.37;
    let shade = 0.75 + 0.25 * hash(Vec2::new(plank, along.floor()));
    let gap = (uv.y * 4.0).fract() < 0.03 || (along.fract() < 0.006);
    let grain = 0.9 + 0.1 * (uv.y * 700.0 + (uv.x * 40.0).sin() * 3.0).sin();
    let mut color = Vec3::new(0.44, 0.22, 0.10) * shade * grain;
    // Blocks that look like lines of small text.
    let cell = (uv * Vec2::new(96.0, 48.0)).floor();
    let inside = uv.x.fract() > 0.55 && uv.y.fract() > 0.3 && uv.y.fract() < 0.45;
    if inside && hash(cell) > 0.45 && (uv.y * 48.0).fract() > 0.3 {
        color = Vec3::splat(0.85);
    }
    if gap { color * 0.15 } else { color }
}

/// Thin stripes and small dots.
fn wall_pattern(uv: Vec2) -> Vec3 {
    let stripe = (uv.x * 24.0).fract() < 0.12;
    let dot = ((uv * 12.0).fract() - 0.5).length() < 0.14;
    if dot {
        Vec3::new(0.75, 0.25, 0.16)
    } else if stripe {
        Vec3::new(0.16, 0.24, 0.36)
    } else {
        Vec3::new(0.52, 0.62, 0.68)
    }
}

fn hash(p: Vec2) -> f32 {
    ((p.dot(Vec2::new(127.1, 311.7))).sin() * 43_758.547)
        .fract()
        .abs()
}

/// A tiling texture with all its smaller versions, averaged in linear light.
fn test_texture(pattern: fn(Vec2) -> Vec3) -> Image {
    let mut level: Vec<Vec3> = (0..TEXTURE * TEXTURE)
        .map(|i| pattern(Vec2::new((i % TEXTURE) as f32, (i / TEXTURE) as f32) / TEXTURE as f32))
        .collect();
    let mut size = TEXTURE as usize;
    let mut data = Vec::new();
    let mut levels = 0;
    loop {
        for c in &level {
            let srgb = Srgba::from(LinearRgba::rgb(c.x, c.y, c.z)).to_u8_array();
            data.extend_from_slice(&srgb);
        }
        levels += 1;
        if size == 1 {
            break;
        }
        let half = size / 2;
        level = (0..half * half)
            .map(|i| {
                let (x, y) = (i % half * 2, i / half * 2);
                let pick = |dx: usize, dy: usize| level[(y + dy) * size + x + dx];
                (pick(0, 0) + pick(1, 0) + pick(0, 1) + pick(1, 1)) * 0.25
            })
            .collect();
        size = half;
    }
    let extent = Extent3d {
        width: TEXTURE,
        height: TEXTURE,
        depth_or_array_layers: 1,
    };
    let mut image = Image::new_uninit(
        extent,
        TextureDimension::D2,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.texture_descriptor.mip_level_count = levels;
    image.data = Some(data);
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    image
}
