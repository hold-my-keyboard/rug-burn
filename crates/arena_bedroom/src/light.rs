//! The light of the room: afternoon sun and sky through the window, and the lamps a kid forgot to
//! switch off. Brightness is real (lux, lumens, nits), only the sky is a little generous: a camera
//! that shows the floor of a real bedroom needs that too.

use crate::ArenaEntity;
use crate::plan::*;
use asset_gen::prelude::*;
use bevy::light::GlobalAmbientLight;
use bevy::prelude::*;
use render_rt::prelude::*;

/// Bevy's lumens for one real lumen, because one unit is one centimetre.
const LUMEN: f32 = 10_000.0;
const BULB: LinearRgba = LinearRgba::rgb(1.0, 0.62, 0.30);

/// `Z` of the daylight, just inside of the wall. The sun by itself throws the shadows of blinds and window
/// bars; the soft light of the sky counts from here, or most of its rays would end on the slats.
const OUTDOORS: f32 = WINDOW.max.z + 0.05;

/// The opening in the wall that lets sun and sky in.
pub fn daylight() -> (SkyPortal, Transform) {
    let portal = SkyPortal {
        half_size: WINDOW.size().xy() / 2.0,
        zenith: LinearRgba::rgb(8_200.0, 12_600.0, 21_500.0),
        horizon: LinearRgba::rgb(28_000.0, 27_500.0, 27_000.0),
        ground: LinearRgba::rgb(13_500.0, 12_000.0, 9_200.0),
    };
    let at = Transform::from_translation(WINDOW.center().with_z(OUTDOORS));
    (portal, at.looking_to(Vec3::Z, Vec3::Y))
}

pub fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut surfaces: Surfaces) {
    // Only for the modes without ray tracing.
    commands.insert_resource(GlobalAmbientLight {
        brightness: 60.0,
        ..default()
    });
    commands.spawn_scene_list(bsn_list! {
        @sun()
        --
        @window_light()
        --
        @desk_lamp()
        --
        @night_light()
    });

    // Fairy lights hang in bows along the bookshelf and over the headboard.
    let glow = surfaces.get(Surface::tinted(SurfaceKind::ColorGlow, [255, 186, 104]));
    let bead = meshes.add(lathe(&bead_profile(0.55), 12).mesh(SurfaceKind::ColorGlow));
    for (from, to, bows, beads) in [
        (
            Vec3::new(BOOKSHELF.min.x, 186.0, BOOKSHELF.max.z + 1.0),
            Vec3::new(BOOKSHELF.max.x, 186.0, BOOKSHELF.max.z + 1.0),
            3,
            7,
        ),
        (
            Vec3::new(ROOM.min.x + 1.5, 128.0, BED.min.z - 4.0),
            Vec3::new(ROOM.min.x + 1.5, 128.0, BED.max.z - 40.0),
            4,
            7,
        ),
    ] {
        for i in 0..=bows * beads {
            let t = i as f32 / (bows * beads) as f32;
            let sag = ((t * bows as f32).fract() * std::f32::consts::PI).sin() * 11.0;
            let at = from.lerp(to, t) - Vec3::Y * sag;
            commands
                .spawn_scene(fairy_light(at))
                .insert(visual(bead.clone(), &glow));
        }
    }

    // A colour strip behind the desk paints the wall.
    let strip = surfaces.get(Surface::tinted(SurfaceKind::ColorGlow, [255, 40, 150]));
    let half = Vec3::new(DESK.size().x / 2.0 - 6.0, 0.5, 0.5);
    let bar = rounded_box(half, 0.2, 2).mesh(SurfaceKind::ColorGlow);
    commands
        .spawn_scene(colour_strip())
        .insert(visual(meshes.add(bar), &strip));
}

/// The low afternoon sun.
fn sun() -> impl Scene {
    bsn! {
        Name("Sun")
        ArenaEntity
        DirectionalLight {
            illuminance: 8_000.0,
            color: {LinearRgba::rgb(1.0, 0.84, 0.64)},
            shadow_maps_enabled: false,
        }
        Transform::default().looking_to(SUN_DIRECTION, Vec3::Y)
    }
}

/// Sky and garden, as far as they shine through the window.
fn window_light() -> impl Scene {
    let (portal, at) = daylight();
    bsn! {
        Name("Daylight")
        ArenaEntity
        portal
        at
    }
}

fn desk_lamp() -> impl Scene {
    bsn! {
        Name("Desk lamp")
        ArenaEntity
        SpotLight {
            intensity: {LUMEN * 1_100.0},
            color: BULB,
            radius: 3.0,
            range: 400.0,
            inner_angle: 0.55,
            outer_angle: 1.05,
            shadow_maps_enabled: false,
        }
        Transform::from_translation(DESK_LAMP_BULB).looking_at(DESK_LAMP_TARGET, Vec3::Y)
    }
}

/// A small lamp that shines to all sides.
fn bulb(lumens: f32, color: LinearRgba, radius: f32, range: f32) -> impl Scene {
    bsn! {
        ArenaEntity
        PointLight {
            intensity: {LUMEN * lumens},
            color,
            radius,
            range,
            shadow_maps_enabled: false,
        }
    }
}

/// The night light that keeps the monsters under the bed away. Everything else there is dark.
fn night_light() -> impl Scene {
    bsn! {
        @bulb(14.0, LinearRgba::rgb(1.0, 0.42, 0.12), 1.6, 160.0)
        Name("Night light")
        Transform::from_translation(NIGHT_LIGHT + Vec3::new(4.6, 2.4, 0.0))
    }
}

fn fairy_light(at: Vec3) -> impl Scene {
    bsn! {
        @bulb(5.0, BULB, 0.55, 90.0)
        Name("Fairy light")
        Transform::from_translation(at)
    }
}

/// Lights the wall behind the desk. The light is its surface.
fn colour_strip() -> impl Scene {
    bsn! {
        Name("Colour strip")
        ArenaEntity
        Transform::from_xyz(DESK.center().x, DESK.max.y - 6.0, ROOM.min.z + 1.2)
    }
}

/// Half circle from pole to pole, for a small round bulb.
fn bead_profile(radius: f32) -> Vec<Vec2> {
    (0..=8)
        .map(|i| {
            let angle = std::f32::consts::PI * (i as f32 / 8.0 - 0.5);
            Vec2::new(angle.cos().max(0.0), angle.sin()) * radius
        })
        .collect()
}
