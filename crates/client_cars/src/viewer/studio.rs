//! The photo studio around whatever the viewer shows. It copies our reference render, a path-traced
//! picture of the same cars: floor boards, three tall windows, one overhead light, a rim light and a low
//! sun. So a picture of the game can lie next to the reference and every difference is the game's.

use asset_gen::prelude::*;
use bevy::camera::visibility::RenderLayers;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use client_base::cli::Args;
use render_rt::prelude::*;

/// Slow rotation, so that a person sees every side and reflections run over the paint.
#[derive(Component)]
pub struct Turntable;

/// Radians per second.
const TURN: f32 = 0.35;
/// Vertical field of view: long, like a product photo.
const VIEW_ANGLE: f32 = 27.5;

/// Nits that are plain white in the reference. The exposure of our camera makes them white too.
const WHITE: f32 = 931.0;
/// From where the camera of the reference looks at the cars, as an angle around the vertical axis. All
/// lights are placed for that view and turn with ours.
const REFERENCE_VIEW: f32 = -2.989;
/// The reference shows things this large. Lights move back for larger ones.
const REFERENCE_SIZE: f32 = 32.0;

/// Width and length of a floor board, the gap to the next one, and the angle at which they lie.
const BOARD: Vec2 = Vec2::new(8.5, 78.0);
const GAP: f32 = 0.05;
const BOARDS_TURNED: f32 = 0.488;
/// How far the floor goes on in every direction.
const FLOOR: f32 = 200.0;
/// Boards of the same tree are never the same brown.
const BOARD_TINTS: [[u8; 3]; 3] = [[255, 255, 255], [238, 230, 222], [220, 208, 198]];

/// A glowing sheet that lights the scene and is seen in reflections, but not by the camera.
struct SoftBox {
    at: Vec3,
    turn: Quat,
    size: Vec2,
    color: [u8; 3],
    /// See [`Glow`].
    glow: f32,
}

const WINDOW: Vec2 = Vec2::new(13.0, 22.0);
const DAYLIGHT: [u8; 3] = [228, 231, 235];
const SOFT_BOXES: [SoftBox; 5] = [
    SoftBox {
        at: Vec3::new(-34.0, 24.0, 11.0),
        turn: Quat::from_xyzw(-0.22627, -0.58457, -0.17417, 0.75944),
        size: WINDOW,
        color: DAYLIGHT,
        glow: 2.2,
    },
    SoftBox {
        at: Vec3::new(-34.0, 24.0, -4.0),
        turn: Quat::from_xyzw(-0.18615, -0.73326, -0.22188, 0.61519),
        size: WINDOW,
        color: DAYLIGHT,
        glow: 2.2,
    },
    SoftBox {
        at: Vec3::new(-34.0, 24.0, -19.0),
        turn: Quat::from_xyzw(-0.12575, -0.84375, -0.22547, 0.47058),
        size: WINDOW,
        color: DAYLIGHT,
        glow: 2.2,
    },
    // Overhead, for the shine on hoods, roofs and the floor.
    SoftBox {
        at: Vec3::new(4.0, 34.0, 8.0),
        turn: Quat::from_xyzw(-0.59727, 0.29196, 0.2474, 0.70485),
        size: Vec2::new(46.0, 12.0),
        color: [249, 246, 240],
        glow: 1.0,
    },
    // Rim light from behind: separates the far side from the dark background.
    SoftBox {
        at: Vec3::new(30.0, 14.0, 34.0),
        turn: Quat::from_xyzw(-0.12693, 0.37905, 0.05258, 0.91512),
        size: Vec2::new(26.0, 10.0),
        color: [211, 221, 233],
        glow: 2.2,
    },
];
/// Light of a [`SurfaceKind::ColorGlow`] in nits.
const GLOW_NITS: f32 = 4_000.0;
/// Rays see the soft boxes, the camera does not look at this layer.
const UNSEEN: usize = 5;

const SUN: Vec3 = Vec3::new(0.671, -0.5547, 0.4921);
const SUN_COLOR: LinearRgba = LinearRgba::rgb(1.0, 0.86, 0.68);
const SUN_LUX: f32 = 3.2 * WHITE;

/// The even light from everywhere else, and the same colour for the wall behind the scene.
const AROUND: LinearRgba = LinearRgba::rgb(0.3, 0.34, 0.4);
const AROUND_NITS: f32 = 0.22 * WHITE;
const BACKDROP: ([u8; 3], f32) = ([121, 129, 138], 0.08);

/// The lens of the reference at the distance it was focused at.
const BLUR: f32 = 0.284;
const BLUR_AT: f32 = 18.1;

/// Builds the room around a subject.
#[derive(SystemParam)]
pub struct Studio<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub args: Res<'w, Args>,
    settings: Res<'w, RenderSettings>,
    pub meshes: ResMut<'w, Assets<Mesh>>,
    images: ResMut<'w, Assets<Image>>,
    pub surfaces: Surfaces<'w>,
    camera: Query<
        'w,
        's,
        (
            Entity,
            &'static mut Transform,
            &'static mut LensFocus,
            &'static mut Projection,
        ),
        With<GameCamera>,
    >,
}

impl Studio<'_, '_> {
    /// Sets floor, lights and camera for a subject inside the box from `lo` to `hi`. The camera looks
    /// at its middle from the direction `from`.
    pub fn set(&mut self, lo: Vec3, hi: Vec3, from: Vec3) {
        let center = (lo + hi) / 2.0;
        let turned = Quat::from_rotation_y(from.x.atan2(from.z) - REFERENCE_VIEW);
        self.build(Transform {
            translation: Vec3::new(center.x, lo.y, center.z),
            rotation: turned,
            scale: Vec3::splat(((hi - lo).length() / REFERENCE_SIZE).max(1.0)),
        });
        self.look(lo, hi, from);
    }

    /// Floor, lights and background around the place `room`, for a camera that is set by hand.
    pub fn build(&mut self, room: Transform) {
        self.boards(room);
        self.lights(room);
        self.surroundings(room);
    }

    fn boards(&mut self, room: Transform) {
        let reach = FLOOR * room.scale.x;
        let rows = (reach / BOARD.x).ceil() as i32;
        let columns = (reach / BOARD.y).ceil() as i32;
        let half = Vec3::new(BOARD.x - GAP, 1.6, BOARD.y - GAP) / 2.0;
        let plank = rounded_box(half, 0.06, 2);
        let mut floors: [MeshData; BOARD_TINTS.len()] = default();
        for row in -rows..=rows {
            for column in -columns..=columns {
                let pick = (row * 7 + column * 13).rem_euclid(97);
                let mut board = plank.clone();
                // Every board is cut from another place of the tree.
                let from = Vec2::new(pick as f32 * 5.3, pick as f32 * 17.9);
                for uv in &mut board.uvs {
                    *uv += from;
                }
                let along = (row * 5).rem_euclid(8) as f32 / 8.0 + column as f32;
                let at = Vec3::new(row as f32 * BOARD.x, -half.y, along * BOARD.y);
                floors[pick as usize % BOARD_TINTS.len()]
                    .append(&board, Transform::from_translation(at));
            }
        }
        let laid = Transform::from_translation(room.translation)
            .with_rotation(room.rotation * Quat::from_rotation_y(BOARDS_TURNED));
        for (floor, tint) in floors.iter().zip(BOARD_TINTS) {
            let surface = Surface::tinted(SurfaceKind::Floorboards, tint);
            let handle = self.surfaces.get(surface);
            let mesh = self.meshes.add(floor.mesh(surface.kind));
            self.commands.spawn((visual(mesh, &handle), laid));
        }
    }

    fn lights(&mut self, room: Transform) {
        // Glowing sheets only light the room when light is traced; otherwise lamps stand in for them.
        let traced = !matches!(self.settings.rt, RtMode::Off | RtMode::Hybrid);
        for SoftBox {
            at,
            turn,
            size,
            color,
            glow,
        } in SOFT_BOXES
        {
            let place = room * Transform::from_translation(at).with_rotation(turn);
            if traced {
                let paper = Surface::tinted(SurfaceKind::ColorGlow, color);
                let handle = self.surfaces.get(paper);
                let sheet = self.meshes.add(sheet(size).mesh(paper.kind));
                self.commands.spawn((
                    visual(sheet, &handle),
                    Glow(glow),
                    RenderLayers::layer(UNSEEN),
                    place,
                ));
            } else {
                let solid_angle = size.x * size.y / at.length_squared();
                self.commands.spawn((
                    DirectionalLight {
                        color: Color::srgb_u8(color[0], color[1], color[2]),
                        illuminance: GLOW_NITS * glow * solid_angle,
                        ..default()
                    },
                    place,
                ));
            }
        }
        self.commands.spawn((
            DirectionalLight {
                color: SUN_COLOR.into(),
                illuminance: SUN_LUX,
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::default().looking_to(room.rotation * SUN, Vec3::Y),
        ));
    }

    fn surroundings(&mut self, room: Transform) {
        let around = EnvironmentMapLight::solid_color(&mut self.images, AROUND);
        for (camera, ..) in &self.camera {
            let light = around.clone().with_intensity(AROUND_NITS);
            self.commands.entity(camera).insert(light);
        }
        // Only for the camera: rays that leave the scene find the light from around.
        let (color, glow) = BACKDROP;
        let paper = Surface::tinted(SurfaceKind::ColorGlow, color);
        let handle = self.surfaces.get(paper);
        let reach = FLOOR * room.scale.x;
        let mut walls = MeshData::default();
        for side in 0..4 {
            let turn = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2 * side as f32);
            let wall = Transform::from_translation(turn * Vec3::NEG_Z * reach)
                .with_rotation(turn * Quat::from_rotation_y(std::f32::consts::PI));
            walls.append(&sheet(Vec2::splat(reach * 2.0)), wall);
        }
        let mesh = self.meshes.add(walls.mesh(paper.kind));
        self.commands.spawn((
            Mesh3d(mesh),
            MeshMaterial3d(handle.toy.clone()),
            Glow(glow),
            Transform::from_translation(room.translation),
        ));
    }

    /// Points the camera, unless the command line has done that, and focuses its lens on `target`.
    /// Nothing nearer to the focus than `sharp` gets blurred.
    pub fn aim(&mut self, eye: Transform, view_angle: f32, target: Vec3, sharp: f32) {
        let Ok((_, mut place, mut lens, mut projection)) = self.camera.single_mut() else {
            return;
        };
        if self.args.camera.is_none() {
            *place = eye;
            if let Projection::Perspective(view) = &mut *projection {
                view.fov = view_angle;
            }
        }
        let focus = (target - place.translation).dot(*place.forward()).max(0.5);
        *lens = LensFocus {
            distance: focus,
            range: sharp,
            strength: (BLUR * BLUR_AT / focus).min(1.0),
            tilt: 0.0,
        };
    }

    /// Fills the picture with the box.
    fn look(&mut self, lo: Vec3, hi: Vec3, from: Vec3) {
        let aspect = self.args.output_size().as_vec2();
        let aspect = aspect.x / aspect.y;
        let tall = VIEW_ANGLE.to_radians();
        let center = (lo + hi) / 2.0;
        let facing = Transform::default().looking_to(-from, Vec3::Y).rotation;
        let (right, up, back) = (facing * Vec3::X, facing * Vec3::Y, facing * Vec3::Z);
        // Far enough away that every corner is inside the picture.
        let tangent = (tall / 2.0).tan() * 0.86;
        let distance = (0..8)
            .map(|corner| {
                let pick = |bit: u32, a: f32, b: f32| if corner & bit == 0 { a } else { b };
                let point = Vec3::new(
                    pick(1, lo.x, hi.x),
                    pick(2, lo.y, hi.y),
                    pick(4, lo.z, hi.z),
                ) - center;
                let wide = point.dot(right).abs() / (tangent * aspect);
                let high = point.dot(up).abs() / tangent;
                wide.max(high) + point.dot(back)
            })
            .fold(0.0, f32::max);
        let eye = Transform::from_translation(center + back * distance).with_rotation(facing);
        self.aim(eye, tall, center, (hi - lo).length() / 2.0);
    }
}

/// A rectangle that faces -Z, as lamps do.
fn sheet(size: Vec2) -> MeshData {
    let mut sheet = MeshData::default();
    let (x, y) = (size.x / 2.0, size.y / 2.0);
    sheet.quad(
        [(x, -y), (-x, -y), (-x, y), (x, y)].map(|(x, y)| Vec3::new(x, y, 0.0)),
        [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y].map(|uv| uv * size),
    );
    sheet
}

pub fn turn(time: Res<Time>, args: Res<Args>, mut tables: Query<&mut Transform, With<Turntable>>) {
    // Two pictures of the same thing have to be the same picture.
    if args.scripted() {
        return;
    }
    for mut table in &mut tables {
        table.rotate_y(time.delta_secs() * TURN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_lights_shine_on_the_subject() {
        for light in SOFT_BOXES {
            let forward = light.turn * Vec3::NEG_Z;
            let miss = light.at.cross(forward).length();
            assert!(light.turn.is_normalized() && forward.y < 0.0);
            assert!(miss < 8.0, "a light at {} misses by {miss}", light.at);
        }
        let normal = sheet(Vec2::ONE).normals[0];
        assert!(
            normal.distance(Vec3::NEG_Z) < 1e-5,
            "sheets shine backwards"
        );
    }
}
