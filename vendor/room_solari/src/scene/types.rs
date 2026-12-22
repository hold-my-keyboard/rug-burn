use bevy_asset::Handle;
use bevy_color::LinearRgba;
use bevy_derive::{Deref, DerefMut};
use bevy_ecs::{component::Component, prelude::ReflectComponent, template::FromTemplate};
use bevy_math::Vec2;
use bevy_mesh::Mesh;
use bevy_pbr::{MeshMaterial3d, StandardMaterial};
use bevy_reflect::{Reflect, prelude::ReflectDefault};
use bevy_render::sync_world::SyncToRenderWorld;
use bevy_transform::components::Transform;
use derive_more::derive::From;

/// A mesh component used for raytracing.
///
/// The mesh used in this component must have [`Mesh::enable_raytracing`] set to true,
/// use the following set of vertex attributes: `{POSITION, NORMAL, UV_0, TANGENT}`, use [`bevy_mesh::PrimitiveTopology::TriangleList`],
/// and use [`bevy_mesh::Indices::U32`].
///
/// Rays see the entity's [`RaytracingMaterial3d`], or its [`MeshMaterial3d<StandardMaterial>`] if it
/// has none.
#[derive(
    Component, FromTemplate, Clone, Debug, Default, Deref, DerefMut, Reflect, PartialEq, Eq, From,
)]
#[reflect(Component, Default, Clone, PartialEq)]
#[require(Transform, SyncToRenderWorld)]
pub struct RaytracingMesh3d(pub Handle<Mesh>);

/// What rays see when they hit this entity, for entities whose raster material is not a plain
/// [`StandardMaterial`]. Takes priority over [`MeshMaterial3d<StandardMaterial>`].
#[derive(Component, Clone, Debug, Default, Deref, DerefMut, Reflect, PartialEq, Eq, From)]
#[reflect(Component, Default, Clone, PartialEq)]
pub struct RaytracingMaterial3d(pub Handle<StandardMaterial>);

/// The material rays see, from either component.
pub(crate) fn hit_material(
    own: Option<&RaytracingMaterial3d>,
    raster: Option<&MeshMaterial3d<StandardMaterial>>,
) -> Option<MeshMaterial3d<StandardMaterial>> {
    own.map(|m| MeshMaterial3d(m.0.clone()))
        .or_else(|| raster.cloned())
}

/// A window: the opening through which daylight enters a closed room.
///
/// A rectangle in the local XY plane of the entity, whose local -Z axis points into the room. As
/// soon as a scene has one, sun and sky reach it only through portals, and rays that cross one see
/// the sky described here (or a glowing backdrop standing behind it).
///
/// That is a huge help for the noise: every ray towards the daylight is aimed at the opening. It
/// also keeps the sun from shining through the hairline gaps between two walls.
#[derive(Component, Clone, Copy, Debug, Reflect)]
#[reflect(Component, Default, Clone)]
#[require(Transform)]
pub struct SkyPortal {
    /// Half the width and half the height of the opening, along local X and Y.
    pub half_size: Vec2,
    /// Colour of the sky straight up, in nits.
    pub zenith: LinearRgba,
    /// Colour of the sky at the horizon, in nits.
    pub horizon: LinearRgba,
    /// Colour of everything below the horizon, in nits.
    pub ground: LinearRgba,
}

impl Default for SkyPortal {
    fn default() -> Self {
        Self {
            half_size: Vec2::splat(50.0),
            zenith: LinearRgba::rgb(1_100.0, 2_300.0, 6_000.0),
            horizon: LinearRgba::rgb(4_800.0, 5_400.0, 6_000.0),
            ground: LinearRgba::rgb(1_500.0, 1_300.0, 1_100.0),
        }
    }
}
