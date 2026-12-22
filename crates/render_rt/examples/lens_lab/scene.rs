//! The bedroom of the lab, with the measures of the real arena: the sun comes through a window
//! with blinds and falls on a rug, the bed has a dark space below, toys stand around.

use crate::Args;
use asset_gen::prelude::*;
use bevy::prelude::*;
use render_rt::prelude::*;
use room_solari::prelude::SkyPortal;

/// Lower and upper corner of the room.
const ROOM: (Vec3, Vec3) = (
    Vec3::new(-240.0, 0.0, -210.0),
    Vec3::new(240.0, 250.0, 210.0),
);
/// Lower and upper corner of the window in the north wall.
const WINDOW: (Vec2, Vec2) = (Vec2::new(34.0, 98.0), Vec2::new(158.0, 218.0));
const SUN: Vec3 = Vec3::new(-0.42, -0.62, 0.66);
/// Real lumens to Bevy lumens in a world of centimetres (`docs/RENDERING.md`).
const LUMENS: f32 = 10_000.0;

/// Where the player's car stands.
const HERO: Vec3 = Vec3::new(-14.0, 0.6, -34.0);
/// The car under the bed.
const LURKER: Vec3 = Vec3::new(-190.0, 0.0, 40.0);

/// Position, target and blur strength of the camera spots.
fn views() -> [(Vec3, Vec3, f32); 7] {
    let at = |x, y, z| HERO + Vec3::new(x, y, z);
    let v = Vec3::new;
    [
        // The chase camera behind the car, looking at the desk and the window.
        (at(-3.0, 7.9, 17.8), at(0.0, 3.7, 0.0), 0.6),
        // A photograph for the garage: close, low, strong.
        (at(-9.0, 3.0, -8.0), at(-0.5, 1.3, -1.0), 1.0),
        // The whole room with the beams.
        (v(-150.0, 60.0, 190.0), v(40.0, 60.0, -60.0), 0.6),
        // Under the bed, behind the car with the headlights.
        (v(-188.0, 7.0, 60.0), v(-190.0, 3.4, 40.0), 0.6),
        // From the desk down to the rug.
        (v(60.0, 86.0, -178.0), v(56.0, 77.0, -160.0), 0.6),
        // Into the sun.
        (at(-6.0, 5.0, 40.0), v(60.0, 50.0, -120.0), 0.6),
        // The small lights on the wall behind the car.
        (at(2.0, 4.4, -18.0), at(0.0, 2.4, 0.0), 1.0),
    ]
}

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
            &lathe(&profile, 48),
            surface,
            Transform::from_translation(at),
        );
    }

    /// A stand-in for a car: body, cabin, wheels, headlights that can really shine.
    fn car(&mut self, color: [u8; 3], at: Transform, lights: bool) {
        let car = self
            .commands
            .spawn((at, Visibility::default(), KeepSharp { radius: 4.2 }))
            .id();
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
                let beam = SpotLight {
                    color: Color::srgb(1.0, 0.95, 0.86),
                    intensity: 250.0 * LUMENS,
                    range: 140.0,
                    radius: 0.12,
                    inner_angle: 0.22,
                    outer_angle: 0.52,
                    ..default()
                };
                let aim = Transform::from_xyz(x, 1.5, -4.4)
                    .looking_to(Vec3::new(x * 0.02, -0.06, -1.0), Vec3::Y);
                parts.push(self.commands.spawn((beam, aim)).id());
            }
        }
        self.commands.entity(car).add_children(&parts);
    }

    fn room(&mut self) {
        use SurfaceKind as K;
        let (lo, hi) = ROOM;
        let (w0, w1) = WINDOW;
        let v = Vec3::new;
        self.board(v(lo.x, -8.0, lo.z), v(hi.x, 0.0, hi.z), K::Floorboards);
        self.board(
            v(lo.x, hi.y, lo.z),
            v(hi.x, hi.y + 8.0, hi.z),
            K::CeilingPlaster,
        );
        self.board(v(lo.x - 8.0, 0.0, lo.z), v(lo.x, hi.y, hi.z), K::WallPaint);
        self.board(v(hi.x, 0.0, lo.z), v(hi.x + 8.0, hi.y, hi.z), K::WallPaint);
        self.board(v(lo.x, 0.0, hi.z), v(hi.x, hi.y, hi.z + 8.0), K::WallPaint);
        let mut north = |x0: f32, y0: f32, x1: f32, y1: f32| {
            self.board(v(x0, y0, lo.z - 8.0), v(x1, y1, lo.z), K::Wallpaper);
        };
        north(lo.x, 0.0, w0.x, hi.y);
        north(w1.x, 0.0, hi.x, hi.y);
        north(w0.x, 0.0, w1.x, w0.y);
        north(w0.x, w1.y, w1.x, hi.y);
        // A wooden blind, slats half open, and a sky that does not stand in the sun's way.
        let slat = rounded_box(v((w1.x - w0.x) / 2.0 - 0.5, 0.15, 2.4), 0.12, 2);
        let count = ((w1.y - w0.y) / 4.6) as usize;
        for i in 0..count {
            let y = w0.y + 2.3 + i as f32 * 4.6;
            self.add(
                &slat,
                K::BlindSlat,
                Transform::from_xyz((w0.x + w1.x) / 2.0, y, lo.z - 4.0)
                    .with_rotation(Quat::from_rotation_x(0.30)),
            );
        }
        self.board(
            v(-200.0, -40.0, -420.0),
            v(400.0, 160.0, -416.0),
            K::SkyBackdrop,
        );
        let middle = (w0 + w1) / 2.0;
        self.commands.spawn((
            SkyPortal {
                half_size: (w1 - w0) / 2.0,
                ..default()
            },
            Transform::from_translation(middle.extend(lo.z - 8.0)).looking_to(Vec3::Z, Vec3::Y),
        ));
    }

    fn furniture(&mut self) {
        use SurfaceKind as K;
        let v = Vec3::new;
        self.board(v(-104.0, 0.0, -84.0), v(122.0, 0.6, 96.0), K::ShagRug);
        // The bed and the cavern below.
        self.board(v(-238.0, 26.0, -96.0), v(-128.0, 48.0, 116.0), K::Quilt);
        for (x, z) in [
            (-236.0, -94.0),
            (-136.0, -94.0),
            (-236.0, 108.0),
            (-136.0, 108.0),
        ] {
            self.board(v(x, 0.0, z), v(x + 7.0, 60.0, z + 7.0), K::WalnutDark);
        }
        self.board(
            v(-238.0, 48.0, 104.0),
            v(-128.0, 96.0, 110.0),
            K::WalnutDark,
        );
        self.commands.spawn((
            DustVolume {
                half_size: v(56.0, 14.0, 107.0),
                density: 7.0,
            },
            Transform::from_xyz(-183.0, 13.0, 10.0),
        ));
        // The desk below the window.
        self.board(v(24.0, 72.0, -208.0), v(164.0, 75.0, -146.0), K::OakVarnish);
        for (x, z) in [
            (26.0, -205.0),
            (156.0, -205.0),
            (26.0, -154.0),
            (156.0, -154.0),
        ] {
            self.board(v(x, 0.0, z), v(x + 5.0, 72.0, z + 5.0), K::OakVarnish);
        }
        for i in 0..7 {
            let x = -40.0 + i as f32 * 4.4;
            let height = 19.0 + ((i * 7) % 5) as f32 * 1.7;
            let tint = [[176, 52, 44], [44, 92, 140], [226, 178, 62], [66, 122, 80]][i % 4];
            self.board(
                v(x, 0.0, -120.0),
                v(x + 4.0, height, -104.0),
                Surface::tinted(K::BookCover, tint),
            );
        }
    }

    fn toys(&mut self) {
        use SurfaceKind as K;
        let v = Vec3::new;
        let yaw = Quat::from_rotation_y;
        let place = |x: f32, z: f32, y: f32, angle: f32| {
            Transform::from_xyz(x, y, z).with_rotation(yaw(angle))
        };
        self.car(
            [190, 24, 22],
            Transform::from_translation(HERO).with_rotation(yaw(-0.25)),
            false,
        );
        self.car([238, 178, 34], place(16.0, -72.0, 0.6, 2.4), false);
        self.car([40, 120, 60], place(-62.0, -66.0, 0.6, 1.0), false);
        self.car([222, 224, 226], place(58.0, -94.0, 0.0, -1.9), false);
        self.car([32, 74, 150], Transform::from_translation(LURKER), true);
        self.car([210, 90, 30], place(-160.0, -30.0, 0.0, 2.6), false);
        self.car([120, 60, 160], place(70.0, -160.0, 75.0, 0.9), false);
        self.ball(3.0, K::Chrome, HERO + v(13.0, 3.0, -13.0));
        self.ball(
            2.2,
            Surface::tinted(K::ColorPlastic, [30, 120, 220]),
            HERO + v(-15.0, 2.2, -10.0),
        );
        self.ball(1.8, K::DustFluff, v(-196.0, 1.6, 0.0));
        self.ball(1.4, K::DustFluff, v(-178.0, 1.2, 16.0));
        for (i, tint) in [[226, 74, 58], [70, 160, 210], [240, 196, 70]]
            .iter()
            .enumerate()
        {
            let x = -44.0 + i as f32 * 7.4;
            self.board(
                v(x, 0.6, -84.0),
                v(x + 5.0, 5.6, -79.0),
                Surface::tinted(K::PaintedWood, *tint),
            );
        }
        // A pencil that stands right in front of the lens in the close view.
        self.board(
            HERO + v(-7.0, 0.0, -5.4),
            HERO + v(-6.3, 8.4, -4.7),
            K::PencilPaint,
        );
        // A string of small lights: they show the shape of the blur.
        for i in 0..26 {
            let along = i as f32 / 25.0;
            let sag = 14.0 * (along * std::f32::consts::PI * 3.0).sin().abs();
            self.ball(
                0.55,
                K::LampBulb,
                v(-90.0 + along * 230.0, 74.0 - sag, 206.0),
            );
        }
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
    b.room();
    b.furniture();
    b.toys();
    b.commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.94, 0.84),
            illuminance: 14_000.0,
            shadow_maps_enabled: args.settings.rt == RtMode::Off,
            ..default()
        },
        Transform::default().looking_to(SUN, Vec3::Y),
    ));
    let (eye, target, strength) = views()[args.view.min(6)];
    let focus = LensFocus::default();
    b.commands.spawn((
        GameCamera,
        args.fx,
        LensFocus {
            distance: eye.distance(target),
            range: if strength < 1.0 { 9.0 } else { 2.0 },
            strength: args.strength.unwrap_or(strength),
            tilt: args
                .tilt
                .unwrap_or(if strength < 1.0 { focus.tilt } else { 0.0 }),
        },
        Projection::Perspective(PerspectiveProjection {
            fov: 50f32.to_radians(),
            near: 0.1,
            far: 2000.0,
            ..default()
        }),
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
    ));
}

/// Moves the camera sideways, to judge what crawls or trails.
fn pan(args: Res<Args>, time: Res<Time>, mut camera: Query<&mut Transform, With<GameCamera>>) {
    for mut eye in &mut camera {
        let step = eye.right() * args.pan * time.delta_secs();
        eye.translation += step;
    }
}

pub fn plugin(app: &mut App) {
    app.insert_resource(bevy::light::GlobalAmbientLight::NONE)
        .add_systems(Startup, build)
        .add_systems(Update, pan);
}
