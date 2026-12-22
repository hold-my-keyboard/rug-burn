//! The table of everything that is worth aiming a shadow ray at: lamps, glowing meshes, windows and
//! the sun. Built anew every frame, which for a few hundred lights is cheaper than keeping track.

use super::{assets::AssetState, instances::InstanceState};
use crate::scene::{
    SkyPortal,
    blas::BlasManager,
    extract::{ExtractedLamp, ExtractedRaytracingLights, ExtractedSun},
};
use bevy_color::{ColorToComponents, LinearRgba};
use bevy_math::{Affine3A, Vec3, Vec4, ops};
use bevy_render::{
    render_resource::{Buffer, BufferDescriptor, BufferUsages},
    renderer::{RenderDevice, RenderQueue},
};
use bevy_transform::components::GlobalTransform;
use bevy_utils::once;
use bytemuck::{Pod, Zeroable};
use tracing::{info_span, warn};

/// Suns the shaders look at. Keep in sync with `bindings.wesl`.
const MAX_SUNS: usize = 2;
/// Windows the shaders look at. Keep in sync with `bindings.wesl`.
const MAX_PORTALS: usize = 8;
/// Entries of the light list. When there are more lights, those that matter least at the camera are
/// left out.
pub const MAX_LIGHTS: usize = 1024;

/// Glowing meshes weaker than this (nits times the area they show) are not worth a shadow ray: at 10
/// units they light a surface with 1 lux. Rays that hit them still see them glow.
const MIN_GLOW: f32 = 100.0;

/// Most light, in lux, that one lamp without a cone may throw at the place of the camera: about as much
/// as the sun. A blast right in front of the lens would otherwise be a white picture and nothing else.
const MOST_AT_EYE: f32 = 12_000.0;
/// No lamp counts as closer to the camera than this many world units.
const CLOSEST_TO_EYE: f32 = 4.0;

/// How much of a glowing texture is assumed to be lit. Only used to judge how much the light matters.
const TEXTURE_GLOW: f32 = 0.3;

/// A lamp this much outside the box around a glowing mesh, relative to its size, still belongs to it.
const LENS_REACH: f32 = 1.3;

/// The low byte of the instance flags is the ray mask: these stop light on its way from a lamp.
pub const MASK_SHADOW: u32 = 1;
/// These can be seen by rays.
pub const MASK_VISIBLE: u32 = 2;
/// Glass: only sharp reflections show it.
pub const MASK_GLASS: u32 = 4;
/// The instance is in the light list, or is the backdrop behind a window.
const FLAG_LISTED_LIGHT: u32 = 0x100;
/// The instance is the glowing part of a lamp.
const FLAG_LAMP_LENS: u32 = 0x200;
/// The upper half of the flags is the radius of the light, in steps of 1 / `RADIUS_STEPS`.
const RADIUS_SHIFT: u32 = 16;
const RADIUS_STEPS: f32 = 128.0;

const KIND_LAMP: u32 = 0;
const KIND_MESH: u32 = 1;
const KIND_PORTAL: u32 = 2;

#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct GpuSun {
    direction: Vec3,
    angular_radius: f32,
    illuminance: Vec3,
    padding: f32,
}

#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct GpuPortal {
    center: Vec3,
    inverse_u: f32,
    half_u: Vec3,
    inverse_v: f32,
    half_v: Vec3,
    area: f32,
    normal: Vec3,
    padding: f32,
    zenith: Vec4,
    horizon: Vec4,
    ground: Vec4,
}

#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct GpuLight {
    position: Vec3,
    radius: f32,
    intensity: Vec3,
    kind: u32,
    direction: Vec3,
    inverse_range_squared: f32,
    spot_scale: f32,
    spot_offset: f32,
    /// The instance of a glowing mesh, the index of a window, or the radius of a lamp's lens.
    slot: u32,
    triangle_count: u32,
}

#[derive(Clone, Copy, Default, Pod, Zeroable)]
#[repr(C)]
struct GpuLightHeader {
    sun_count: u32,
    portal_count: u32,
    light_count: u32,
    padding: u32,
    suns: [GpuSun; MAX_SUNS],
    portals: [GpuPortal; MAX_PORTALS],
}

fn nits(color: LinearRgba) -> Vec3 {
    color.to_vec3().max(Vec3::ZERO)
}

fn brightness(light: Vec3) -> f32 {
    light.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

impl GpuSun {
    fn new(sun: &ExtractedSun) -> Self {
        Self {
            direction: sun.direction,
            angular_radius: sun.angular_radius.max(0.0),
            illuminance: sun.illuminance,
            padding: 0.0,
        }
    }
}

impl GpuPortal {
    /// `None` for a window without area.
    fn new(portal: &SkyPortal, transform: &GlobalTransform) -> Option<Self> {
        let affine = transform.affine();
        let half_u = Vec3::from(affine.matrix3.x_axis) * portal.half_size.x;
        let half_v = Vec3::from(affine.matrix3.y_axis) * portal.half_size.y;
        let area = half_u.cross(half_v).length() * 4.0;
        if !area.is_finite() || area < 1e-3 {
            return None;
        }
        Some(Self {
            center: transform.translation(),
            inverse_u: half_u.length_squared().recip(),
            half_u,
            inverse_v: half_v.length_squared().recip(),
            half_v,
            area,
            normal: transform.forward().into(),
            padding: 0.0,
            zenith: nits(portal.zenith).extend(0.0),
            horizon: nits(portal.horizon).extend(0.0),
            ground: nits(portal.ground).extend(0.0),
        })
    }

    /// Whether something at `center` stands outside, in front of the window.
    fn is_behind(&self, center: Vec3, radius: f32) -> bool {
        let to = center - self.center;
        let across = (to.dot(self.half_u) * self.inverse_u).abs();
        let up = (to.dot(self.half_v) * self.inverse_v).abs();
        // Up to one window size beside the opening, plus the size of the thing itself.
        to.dot(self.normal) < 0.0
            && across < 2.0 + radius * self.inverse_u.sqrt()
            && up < 2.0 + radius * self.inverse_v.sqrt()
    }
}

impl GpuLight {
    fn lamp(lamp: &ExtractedLamp) -> Self {
        let (direction, spot_scale, spot_offset) = match lamp.cone {
            Some((direction, inner, outer)) => {
                let (cos_inner, cos_outer) = (ops::cos(inner), ops::cos(outer));
                let scale = (cos_inner - cos_outer).max(1e-4).recip();
                (direction, scale, -cos_outer * scale)
            }
            None => (Vec3::NEG_Y, 0.0, 1.0),
        };
        Self {
            position: lamp.position,
            radius: lamp.radius.max(0.0),
            intensity: lamp.intensity,
            kind: KIND_LAMP,
            direction,
            inverse_range_squared: (lamp.range * lamp.range).recip(),
            spot_scale,
            spot_offset,
            slot: 0,
            triangle_count: 0,
        }
    }

    /// The same lamp, dimmed if it would blind the camera. Spots shine where they are aimed and stay
    /// as they are.
    fn not_blinding(mut self, eye: Vec3) -> Self {
        let distance = self.position.distance(eye).max(CLOSEST_TO_EYE);
        let arrives = brightness(self.intensity) / (distance * distance);
        if self.spot_scale == 0.0 && arrives > MOST_AT_EYE {
            self.intensity *= MOST_AT_EYE / arrives;
        }
        self
    }

    fn portal(index: usize, portal: &GpuPortal) -> Self {
        let sky = (portal.zenith + portal.horizon * 2.0 + portal.ground) / 4.0;
        Self {
            position: portal.center,
            radius: (portal.half_u + portal.half_v).length(),
            intensity: sky.truncate() * portal.area,
            kind: KIND_PORTAL,
            direction: portal.normal,
            slot: index as u32,
            spot_offset: 1.0,
            ..Default::default()
        }
    }

    /// How much light arrives at `eye`, to decide which lights to drop when there are too many.
    fn strength_at(&self, eye: Vec3) -> f32 {
        let distance = self.position.distance_squared(eye);
        brightness(self.intensity) / distance.max(self.radius * self.radius).max(1.0)
    }
}

/// What a glowing mesh is to the lighting.
enum Glow {
    /// What can be seen through a window. The window itself is the light.
    Backdrop,
    /// The visible part of a lamp, which sits inside or right behind it and must be able to shine
    /// out. The lamp gives the light.
    Lens { radius: f32 },
    /// A light of its own.
    Light { radius: f32 },
    /// Too weak to spend rays on. Those that happen to hit it see it.
    Faint,
}

impl Glow {
    /// Ray mask and light bits of the instance. `mask` is the ray mask of its material.
    fn flags(&self, mask: u32) -> u32 {
        let steps = |radius: f32| u32::from((radius * RADIUS_STEPS).ceil() as u16) << RADIUS_SHIFT;
        match self {
            Self::Backdrop => mask | FLAG_LISTED_LIGHT,
            Self::Light { radius } => mask | FLAG_LISTED_LIGHT | steps(*radius),
            Self::Lens { radius } => (mask & !MASK_SHADOW) | FLAG_LAMP_LENS | steps(*radius),
            Self::Faint => mask,
        }
    }
}

/// Tells the lamps inside a glowing mesh that they have a visible part. Whether there are any.
fn claim_lamps(
    lamps: &mut [GpuLight],
    shape: &MeshShape,
    transform: &Affine3A,
    radius: f32,
) -> bool {
    let to_local = transform.inverse();
    let mut found = false;
    for lamp in lamps {
        if shape.contains(&to_local, lamp.position, lamp.radius) {
            lamp.slot = radius.max(f32::from_bits(lamp.slot)).to_bits();
            found = true;
        }
    }
    found
}

/// The light table on the graphics card.
pub struct LightState {
    pub buffer: Buffer,
    list: Vec<GpuLight>,
}

impl LightState {
    pub fn new(render_device: &RenderDevice) -> Self {
        let size = size_of::<GpuLightHeader>() + MAX_LIGHTS * size_of::<GpuLight>();
        Self {
            buffer: render_device.create_buffer(&BufferDescriptor {
                label: Some("solari_lights"),
                size: size as u64,
                usage: BufferUsages::STORAGE | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            list: Vec::new(),
        }
    }

    /// Writes this frame's lights, and marks the instances that are lights themselves.
    pub fn update(
        &mut self,
        extracted: &ExtractedRaytracingLights,
        instances: &InstanceState,
        assets: &AssetState,
        blas_manager: &BlasManager,
        eye: Vec3,
        render_queue: &RenderQueue,
    ) {
        let _span = info_span!("update_lights").entered();

        let mut header = GpuLightHeader::default();
        let mut suns: Vec<&ExtractedSun> = extracted.suns.iter().collect();
        suns.sort_by(|a, b| brightness(b.illuminance).total_cmp(&brightness(a.illuminance)));
        for (slot, sun) in header.suns.iter_mut().zip(suns) {
            *slot = GpuSun::new(sun);
            header.sun_count += 1;
        }
        let portals = extracted
            .portals
            .iter()
            .filter_map(|(portal, transform)| GpuPortal::new(portal, transform));
        for (slot, portal) in header.portals.iter_mut().zip(portals) {
            *slot = portal;
            header.portal_count += 1;
        }
        let portals = &header.portals[..header.portal_count as usize];

        self.list.clear();
        self.list.extend(
            extracted
                .lamps
                .iter()
                .map(|lamp| GpuLight::lamp(lamp).not_blinding(eye)),
        );
        let lamp_count = self.list.len();
        self.list.extend(
            portals
                .iter()
                .enumerate()
                .map(|(index, portal)| GpuLight::portal(index, portal)),
        );

        for glowing in instances.glowing() {
            let (Some(material), Some(shape)) = (
                assets.emission(&glowing.material),
                blas_manager.shape(&glowing.mesh),
            ) else {
                continue;
            };
            let textured = if material.textured { TEXTURE_GLOW } else { 1.0 };
            let (center, radius, area) = shape.in_world(&glowing.transform);
            let light = GpuLight {
                position: center,
                radius,
                // A closed shape shows a quarter of its surface on average.
                intensity: material.nits * textured * area / 4.0,
                kind: KIND_MESH,
                slot: glowing.slot,
                triangle_count: shape.triangle_count,
                spot_offset: 1.0,
                ..Default::default()
            };
            let glow = if portals.iter().any(|p| p.is_behind(center, radius)) {
                Glow::Backdrop
            } else if claim_lamps(
                &mut self.list[..lamp_count],
                &shape,
                &glowing.transform,
                radius,
            ) {
                Glow::Lens { radius }
            } else if brightness(light.intensity) >= MIN_GLOW && light.triangle_count > 0 {
                self.list.push(light);
                Glow::Light { radius }
            } else {
                Glow::Faint
            };
            let mask = assets.ray_mask(&glowing.material);
            instances.set_flags(glowing.slot, glow.flags(mask));
        }

        if self.list.len() > MAX_LIGHTS {
            once!(warn!(
                "{} lights, only the {MAX_LIGHTS} that matter most at the camera are used",
                self.list.len()
            ));
            self.list
                .sort_by(|a, b| b.strength_at(eye).total_cmp(&a.strength_at(eye)));
            self.list.truncate(MAX_LIGHTS);
        }
        header.light_count = self.list.len() as u32;

        render_queue.write_buffer(&self.buffer, 0, bytemuck::bytes_of(&header));
        if !self.list.is_empty() {
            render_queue.write_buffer(
                &self.buffer,
                size_of::<GpuLightHeader>() as u64,
                bytemuck::cast_slice(&self.list),
            );
        }
    }
}

/// Size and position of a mesh, for meshes that turn out to be lights.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MeshShape {
    pub center: Vec3,
    pub half_size: Vec3,
    pub area: f32,
    pub triangle_count: u32,
}

impl MeshShape {
    /// Centre, radius and surface area after a transform.
    fn in_world(&self, transform: &Affine3A) -> (Vec3, f32, f32) {
        let m = &transform.matrix3;
        let half = m.x_axis.abs() * self.half_size.x
            + m.y_axis.abs() * self.half_size.y
            + m.z_axis.abs() * self.half_size.z;
        let area_scale = ops::cbrt(m.determinant().abs()).powi(2);
        (
            transform.transform_point3(self.center),
            half.length(),
            self.area * area_scale,
        )
    }

    /// Whether a point of the world is inside the box around the mesh, or close to it.
    fn contains(&self, to_local: &Affine3A, point: Vec3, margin: f32) -> bool {
        let scale = ops::cbrt(to_local.matrix3.determinant().abs());
        let local = to_local.transform_point3(point);
        let limit = self.half_size * LENS_REACH + Vec3::splat(margin * scale);
        // A flattened mesh has no inverse; nothing is inside.
        local.is_finite() && (local - self.center).abs().cmple(limit).all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy_math::Vec2;
    use bevy_transform::components::Transform;

    fn window() -> GpuPortal {
        // In a north wall at z -210, light goes towards +z.
        let transform = Transform::from_xyz(96.0, 158.0, -210.0).looking_to(Vec3::Z, Vec3::Y);
        let portal = SkyPortal {
            half_size: Vec2::new(62.0, 60.0),
            ..Default::default()
        };
        GpuPortal::new(&portal, &transform.into()).unwrap()
    }

    fn bulb(position: Vec3) -> GpuLight {
        GpuLight::lamp(&ExtractedLamp {
            position,
            intensity: Vec3::ONE,
            range: 100.0,
            radius: 1.0,
            cone: None,
        })
    }

    const BLOCK: MeshShape = MeshShape {
        center: Vec3::X,
        half_size: Vec3::new(1.0, 2.0, 3.0),
        area: 88.0,
        triangle_count: 12,
    };

    #[test]
    fn layout_matches_the_shader() {
        assert_eq!(size_of::<GpuSun>(), 32);
        assert_eq!(size_of::<GpuPortal>(), 112);
        assert_eq!(size_of::<GpuLight>(), 64);
        assert_eq!(size_of::<GpuLightHeader>(), 16 + 2 * 32 + 8 * 112);
    }

    #[test]
    fn a_window_has_its_real_size_and_faces_the_room() {
        let window = window();
        assert!((window.area - 124.0 * 120.0).abs() < 0.1);
        assert!(window.normal.distance(Vec3::Z) < 1e-5);
    }

    #[test]
    fn only_what_stands_behind_the_window_is_backdrop() {
        let window = window();
        assert!(window.is_behind(Vec3::new(96.0, 158.0, -213.0), 86.0));
        assert!(!window.is_behind(Vec3::new(96.0, 158.0, -100.0), 5.0));
        // A glowing poster on the same wall, and a lamp behind the wall far to the side.
        assert!(!window.is_behind(Vec3::new(-100.0, 158.0, -209.0), 20.0));
        assert!(!window.is_behind(Vec3::new(-100.0, 158.0, -230.0), 5.0));
    }

    #[test]
    fn a_bulb_finds_its_lamp_and_no_other() {
        let transform = Transform::from_xyz(0.0, 50.0, 0.0).with_scale(Vec3::splat(0.5));
        let mut lamps = [
            bulb(Vec3::new(0.5, 50.0, 0.0)),
            bulb(Vec3::new(0.5, 54.0, 0.0)),
        ];
        let transform = transform.compute_affine();
        assert!(claim_lamps(&mut lamps, &BLOCK, &transform, 2.5));
        assert_eq!(lamps.map(|lamp| f32::from_bits(lamp.slot)), [2.5, 0.0]);
    }

    #[test]
    fn a_blast_in_front_of_the_lens_does_not_blind() {
        let flash = |cone| {
            GpuLight::lamp(&ExtractedLamp {
                position: Vec3::ZERO,
                intensity: Vec3::splat(2.0e6),
                range: 200.0,
                radius: 0.5,
                cone,
            })
        };
        let at_eye =
            |light: &GpuLight, eye: Vec3| brightness(light.intensity) / eye.length_squared();
        let near = Vec3::new(0.0, 0.0, 6.0);
        let dimmed = flash(None).not_blinding(near);
        assert!((at_eye(&dimmed, near) - MOST_AT_EYE).abs() < 1.0);
        // Inside the blast it does not go out.
        assert!(brightness(flash(None).not_blinding(Vec3::ZERO).intensity) > 1.0e5);
        // Far away, and for a headlight, nothing changes.
        let far = Vec3::new(0.0, 0.0, 60.0);
        assert_eq!(flash(None).not_blinding(far).intensity, Vec3::splat(2.0e6));
        let headlight = flash(Some((Vec3::NEG_Z, 0.2, 0.4))).not_blinding(near);
        assert_eq!(headlight.intensity, Vec3::splat(2.0e6));
    }

    #[test]
    fn only_lenses_let_light_pass() {
        let radius = 1.5;
        let solid = MASK_SHADOW | MASK_VISIBLE;
        let rays = |glow: Glow, mask: u32| glow.flags(mask) & 0xff;
        assert_eq!(rays(Glow::Lens { radius }, solid), MASK_VISIBLE);
        for glow in [Glow::Backdrop, Glow::Light { radius }, Glow::Faint] {
            assert_eq!(rays(glow, solid), solid);
        }
        // A pane of glass stays one when the lamp behind it is on.
        assert_eq!(rays(Glow::Lens { radius }, MASK_GLASS), MASK_GLASS);
    }

    #[test]
    fn flags_carry_the_radius() {
        let radius_of = |glow: Glow| glow.flags(MASK_VISIBLE) >> RADIUS_SHIFT;
        assert_eq!(radius_of(Glow::Light { radius: 1.5 }), 192);
        // Never zero, and never more than fits.
        assert_eq!(radius_of(Glow::Lens { radius: 0.001 }), 1);
        assert_eq!(radius_of(Glow::Light { radius: 9999.0 }), 0xffff);
    }

    #[test]
    fn mesh_shapes_grow_with_the_transform() {
        let transform = Transform::from_xyz(0.0, 5.0, 0.0).with_scale(Vec3::splat(2.0));
        let (center, radius, area) = BLOCK.in_world(&transform.compute_affine());
        assert_eq!(center, Vec3::new(2.0, 5.0, 0.0));
        assert!((radius - 2.0 * 14.0_f32.sqrt()).abs() < 1e-3);
        assert!((area - 4.0 * 88.0).abs() < 1e-2);
    }
}
