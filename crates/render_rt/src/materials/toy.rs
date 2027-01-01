//! The one material every visible surface uses.
//!
//! [`ToyMaterial`] is a block of numbers ([`ToyUniform`]) and up to six textures. It is bindless, so
//! draws of different surfaces still batch. The shader is `toy.wesl`: it runs in the deferred
//! prepass and writes Bevy's G-buffer plus our material class and thickness. Each [`Family`] is
//! compiled into its own pipeline, so a wall does not pay for car paint.

use super::noise::NOISE;
use crate::backends;
use bevy::asset::{AssetPath, embedded_path};
use bevy::material::OpaqueRendererMethod;
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{Material, MaterialPipeline, MaterialPipelineKey, MeshPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Face, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::render::settings::Backends;
use bevy::shader::ShaderRef;

/// Stickers a paint job can carry.
pub const DECAL_SLOTS: usize = 4;

/// Which shader handles the surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Family {
    /// Everything solid: textures, fine structure, worn edges, scratches, dust.
    #[default]
    Solid,
    /// Die-cast paint: flake, stripes, stickers, clear coat, chips, soot, dents.
    Paint,
    /// Lenses, lamps, hot metal, displays: a glow that can be switched per entity.
    Glow,
    /// Deep pile: parallax with real depth, so wheels sink in.
    Pile,
    /// A glass ball with a swirl, seen by refraction.
    Marble,
    /// A puddle: thin at the rim, mirror-smooth, bubbles.
    Liquid,
    /// Window pane: drawn after lighting, invisible to rays.
    Pane,
    /// The garden behind the window.
    Sky,
}

impl Family {
    /// Shader switch that turns the family on.
    fn define(self) -> &'static str {
        match self {
            Self::Solid => "SOLID",
            Self::Paint => "PAINT",
            Self::Glow => "GLOW",
            Self::Pile => "PILE",
            Self::Marble => "MARBLE",
            Self::Liquid => "LIQUID",
            Self::Pane => "PANE",
            Self::Sky => "SKY",
        }
    }
}

/// Bits of [`ToyUniform::ids`]`.z`, and of [`ToyKey`].
pub mod flag {
    /// The textures are there and carry colour, roughness and metal.
    pub const TEXTURED: u32 = 1;
    /// Slow variation follows the world position (floors, walls) instead of the object.
    pub const WORLD_SPACE: u32 = 2;
    /// The sticker artwork is loaded.
    pub const STICKERS: u32 = 4;
    /// Thin things: both sides are drawn.
    pub const TWO_SIDED: u32 = 8;
}

/// What the shader reads for one surface. Mirrored by `Toy` in `bindings.wesl`;
/// [`crate::materials::recipe`] fills it. Lengths are centimetres.
#[derive(Clone, Copy, Debug, ShaderType)]
pub struct ToyUniform {
    /// rgb: linear colour. w: size of one texture repeat.
    pub tint: Vec4,
    /// rgb: linear second colour. w: stripe pattern.
    pub accent: Vec4,
    /// x: seed, y: material class, z: flags, w: kind of fine structure.
    pub ids: UVec4,
    /// x: roughness, y: metallic, z: reflectance, w: clear coat.
    pub base: Vec4,
    /// Slow variation. x: size, y: colour, z: roughness, w: warm-cold shift.
    pub variation: Vec4,
    /// Fine structure. x: cell size, y: slope, z: stretch along the grain, w: waviness.
    pub micro: Vec4,
    /// Edges. x: wear through to what is below, y: polish, z: lightening, w: parting line.
    pub edges: Vec4,
    /// x: scratch density, y: scratch strength, z: dust, w: fingerprints.
    pub marks: Vec4,
    /// x: light that comes through, or roughness of the clear coat where there is one, y: nits, z: depth
    /// of pile or varnish, w: sheen.
    pub optics: Vec4,
    /// Paint. x: flake, y: weathering, z: race number, w: half the width of a digit.
    pub paint: Vec4,
    /// xyz: the box stripes and stickers are laid out on, standing on the ground.
    pub body: Vec4,
    /// Paint. xyz: the direction towards the sun, zero without one.
    pub sun: Vec4,
    /// What the textures bring. x: spacing of their threads or stitches, 0 without any, y: how much of
    /// the fine structure of the shader is left beside them.
    pub maps: Vec4,
    /// Stickers, three vectors each: (art, face, u, v), (size, turn, 0, 0), (linear colour, 0).
    pub decals: [Vec4; DECAL_SLOTS * 3],
}

impl Default for ToyUniform {
    fn default() -> Self {
        Self {
            tint: Vec4::new(1.0, 1.0, 1.0, 8.0),
            accent: Vec4::ONE,
            ids: UVec4::ZERO,
            base: Vec4::new(0.5, 0.0, 0.5, 0.0),
            variation: Vec4::X,
            micro: Vec4::new(0.1, 0.0, 1.0, 0.0),
            edges: Vec4::ZERO,
            marks: Vec4::ZERO,
            optics: Vec4::ZERO,
            paint: Vec4::ZERO,
            body: Vec4::ONE,
            sun: Vec4::ZERO,
            maps: Vec4::Y,
            decals: [Vec4::ZERO; DECAL_SLOTS * 3],
        }
    }
}

/// What picks the pipeline.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct ToyKey {
    family: Family,
    two_sided: bool,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(ToyKey)]
#[data(0, ToyUniform, binding_array(10))]
#[bindless(index_table(range(0..10)))]
pub struct ToyMaterial {
    pub family: Family,
    pub uniform: ToyUniform,
    /// Colour; alpha says how much of the tint applies.
    #[texture(1)]
    #[sampler(2)]
    pub albedo: Option<Handle<Image>>,
    /// Two channels, OpenGL style.
    #[texture(3)]
    pub normal: Option<Handle<Image>>,
    /// Occlusion, roughness, metallic.
    #[texture(4)]
    pub orm: Option<Handle<Image>>,
    /// Height of deep surfaces, 1 = top.
    #[texture(5)]
    pub height: Option<Handle<Image>>,
    /// Sticker artwork, the same image for every paint job.
    #[texture(6)]
    #[sampler(7)]
    pub stickers: Option<Handle<Image>>,
    /// Smooth noise, the same picture for every surface, see `noise.rs`.
    #[texture(8, dimension = "3d")]
    #[sampler(9)]
    pub noise: Handle<Image>,
}

impl ToyMaterial {
    /// A material without textures.
    pub fn plain(family: Family, uniform: ToyUniform) -> Self {
        Self {
            family,
            uniform,
            albedo: None,
            normal: None,
            orm: None,
            height: None,
            stickers: None,
            noise: NOISE,
        }
    }

    fn two_sided(&self) -> bool {
        self.uniform.ids.z & flag::TWO_SIDED != 0
    }
}

impl From<&ToyMaterial> for ToyUniform {
    fn from(material: &ToyMaterial) -> Self {
        material.uniform
    }
}

impl From<&ToyMaterial> for ToyKey {
    fn from(material: &ToyMaterial) -> Self {
        Self {
            family: material.family,
            two_sided: material.two_sided(),
        }
    }
}

/// The shader file embedded next to this source file.
macro_rules! shader {
    ($file:literal) => {
        ShaderRef::Path(AssetPath::from_path_buf(embedded_path!($file)).with_source("embedded"))
    };
}

impl Material for ToyMaterial {
    fn fragment_shader() -> ShaderRef {
        shader!("forward.wesl")
    }

    fn deferred_vertex_shader() -> ShaderRef {
        shader!("toy.wesl")
    }

    fn deferred_fragment_shader() -> ShaderRef {
        shader!("toy.wesl")
    }

    fn alpha_mode(&self) -> AlphaMode {
        match self.family {
            Family::Pane => AlphaMode::Premultiplied,
            _ => AlphaMode::Opaque,
        }
    }

    fn opaque_render_method(&self) -> OpaqueRendererMethod {
        OpaqueRendererMethod::Auto
    }

    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let family = key.bind_group_data.family.define();
        descriptor.vertex.shader_defs.push(family.into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(family.into());
            // wgpu knows `@early_depth_test` on Vulkan, but not on Metal, which refuses the whole shader.
            if backends() == Backends::VULKAN {
                fragment.shader_defs.push("EARLY_DEPTH".into());
            }
        }
        // A mirrored view turns every triangle around.
        let mirrored = key.mesh_key.contains(MeshPipelineKey::INVERT_CULLING);
        descriptor.primitive.cull_mode = match (key.bind_group_data.two_sided, mirrored) {
            (true, _) => None,
            (false, false) => Some(Face::Back),
            (false, true) => Some(Face::Front),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names of the fields between the braces of `struct <name>` in the text of a source file.
    fn fields<'a>(source: &'a str, name: &str) -> Vec<&'a str> {
        let (_, after) = source.split_once(name).expect("the struct is there");
        let (_, body) = after.split_once('{').expect("it has a body");
        let (body, _) = body.split_once("\n}").expect("the body ends");
        body.lines()
            .map(|line| line.trim().trim_start_matches("pub "))
            .filter(|line| !line.is_empty() && !line.starts_with("//"))
            .filter_map(|line| line.split_once(':'))
            .map(|(field, _)| field)
            .collect()
    }

    #[test]
    fn the_shader_reads_the_same_fields_in_the_same_order() {
        let ours = fields(include_str!("toy.rs"), "pub struct ToyUniform ");
        let theirs = fields(include_str!("bindings.wesl"), "struct Toy ");
        assert!(ours.contains(&"decals"), "{ours:?}");
        assert_eq!(ours, theirs);
    }
}
