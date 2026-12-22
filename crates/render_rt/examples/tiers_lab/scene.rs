//! A small bedroom with one of everything the lighting modes must get right: sun through blinds, a
//! dark place lit by headlights only, a lamp, chrome, paint, plastic, cloth, and a car that moves.

use crate::Args;
use crate::run::Progress;
use asset_gen::prelude::*;
use bevy::prelude::*;
use render_rt::prelude::*;
use room_solari::prelude::SkyPortal;

/// Half size of the room, floor at 0.
const ROOM: Vec3 = Vec3::new(120.0, 55.0, 100.0);
/// The bed: a slab over a dark space.
const BED: (Vec3, Vec3) = (Vec3::new(-118.0, 24.0, -40.0), Vec3::new(-48.0, 44.0, 90.0));

/// Real lumens to Bevy lumens in a world of centimetres (`docs/RENDERING.md`).
const LUMENS: f32 = 10_000.0;

#[derive(Component)]
struct Driver;

/// Position and target of the camera spots.
const VIEWS: [(Vec3, Vec3); 5] = [
    (Vec3::new(34.0, 5.5, 44.0), Vec3::new(8.0, 2.0, 0.0)),
    (Vec3::new(-52.0, 6.0, 78.0), Vec3::new(-86.0, 3.0, 20.0)),
    (Vec3::new(105.0, 60.0, 92.0), Vec3::new(-20.0, 10.0, -10.0)),
    (Vec3::new(18.0, 4.2, 20.0), Vec3::new(9.0, 2.2, 6.0)),
    (Vec3::new(40.0, 9.0, -30.0), Vec3::new(92.0, 14.0, -70.0)),
];

struct Builder<'a, 'w, 's, 's2> {
    commands: Commands<'w, 's>,
    meshes: &'a mut Assets<Mesh>,
    surfaces: Surfaces<'s2>,
}

impl Builder<'_, '_, '_, '_> {
    fn add(&mut self, data: &MeshData, surface: impl Into<Surface>, at: Transform) -> Entity {
        let surface = surface.into();
        let handle = self.surfaces.get(surface);
        let (meshes, radius) = lod_meshes(self.meshes, data, surface.kind, 4);
        self.commands
            .spawn((visual_lods(meshes, radius, &handle), at))
            .id()
    }

    fn board(&mut self, min: Vec3, max: Vec3, surface: impl Into<Surface>) {
        let half = (max - min) / 2.0;
        let mesh = rounded_box(half, 0.2f32.min(half.min_element() * 0.4), 2);
        self.add(
            &mesh,
            surface,
            Transform::from_translation((min + max) / 2.0),
        );
    }

    fn ball(&mut self, radius: f32, surface: impl Into<Surface>, at: Vec3) {
        let profile: Vec<Vec2> = (0..=32)
            .map(|i| {
                let angle = (i as f32 / 32.0 - 0.5) * std::f32::consts::PI;
                Vec2::new((angle.cos() * radius).max(0.001), angle.sin() * radius)
            })
            .collect();
        self.add(
            &lathe(&profile, 64),
            surface,
            Transform::from_translation(at),
        );
    }

    /// A stand-in for a car: body, cabin, wheels, headlights that really shine.
    fn car(&mut self, color: [u8; 3], at: Transform, lights: bool) -> Entity {
        let car = self.commands.spawn((at, Visibility::default())).id();
        let mut parts = vec![
            self.add(
                &rounded_box(Vec3::new(1.9, 0.62, 4.1), 0.35, 8),
                Surface::tinted(SurfaceKind::BodyPaint, color),
                Transform::from_xyz(0.0, 1.35, 0.0),
            ),
            self.add(
                &rounded_box(Vec3::new(1.5, 0.6, 1.9), 0.4, 8),
                SurfaceKind::WindowTint,
                Transform::from_xyz(0.0, 2.25, 0.4),
            ),
            self.add(
                &rounded_box(Vec3::new(1.8, 0.16, 0.18), 0.08, 4),
                SurfaceKind::Chrome,
                Transform::from_xyz(0.0, 1.0, -4.2),
            ),
        ];
        let tyre = lathe(
            &[
                Vec2::new(0.02, -0.4),
                Vec2::new(0.75, -0.4),
                Vec2::new(0.9, -0.28),
                Vec2::new(0.9, 0.28),
                Vec2::new(0.75, 0.4),
                Vec2::new(0.02, 0.4),
            ],
            40,
        );
        for (x, z) in [(-1.8, -2.6), (1.8, -2.6), (-1.8, 2.6), (1.8, 2.6)] {
            parts.push(
                self.add(
                    &tyre,
                    SurfaceKind::TireRubber,
                    Transform::from_xyz(x, 0.9, z)
                        .with_rotation(Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)),
                ),
            );
        }
        for x in [-1.2, 1.2] {
            parts.push(self.add(
                &rounded_box(Vec3::new(0.3, 0.2, 0.08), 0.07, 3),
                SurfaceKind::HeadlightLens,
                Transform::from_xyz(x, 1.5, -4.1),
            ));
            if lights {
                parts.push(
                    self.commands
                        .spawn((
                            SpotLight {
                                color: Color::srgb(1.0, 0.95, 0.86),
                                intensity: 40.0 * LUMENS,
                                range: 90.0,
                                radius: 0.12,
                                inner_angle: 0.22,
                                outer_angle: 0.52,
                                ..default()
                            },
                            Transform::from_xyz(x, 1.5, -4.3)
                                .looking_to(Vec3::new(x * 0.02, -0.09, -1.0), Vec3::Y),
                        ))
                        .id(),
                );
            }
        }
        self.commands.entity(car).add_children(&parts);
        car
    }
}

fn build(
    commands: Commands,
    args: Res<Args>,
    mut meshes: ResMut<Assets<Mesh>>,
    surfaces: Surfaces,
) {
    let mut b = Builder {
        commands,
        meshes: &mut meshes,
        surfaces,
    };
    use SurfaceKind as K;
    let (x, h, z) = (ROOM.x, ROOM.y * 2.0, ROOM.z);
    let v = Vec3::new;
    b.board(v(-x, -8.0, -z), v(x, 0.0, z), K::Floorboards);
    b.board(v(-x, h, -z), v(x, h + 8.0, z), K::CeilingPlaster);
    b.board(v(-x - 8.0, 0.0, -z), v(-x, h, z), K::WallPaint);
    b.board(v(x, 0.0, -z), v(x + 8.0, h, z), K::WallPaint);
    b.board(v(-x, 0.0, z), v(x, h, z + 8.0), K::WallPaint);
    // North wall with a window from (0, 40) to (70, 95), blinds inside, sky outside.
    let north = |x0: f32, y0: f32, x1: f32, y1: f32| (v(x0, y0, -z - 8.0), v(x1, y1, -z));
    for (lo, hi) in [
        north(-x, 0.0, 0.0, h),
        north(70.0, 0.0, x, h),
        north(0.0, 0.0, 70.0, 40.0),
        north(0.0, 95.0, 70.0, h),
    ] {
        b.board(lo, hi, K::Wallpaper);
    }
    let slat = rounded_box(v(34.8, 0.12, 2.2), 0.1, 2);
    for i in 0..11 {
        b.add(
            &slat,
            K::BlindSlat,
            Transform::from_xyz(35.0, 42.5 + i as f32 * 5.0, -z - 3.0)
                .with_rotation(Quat::from_rotation_x(0.35)),
        );
    }
    b.board(
        v(-60.0, -20.0, -z - 40.0),
        v(140.0, 160.0, -z - 38.0),
        K::SkyBackdrop,
    );
    b.commands.spawn((
        SkyPortal {
            half_size: Vec2::new(35.0, 27.5),
            ..default()
        },
        Transform::from_xyz(35.0, 67.5, -z - 8.0).looking_to(Vec3::Z, Vec3::Y),
    ));

    b.board(v(-34.0, 0.0, -30.0), v(56.0, 1.2, 64.0), K::ShagRug);
    b.board(BED.0, BED.1, K::Quilt);
    for (px, pz) in [
        (-116.0, -38.0),
        (-54.0, -38.0),
        (-116.0, 84.0),
        (-54.0, 84.0),
    ] {
        b.board(v(px, 0.0, pz), v(px + 6.0, 50.0, pz + 6.0), K::WalnutDark);
    }
    // A side table with a lamp in the corner.
    b.board(v(80.0, 22.0, -92.0), v(116.0, 24.5, -52.0), K::OakVarnish);
    for (px, pz) in [(81.0, -91.0), (112.0, -91.0), (81.0, -56.0), (112.0, -56.0)] {
        b.board(v(px, 0.0, pz), v(px + 3.0, 22.0, pz + 3.0), K::OakVarnish);
    }
    let bulb = v(98.0, 38.0, -72.0);
    b.ball(1.6, K::LampBulb, bulb);
    b.commands.spawn((
        PointLight {
            color: Color::srgb(1.0, 0.78, 0.52),
            intensity: 700.0 * LUMENS,
            range: 220.0,
            radius: 1.6,
            ..default()
        },
        Transform::from_translation(bulb),
    ));
    b.board(v(96.0, 24.5, -74.0), v(100.0, 26.0, -70.0), K::Brass);

    // Things on the rug, and one of each material in a row.
    b.car(
        [190, 24, 22],
        Transform::from_xyz(8.0, 1.2, 4.0).with_rotation(Quat::from_rotation_y(0.7)),
        false,
    );
    b.car(
        [32, 74, 150],
        Transform::from_xyz(-86.0, 0.0, 40.0).with_rotation(Quat::from_rotation_y(0.25)),
        true,
    );
    let moving = b.car([238, 178, 34], Transform::from_xyz(30.0, 1.2, 20.0), true);
    b.commands.entity(moving).insert(Driver);
    b.ball(2.0, K::Chrome, v(15.0, 3.2, 8.0));
    b.ball(
        1.6,
        Surface::tinted(K::ColorPlastic, [30, 120, 220]),
        v(12.0, 2.8, 12.5),
    );
    b.ball(
        1.4,
        Surface::tinted(K::BodyPaint, [20, 140, 60]),
        v(3.0, 2.6, 12.0),
    );
    b.board(
        v(-8.0, 1.2, 0.0),
        v(-3.0, 6.2, 5.0),
        Surface::tinted(K::PaintedWood, [226, 74, 58]),
    );
    b.board(
        v(-9.0, 1.2, 7.0),
        v(-4.0, 6.2, 12.0),
        Surface::tinted(K::PaintedWood, [70, 160, 210]),
    );
    b.board(
        v(-80.0, 0.0, 4.0),
        v(-70.0, 3.0, 18.0),
        Surface::tinted(K::BookCover, [150, 40, 44]),
    );
    b.ball(1.8, K::DustFluff, v(-90.0, 1.6, 16.0));
    b.ball(1.5, K::Chrome, v(-78.0, 4.4, 10.0));

    b.commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.94, 0.84),
            illuminance: 14_000.0,
            ..default()
        },
        Transform::default().looking_to(Vec3::new(-0.30, -0.52, 0.80), Vec3::Y),
    ));
    b.commands
        .insert_resource(bevy::light::GlobalAmbientLight::NONE);
    let (eye, target) = VIEWS[args.view.min(VIEWS.len() - 1)];
    b.commands.spawn((
        GameCamera,
        Projection::Perspective(PerspectiveProjection {
            fov: 50f32.to_radians(),
            near: 0.1,
            far: 2000.0,
            ..default()
        }),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
    ));
    if args.lods {
        // The same car every 12 units: levels of detail in one picture.
        for i in 0..8 {
            b.car(
                [200, 200, 40],
                Transform::from_xyz(28.0 - i as f32 * 14.0, 0.0, 34.0 - i as f32 * 12.0),
                false,
            );
        }
    }
}

/// One car drives in circles so motion, trails and moving lights can be judged. It never stops, or
/// the baked light would take it for a part of the room, and it is at the same place in every run.
fn drive(time: Res<Time>, progress: Res<Progress>, mut cars: Query<&mut Transform, With<Driver>>) {
    for mut car in &mut cars {
        let angle = if progress.frame == 0 {
            time.elapsed_secs()
        } else {
            progress.frame as f32 / 60.0 * 0.9
        };
        let place = Vec3::new(24.0 + 14.0 * angle.cos(), 1.2, 24.0 + 14.0 * angle.sin());
        let ahead = Vec3::new(-angle.sin(), 0.0, angle.cos());
        *car = Transform::from_translation(place).looking_to(ahead, Vec3::Y);
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, build).add_systems(Update, drive);
}
