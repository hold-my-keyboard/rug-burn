//! What is in the air: the window the sun shines through, dusty corners, lamps.

use crate::camera::{GameCamera, LightingMode};
use crate::lens::Studio;
use crate::settings::{RenderSettings, RtMode};
use bevy::math::{Affine3A, Vec4Swizzles};
use bevy::pbr::ExtractedPointLight;
use bevy::prelude::*;
use bevy::render::Extract;
use bevy::render::render_resource::ShaderType;
use bevy::render::sync_world::RenderEntity;
use room_solari::prelude::SkyPortal;
use std::cmp::Ordering;

/// Dusty air in a box around the entity, along the entity's axes: light cones show in it. For
/// places like the space under the bed. The rest of the room has a density of 1.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
#[require(Transform)]
pub struct DustVolume {
    /// Half the edge lengths of the box in world units. The dust fades out towards its sides.
    pub half_size: Vec3,
    /// How much dust is in the middle, compared with the air of the room: 4 is dusty, 10 a cloud.
    pub density: f32,
}

/// Where the light of a lamp shows in the air from, if that is not where it comes from: the glass
/// of a headlight whose light stands higher, so that it reaches the floor. In the space of the
/// lamp. Goes onto a [`SpotLight`] or [`PointLight`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct HazeFrom(pub Vec3);

/// Share of a lamp's light that shows in the air, all of it without this. A blast next to the camera
/// would light up the dust of the whole room, and for some pictures nothing else could be seen. Goes
/// onto a [`SpotLight`] or [`PointLight`], and with it to the render world.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct HazeShare(pub f32);

/// The place of a [`HazeFrom`] in the world. In the render world, next to the light.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct HazePoint(Vec3);

/// Most boxes and lamps the shader looks at.
pub(crate) const MAX_VOLUMES: usize = 8;
pub(crate) const MAX_LAMPS: usize = 24;

/// Tangent of the angle between the middle and the rim of the sun.
const SUN_RADIUS: f32 = 0.0047;
/// A lamp whose light in the air would be fainter than this (sunlit white is about 2.5) is left
/// out.
const FAINTEST_LAMP: f32 = 0.0015;

/// The sun outside the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sun {
    /// Where the light travels to.
    direction: Vec3,
    /// Colour times lux.
    illuminance: Vec3,
}

/// Everything in the scene that matters for light in the air.
#[derive(Resource, Clone, Debug, Default)]
pub(crate) struct ExtractedAir {
    pub enabled: bool,
    sun: Option<Sun>,
    portals: Vec<(GlobalTransform, Vec2)>,
    volumes: Vec<(GlobalTransform, DustVolume)>,
}

/// A dust box for the shader: world to box space (the box is -1 to 1), and its density.
#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub(crate) struct AirVolume {
    /// Rows of the world to box matrix.
    pub row_x: Vec4,
    pub row_y: Vec4,
    pub row_z: Vec4,
    /// Extra density, and how many box units the fade at each side is wide.
    pub density: Vec4,
}

/// A lamp for the shader. A point light has a cone wider than a ball.
#[derive(Clone, Copy, Debug, Default, PartialEq, ShaderType)]
pub(crate) struct AirLamp {
    pub position: Vec3,
    pub range: f32,
    /// Colour times candela.
    pub candela: Vec3,
    pub radius: f32,
    pub direction: Vec3,
    /// Cosine of the outer angle, -1 for point lights.
    pub cos_outer: f32,
    /// Scale and offset of the soft edge of the cone.
    pub edge: Vec2,
    pub padding: Vec2,
}

/// The oblique light space of a sun and its window: `(u, v, s, 1) = light_from_world * p`, where
/// the ray to the sun through p crosses the window at (u, v), both -1 to 1, and s is the way the
/// light travelled from there. Everything the sun can reach lies in the box -1..1, -1..1, 0...
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SunSpace {
    pub light_from_world: Mat4,
    /// Middle of the window and its two half axes.
    pub origin: Vec3,
    pub right: Vec3,
    pub up: Vec3,
    pub direction: Vec3,
    pub illuminance: Vec3,
    /// How far (u, v) moves for a ray to the rim of the sun, per unit of `s`, for two directions
    /// at right angles.
    pub penumbra: Vec4,
}

impl SunSpace {
    fn new(sun: Sun, portal: &GlobalTransform, half_size: Vec2) -> Option<Self> {
        let window = portal.affine();
        let into_room = -window.matrix3.z_axis;
        let direction = sun.direction.normalize_or_zero();
        // The sun has to shine into the room, and not along the wall.
        let facing = Vec3::from(into_room).normalize_or_zero().dot(direction);
        if facing < 0.05 || half_size.min_element() <= 0.0 {
            return None;
        }
        let right = Vec3::from(window.matrix3.x_axis) * half_size.x;
        let up = Vec3::from(window.matrix3.y_axis) * half_size.y;
        let origin = Vec3::from(window.translation);
        let world_from_light =
            Affine3A::from_cols(right.into(), up.into(), direction.into(), origin.into());
        if world_from_light.matrix3.determinant().abs() < 1.0e-6 {
            return None;
        }
        let light_from_world = world_from_light.inverse();
        let (a, b) = direction.any_orthonormal_pair();
        // Moving the sun by `a` moves the crossing point against it.
        let shift = |axis: Vec3| -light_from_world.transform_vector3(axis).truncate() * SUN_RADIUS;
        Some(Self {
            light_from_world: light_from_world.into(),
            origin,
            right,
            up,
            direction,
            illuminance: sun.illuminance,
            penumbra: shift(a).extend(0.0).extend(0.0)
                + Vec4::new(0.0, 0.0, shift(b).x, shift(b).y),
        })
    }
}

impl ExtractedAir {
    /// The light space of the window nearest to the eye.
    pub fn sun_space(&self, eye: Vec3) -> Option<SunSpace> {
        let sun = self.sun?;
        self.portals
            .iter()
            .filter_map(|(at, half_size)| SunSpace::new(sun, at, *half_size))
            .min_by(|a, b| {
                let distance = |s: &SunSpace| s.origin.distance_squared(eye);
                distance(a).total_cmp(&distance(b))
            })
    }

    /// The dust boxes nearest to the eye.
    pub fn volumes(&self, eye: Vec3) -> Vec<AirVolume> {
        let mut boxes: Vec<_> = self.volumes.iter().collect();
        boxes.sort_by(|a, b| {
            let distance = |v: &(GlobalTransform, DustVolume)| {
                v.0.translation().distance(eye) - v.1.half_size.length()
            };
            distance(a).total_cmp(&distance(b))
        });
        boxes
            .iter()
            .filter_map(|(at, dust)| AirVolume::new(at, dust))
            .take(MAX_VOLUMES)
            .collect()
    }

    /// Density of the dust at a point, 1 in the middle of the room.
    fn density(&self, at: Vec3) -> f32 {
        let boxes = self.volumes.iter().filter(|(place, dust)| {
            let local = place.affine().inverse().transform_point3(at);
            (local.abs() - dust.half_size).max_element() < 0.0
        });
        1.0 + boxes.map(|(_, dust)| dust.density.max(0.0)).sum::<f32>()
    }
}

impl AirVolume {
    /// World units over which the dust fades out at the sides of a box.
    const FADE: f32 = 14.0;

    fn new(at: &GlobalTransform, dust: &DustVolume) -> Option<Self> {
        let half = dust.half_size;
        if half.min_element() <= 0.0 || dust.density.is_nan() || dust.density <= 0.0 {
            return None;
        }
        let scaled = at.affine() * Affine3A::from_scale(half);
        if scaled.matrix3.determinant().abs() < 1.0e-6 {
            return None;
        }
        let rows = Mat4::from(scaled.inverse()).transpose();
        let fade = (Vec3::splat(Self::FADE) / half).min(Vec3::ONE);
        Some(Self {
            row_x: rows.x_axis,
            row_y: rows.y_axis,
            row_z: rows.z_axis,
            density: Vec4::new(dust.density, fade.x, fade.y, fade.z),
        })
    }
}

impl AirLamp {
    /// `haze` is where the light shows in the air from, if not from the lamp itself. Cone, shadows
    /// and brightness in the air all begin there. `share` is the part of its light that shows.
    fn new(
        light: &ExtractedPointLight,
        haze: Option<&HazePoint>,
        share: Option<&HazeShare>,
    ) -> Self {
        let (cos_outer, edge) = match light.spot_light_angles {
            Some((inner, outer)) => {
                let (inner, outer) = (inner.min(outer).cos(), outer.cos());
                let scale = 1.0 / (inner - outer).max(1.0e-3);
                (outer.max(0.02), Vec2::new(scale, -outer * scale))
            }
            None => (-1.0, Vec2::new(0.0, 1.0)),
        };
        Self {
            position: haze.map_or(light.transform.translation(), |from| from.0),
            range: light.range,
            candela: light.color.to_vec4().xyz() * light.intensity * share.map_or(1.0, |s| s.0),
            radius: light.radius,
            direction: light.transform.forward().into(),
            cos_outer,
            edge,
            padding: Vec2::ZERO,
        }
    }

    /// Roughly how bright the air around the lamp looks from the eye.
    fn glow(&self, air: &ExtractedAir, eye: Vec3, exposure: f32) -> f32 {
        let toward = if self.cos_outer > 0.0 {
            self.direction * 12.0
        } else {
            Vec3::ZERO
        };
        let middle = self.position + toward;
        // Light seen at a grazing distance of a few units, fading with the way to the lamp.
        let near = 60.0 / middle.distance(eye).max(60.0);
        self.candela.max_element() * exposure * air.density(middle) * near * super::view::SCATTERING
    }
}

/// The lamps that matter most for this eye, and only those that can be seen in the air at all.
pub(crate) fn pick_lamps<'a>(
    lights: impl Iterator<
        Item = (
            &'a ExtractedPointLight,
            Option<&'a HazePoint>,
            Option<&'a HazeShare>,
        ),
    >,
    air: &ExtractedAir,
    eye: Vec3,
    exposure: f32,
) -> Vec<AirLamp> {
    let mut lamps: Vec<(f32, AirLamp)> = lights
        .map(|(light, haze, share)| AirLamp::new(light, haze, share))
        .map(|lamp| (lamp.glow(air, eye, exposure), lamp))
        .filter(|(glow, _)| *glow > FAINTEST_LAMP)
        .collect();
    lamps.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(Ordering::Equal));
    lamps.truncate(MAX_LAMPS);
    lamps.into_iter().map(|(_, lamp)| lamp).collect()
}

/// Marks the game camera in the render world.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct AirCamera {
    /// Shadows come from rays, not from shadow maps.
    pub traced: bool,
    /// Share of the usual light in the air, see [`Studio`].
    pub haze: f32,
}

/// Copies the sun, the windows and the dust to the renderer.
pub(crate) fn extract_air(
    mut commands: Commands,
    mut air: ResMut<ExtractedAir>,
    cameras: Extract<Query<(RenderEntity, &LightingMode, Option<&Studio>), With<GameCamera>>>,
    settings: Extract<Option<Res<RenderSettings>>>,
    suns: Extract<Query<(&DirectionalLight, &GlobalTransform, &InheritedVisibility)>>,
    portals: Extract<Query<(&SkyPortal, &GlobalTransform, Option<&InheritedVisibility>)>>,
    volumes: Extract<Query<(&DustVolume, &GlobalTransform)>>,
    haze: Extract<Query<(RenderEntity, &HazeFrom, &GlobalTransform)>>,
    shares: Extract<Query<(RenderEntity, &HazeShare)>>,
) {
    air.enabled = settings.as_ref().is_some_and(|s| s.volumetrics);
    for (camera, mode, studio) in &cameras {
        commands.entity(camera).insert(AirCamera {
            traced: mode.0 != RtMode::Off,
            haze: studio.map_or(1.0, |s| s.haze.max(0.0)),
        });
    }
    for (lamp, from, at) in &haze {
        if let Ok(mut lamp) = commands.get_entity(lamp) {
            lamp.insert(HazePoint(at.transform_point(from.0)));
        }
    }
    for (lamp, share) in &shares {
        if let Ok(mut lamp) = commands.get_entity(lamp) {
            lamp.insert(*share);
        }
    }
    air.sun = suns
        .iter()
        .filter(|(sun, _, visible)| visible.get() && sun.illuminance > 0.0)
        .max_by(|a, b| a.0.illuminance.total_cmp(&b.0.illuminance))
        .map(|(sun, at, _)| Sun {
            direction: at.forward().into(),
            illuminance: sun.color.to_linear().to_vec3() * sun.illuminance,
        });
    air.portals.clear();
    let open = portals
        .iter()
        .filter(|(_, _, visible)| visible.is_none_or(|v| v.get()));
    air.portals
        .extend(open.map(|(portal, at, _)| (*at, portal.half_size)));
    air.volumes.clear();
    air.volumes
        .extend(volumes.iter().map(|(dust, at)| (*at, *dust)));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SUN: Sun = Sun {
        direction: Vec3::new(-0.42, -0.62, 0.66),
        illuminance: Vec3::splat(14_000.0),
    };

    /// The window of the bedroom: north wall, looking south into the room.
    fn window() -> GlobalTransform {
        Transform::from_xyz(96.0, 158.0, -216.0)
            .looking_to(Vec3::Z, Vec3::Y)
            .into()
    }

    #[test]
    fn a_point_in_the_sun_maps_to_where_its_light_came_in() {
        let half = Vec2::new(62.0, 60.0);
        let space = SunSpace::new(SUN, &window(), half).expect("the sun shines in");
        let through = window().transform_point(Vec3::new(20.0, -30.0, 0.0));
        let travelled = 150.0;
        let point = through + SUN.direction.normalize() * travelled;
        let light = space.light_from_world.transform_point3(point);
        assert!((light.x - 20.0 / half.x).abs() < 1.0e-3, "{light}");
        assert!((light.y + 30.0 / half.y).abs() < 1.0e-3, "{light}");
        assert!((light.z - travelled).abs() < 1.0e-2, "{light}");
        // And back again.
        let back =
            space.origin + space.right * light.x + space.up * light.y + space.direction * light.z;
        assert!(back.distance(point) < 1.0e-2);
    }

    #[test]
    fn the_sun_behind_the_house_makes_no_beams() {
        let away = Sun {
            direction: Vec3::new(0.1, -0.6, -0.7),
            ..SUN
        };
        assert_eq!(SunSpace::new(away, &window(), Vec2::splat(60.0)), None);
        assert_eq!(SunSpace::new(SUN, &window(), Vec2::ZERO), None);
    }

    /// A headlight that stands 1.5 above its glass and looks along -z, slightly down.
    fn headlight() -> ExtractedPointLight {
        ExtractedPointLight {
            color: LinearRgba::WHITE,
            intensity: 4.0e5,
            range: 90.0,
            radius: 0.12,
            transform: Transform::from_xyz(3.0, 2.5, -4.0)
                .looking_to(Vec3::new(0.0, -0.1, -1.0), Vec3::Y)
                .into(),
            shadow_maps_enabled: true,
            contact_shadows_enabled: false,
            shadow_depth_bias: 0.0,
            shadow_normal_bias: 0.0,
            shadow_map_near_z: 0.1,
            spot_light_angles: Some((0.1, 0.3)),
            volumetric: false,
            soft_shadows_enabled: false,
            affects_lightmapped_mesh_diffuse: true,
        }
    }

    #[test]
    fn the_haze_of_a_headlight_begins_at_its_glass() {
        let light = headlight();
        let glass = HazePoint(Vec3::new(3.0, 1.0, -4.0));
        let air = ExtractedAir::default();
        let eye = Vec3::new(0.0, 8.0, 14.0);
        let lamp = (&light, Some(&glass), None);
        let lamps = pick_lamps([lamp].into_iter(), &air, eye, 1.0e-3);
        assert_eq!(lamps.len(), 1);
        assert_eq!(lamps[0].position, glass.0);
        // It still shines where the light itself shines.
        let plain = AirLamp::new(&light, None, None);
        assert_eq!(plain.position, Vec3::new(3.0, 2.5, -4.0));
        assert_eq!(plain.direction, lamps[0].direction);
        assert_eq!(plain.candela, lamps[0].candela);
    }

    #[test]
    fn a_flash_shows_less_in_the_air_than_on_things() {
        let light = headlight();
        let plain = AirLamp::new(&light, None, None);
        let thin = AirLamp::new(&light, None, Some(&HazeShare(0.25)));
        assert_eq!(thin.candela, plain.candela * 0.25);
        assert_eq!(thin.range, plain.range);
    }

    #[test]
    fn dust_is_only_counted_inside_its_box() {
        let air = ExtractedAir {
            volumes: vec![(
                GlobalTransform::from_xyz(-183.0, 13.0, 10.0),
                DustVolume {
                    half_size: Vec3::new(55.0, 13.0, 106.0),
                    density: 6.0,
                },
            )],
            ..default()
        };
        assert_eq!(air.density(Vec3::new(-180.0, 5.0, 0.0)), 7.0);
        assert_eq!(air.density(Vec3::new(0.0, 5.0, 0.0)), 1.0);
        let boxes = air.volumes(Vec3::ZERO);
        assert_eq!(boxes.len(), 1);
        let edge = Vec4::new(-128.0, 13.0, 10.0, 1.0);
        assert!((boxes[0].row_x.dot(edge) - 1.0).abs() < 1.0e-3);
    }
}
