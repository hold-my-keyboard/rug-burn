//! The geometry and lights of the test scenes.

use super::Args;
use bevy::asset::RenderAssetUsages;
use bevy::mesh::Mesh;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d, SkyPortal};
use std::f32::consts::PI;

/// Direction the sunlight travels, the same as the bedroom's.
const SUN_DIRECTION: Vec3 = Vec3::new(-0.42, -0.62, 0.66);
const SUN_LUX: f32 = 14_000.0;
const WALL: f32 = 10.0;

/// Eye, target and field of view in degrees.
pub fn camera(args: &Args) -> (Vec3, Vec3, f32) {
    if let Some(text) = &args.camera {
        let mut parts = text.split(':');
        let vector = |s: &str| {
            let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
            <[f32; 3]>::try_from(v).ok().map(Vec3::from)
        };
        if let (Some(eye), Some(target)) =
            (parts.next().and_then(vector), parts.next().and_then(vector))
        {
            let fov = parts.next().and_then(|f| f.parse().ok()).unwrap_or(50.0);
            return (eye, target, fov);
        }
    }
    match args.scene.as_str() {
        "cavern" => (
            Vec3::new(-150.0, 12.0, 80.0),
            Vec3::new(-190.0, 6.0, 0.0),
            60.0,
        ),
        _ => (
            Vec3::new(140.0, 62.0, 150.0),
            Vec3::new(-20.0, 8.0, -30.0),
            58.0,
        ),
    }
}

struct Builder<'a> {
    commands: Commands<'a, 'a>,
    meshes: &'a mut Assets<Mesh>,
    materials: &'a mut Assets<StandardMaterial>,
    images: &'a mut Assets<Image>,
    raster: bool,
}

impl Builder<'_> {
    fn spawn(&mut self, mesh: Mesh, material: StandardMaterial, transform: Transform) -> Entity {
        let mesh = self.meshes.add(mesh);
        let material = self.materials.add(material);
        let mut entity = self.commands.spawn((
            RaytracingMesh3d(mesh.clone()),
            MeshMaterial3d(material),
            transform,
        ));
        if self.raster {
            entity.insert(Mesh3d(mesh));
        }
        entity.id()
    }

    fn block(&mut self, min: Vec3, max: Vec3, material: StandardMaterial) {
        let size = max - min;
        let mesh = Cuboid::new(size.x, size.y, size.z)
            .mesh()
            .build()
            .with_generated_tangents()
            .expect("primitive meshes have normals and UVs");
        self.spawn(
            mesh,
            material,
            Transform::from_translation((min + max) / 2.0),
        );
    }

    fn ball(&mut self, center: Vec3, radius: f32, material: StandardMaterial) -> Entity {
        let mesh = Sphere::new(radius)
            .mesh()
            .uv(64, 32)
            .with_generated_tangents()
            .expect("primitive meshes have normals and UVs");
        self.spawn(mesh, material, Transform::from_translation(center))
    }
}

fn matte(color: Color, roughness: f32) -> StandardMaterial {
    StandardMaterial {
        base_color: color,
        perceptual_roughness: roughness,
        reflectance: 0.5,
        ..default()
    }
}

fn emissive(nits: Vec3) -> StandardMaterial {
    StandardMaterial {
        base_color: Color::BLACK,
        emissive: LinearRgba::rgb(nits.x, nits.y, nits.z),
        ..default()
    }
}

pub fn build(
    commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    args: Res<Args>,
) {
    let mut b = Builder {
        commands,
        meshes: &mut meshes,
        materials: &mut materials,
        images: &mut images,
        raster: !args.reference(),
    };
    match args.scene.as_str() {
        "cavern" => cavern(&mut b),
        "lamps" => lamps(&mut b, args.lamps),
        _ => room(&mut b),
    }
}

/// Floor, walls and ceiling of the bedroom, with the window in the north wall.
fn shell(b: &mut Builder) {
    let (lo, hi) = (
        Vec3::new(-240.0, 0.0, -210.0),
        Vec3::new(240.0, 250.0, 210.0),
    );
    let floor = matte(Color::srgb(0.45, 0.30, 0.18), 0.55);
    let wall = matte(Color::srgb(0.80, 0.78, 0.72), 0.9);
    let red = matte(Color::srgb(0.65, 0.12, 0.10), 0.9);
    let green = matte(Color::srgb(0.12, 0.45, 0.15), 0.9);
    b.block(
        lo - Vec3::Y * WALL - Vec3::new(WALL, 0.0, WALL),
        Vec3::new(hi.x + WALL, 0.0, hi.z + WALL),
        floor,
    );
    b.block(
        Vec3::new(lo.x, hi.y, lo.z - WALL),
        Vec3::new(hi.x + WALL, hi.y + WALL, hi.z + WALL),
        wall.clone(),
    );
    b.block(
        Vec3::new(lo.x - WALL, 0.0, lo.z - WALL),
        Vec3::new(lo.x, hi.y + WALL, hi.z + WALL),
        red,
    );
    b.block(
        Vec3::new(hi.x, 0.0, lo.z - WALL),
        Vec3::new(hi.x + WALL, hi.y + WALL, hi.z + WALL),
        green,
    );
    b.block(
        Vec3::new(lo.x, 0.0, hi.z),
        Vec3::new(hi.x, hi.y, hi.z + WALL),
        wall.clone(),
    );
    // North wall around the window: x 34..158, y 98..218.
    let (wx0, wx1, wy0, wy1) = (34.0, 158.0, 98.0, 218.0);
    let north = |x0, y0, x1, y1| (Vec3::new(x0, y0, lo.z - WALL), Vec3::new(x1, y1, lo.z));
    for (min, max) in [
        north(lo.x, 0.0, wx0, hi.y),
        north(wx1, 0.0, hi.x, hi.y),
        north(wx0, 0.0, wx1, wy0),
        north(wx0, wy1, wx1, hi.y),
    ] {
        b.block(min, max, wall.clone());
    }
    b.commands.spawn((
        SkyPortal {
            half_size: Vec2::new(wx1 - wx0, wy1 - wy0) / 2.0,
            ..default()
        },
        // At the outer face of the wall, so the reveal is in front of it.
        Transform::from_xyz((wx0 + wx1) / 2.0, (wy0 + wy1) / 2.0, lo.z - WALL)
            .looking_to(Vec3::Z, Vec3::Y),
    ));
    b.commands.spawn((
        DirectionalLight {
            illuminance: SUN_LUX,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(SUN_DIRECTION, Vec3::Y),
    ));
}

fn balls(b: &mut Builder) {
    let r = 7.0;
    b.ball(
        Vec3::new(-50.0, r, -40.0),
        r,
        StandardMaterial {
            base_color: Color::srgb(0.95, 0.95, 0.97),
            metallic: 1.0,
            perceptual_roughness: 0.04,
            ..default()
        },
    );
    b.ball(
        Vec3::new(-25.0, r, -40.0),
        r,
        StandardMaterial {
            base_color: Color::srgb(0.75, 0.06, 0.04),
            metallic: 0.8,
            perceptual_roughness: 0.3,
            clearcoat: 1.0,
            clearcoat_perceptual_roughness: 0.04,
            ..default()
        },
    );
    b.ball(
        Vec3::new(0.0, r, -40.0),
        r,
        StandardMaterial {
            base_color: Color::srgb(0.9, 0.9, 0.88),
            perceptual_roughness: 0.45,
            ..default()
        },
    );
    b.ball(
        Vec3::new(25.0, r, -40.0),
        r,
        StandardMaterial {
            base_color: Color::srgb(0.9, 0.6, 0.1),
            metallic: 1.0,
            perceptual_roughness: 0.25,
            ..default()
        },
    );
    b.ball(
        Vec3::new(50.0, r, -40.0),
        r,
        StandardMaterial {
            base_color: Color::srgb(0.1, 0.25, 0.8),
            perceptual_roughness: 0.15,
            ..default()
        },
    );
}

/// A see-through case with something inside, like the cabin of a car or a storage bin. `share` of the
/// light goes straight through its panes.
fn glass_case(b: &mut Builder, min: Vec3, max: Vec3, tint: Color, roughness: f32, share: f32) {
    const PANE: f32 = 0.04;
    // The G-buffer gets the class of glass (4) in the bits Bevy writes the coat roughness to, and the
    // share in those of the occlusion.
    let occlusion = Image::new_fill(
        Extent3d::default(),
        TextureDimension::D2,
        &[(share * 255.0).round() as u8; 4],
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    let seen = StandardMaterial {
        base_color: tint,
        perceptual_roughness: roughness,
        clearcoat_perceptual_roughness: 4.0 / 30.0,
        occlusion_texture: Some(b.images.add(occlusion)),
        ..default()
    };
    let traced = b.materials.add(StandardMaterial {
        specular_transmission: share,
        occlusion_texture: None,
        ..seen.clone()
    });
    // Four walls and a roof.
    for (axis, far_side) in [(0, false), (0, true), (2, false), (2, true), (1, true)] {
        let (mut lo, mut hi) = (min, max);
        if far_side {
            lo[axis] = hi[axis] - PANE;
        } else {
            hi[axis] = lo[axis] + PANE;
        }
        let size = hi - lo;
        let pane = Cuboid::new(size.x, size.y, size.z)
            .mesh()
            .build()
            .with_generated_tangents()
            .expect("primitive meshes have normals and UVs");
        let at = Transform::from_translation((lo + hi) / 2.0);
        let entity = b.spawn(pane, seen.clone(), at);
        b.commands
            .entity(entity)
            .insert(RaytracingMaterial3d(traced.clone()));
    }
    let middle = (min + max) / 2.0;
    b.ball(
        Vec3::new(middle.x - 4.0, min.y + 3.0, middle.z),
        3.0,
        matte(Color::srgb(0.9, 0.35, 0.05), 0.5),
    );
    b.block(
        Vec3::new(middle.x + 1.0, min.y, middle.z - 2.0),
        Vec3::new(middle.x + 6.0, min.y + 7.0, middle.z + 2.0),
        matte(Color::srgb(0.1, 0.5, 0.45), 0.8),
    );
}

const BULB_RADIUS: f32 = 1.5;

/// A small lamp: a visible bulb and the light it gives, `candela` to all sides.
fn lamp(b: &mut Builder, at: Vec3, tint: Vec3, candela: f32) {
    b.ball(
        at,
        BULB_RADIUS,
        emissive(tint * candela / (PI * BULB_RADIUS * BULB_RADIUS)),
    );
    b.commands.spawn((
        PointLight {
            color: Color::linear_rgb(tint.x, tint.y, tint.z),
            intensity: candela * 4.0 * PI,
            range: 250.0,
            radius: BULB_RADIUS,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::from_translation(at),
    ));
}

fn room(b: &mut Builder) {
    shell(b);
    balls(b);
    // A rug and a block to give the floor some structure.
    b.block(
        Vec3::new(-110.0, 0.0, -90.0),
        Vec3::new(120.0, 1.2, 100.0),
        matte(Color::srgb(0.25, 0.30, 0.55), 0.95),
    );
    b.block(
        Vec3::new(70.0, 0.0, 20.0),
        Vec3::new(100.0, 30.0, 50.0),
        matte(Color::srgb(0.7, 0.55, 0.35), 0.5),
    );
    glass_case(
        b,
        Vec3::new(-6.0, 1.2, -22.0),
        Vec3::new(14.0, 12.0, -10.0),
        Color::srgb(0.75, 0.85, 0.80),
        0.05,
        0.95,
    );
    // Milky plastic.
    glass_case(
        b,
        Vec3::new(-30.0, 1.2, -24.0),
        Vec3::new(-12.0, 11.0, -12.0),
        Color::srgb(0.80, 0.88, 0.95),
        0.4,
        0.4,
    );
    // A desk lamp of 800 lumens and a small coloured lamp.
    lamp(
        b,
        Vec3::new(120.0, 45.0, -170.0),
        Vec3::new(1.0, 0.62, 0.30),
        6.4e5,
    );
    lamp(
        b,
        Vec3::new(-60.0, 14.0, 40.0),
        Vec3::new(0.3, 0.5, 1.0),
        1.0e5,
    );
}

/// A low space under a slab, lit by headlights and a nightlight only.
fn cavern(b: &mut Builder) {
    let dark = matte(Color::srgb(0.30, 0.22, 0.16), 0.7);
    let (lo, hi) = (
        Vec3::new(-240.0, 0.0, -120.0),
        Vec3::new(-100.0, 26.0, 120.0),
    );
    b.block(
        Vec3::new(lo.x - WALL, -WALL, lo.z - WALL),
        Vec3::new(hi.x + 120.0, 0.0, hi.z + WALL),
        dark.clone(),
    );
    b.block(
        Vec3::new(lo.x - WALL, hi.y, lo.z - WALL),
        Vec3::new(hi.x, hi.y + 2.0, hi.z + WALL),
        dark.clone(),
    );
    b.block(
        Vec3::new(lo.x - WALL, 0.0, lo.z - WALL),
        Vec3::new(lo.x, hi.y, hi.z + WALL),
        dark.clone(),
    );
    b.block(
        Vec3::new(lo.x, 0.0, lo.z - WALL),
        Vec3::new(hi.x, hi.y, lo.z),
        dark.clone(),
    );
    b.block(
        Vec3::new(lo.x, 0.0, hi.z),
        Vec3::new(hi.x, hi.y, hi.z + WALL),
        dark,
    );
    b.commands.spawn((
        DirectionalLight {
            illuminance: SUN_LUX,
            shadow_maps_enabled: false,
            ..default()
        },
        Transform::default().looking_to(SUN_DIRECTION, Vec3::Y),
    ));
    // Two toy cars, nose to nose, with headlights.
    for (x, facing) in [(-190.0, 1.0), (-150.0, -1.0)] {
        b.block(
            Vec3::new(x - 3.0, 0.4, -6.0),
            Vec3::new(x + 3.0, 3.2, 6.0),
            StandardMaterial {
                base_color: Color::srgb(0.8, 0.1, 0.1),
                metallic: 0.8,
                perceptual_roughness: 0.3,
                clearcoat: 1.0,
                clearcoat_perceptual_roughness: 0.04,
                ..default()
            },
        );
        for z in [-4.0, 4.0] {
            let at = Vec3::new(x + facing * 3.2, 1.6, z);
            b.ball(at, 0.25, emissive(Vec3::new(1.0, 0.95, 0.8) * 6.0e4));
            b.commands.spawn((
                SpotLight {
                    color: Color::srgb(1.0, 0.95, 0.8),
                    intensity: 4.0e5,
                    range: 100.0,
                    radius: 0.2,
                    inner_angle: 0.3,
                    outer_angle: 0.6,
                    shadow_maps_enabled: false,
                    ..default()
                },
                Transform::from_translation(at).looking_to(Vec3::X * facing, Vec3::Y),
            ));
        }
    }
    lamp(
        b,
        Vec3::new(-170.0, 6.0, -90.0),
        Vec3::new(0.3, 0.5, 1.0),
        2.0e4,
    );
}

/// Many small lamps over a floor: how well the light selection copes.
fn lamps(b: &mut Builder, count: usize) {
    shell(b);
    balls(b);
    let mut seed = 0x9E37_79B9_u32;
    let mut next = || {
        seed = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
        let word = ((seed >> ((seed >> 28) + 4)) ^ seed).wrapping_mul(277_803_737);
        ((word >> 22) ^ word) as f32 / u32::MAX as f32
    };
    for _ in 0..count {
        let at = Vec3::new(
            -220.0 + 440.0 * next(),
            4.0 + 20.0 * next(),
            -190.0 + 380.0 * next(),
        );
        let tint = Vec3::new(0.4 + 0.6 * next(), 0.4 + 0.6 * next(), 0.4 + 0.6 * next());
        lamp(b, at, tint, 1.2e4);
    }
}
