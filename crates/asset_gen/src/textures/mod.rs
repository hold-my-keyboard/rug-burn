//! Texture sets for every [`SurfaceKind`](crate::surface::SurfaceKind), made by code.
//!
//! # What a set contains
//!
//! All maps tile, cover [`SurfaceKind::tile`] centimetres, are square, and are block-compressed with a
//! full mip chain. In big sets `orm` has half as many texels along each edge as `albedo`, and so has
//! `normal` where the relief is faint (see [`pack`]): take the size of a map from the map itself.
//!
//! | Map | Format | Contents |
//! | :-- | :-- | :-- |
//! | `albedo` | BC7 sRGB | Natural colour of the material (what the surface looks like with a white tint). Alpha is the **tint mask**: `colour = albedo * mix(1, tint, alpha)`. Dirt on a surface and bare wood in a chip keep their own colour (alpha 0) |
//! | `normal` | BC5 | Tangent space, OpenGL style (`+Y` is the top of the image), x and y only |
//! | `orm` | BC7 linear | R occlusion, G perceptual roughness, B metallic. **Absolute** values: do not multiply them with `look()` numbers |
//! | `height` | BC4 | Only for deep surfaces (rug, knit, terry, plush, dust): 1 is the top, `depth` centimetres in total |
//!
//! Every map comes from one height field and one material model (see [`maps`]), so normals, crevice
//! darkening, roughness and colour always agree. The albedo averages to
//! [`look`](crate::look::look) of the same kind, so far-away levels of detail and reflections match.
//!
//! # Directions
//!
//! * Wood grain, brush strokes on painted wood, and the way cars drive on the stunt track run along
//!   **V**. Brushed metal is brushed along **U**.
//! * In prints, `v = 0` is the top edge and `v` grows downward, like in any picture.
//!
//! # Seeds
//!
//! `Surface::seed` picks a variant. Every kind has [`variants`] of them (1 for most); higher seeds
//! wrap around, so the number of texture sets stays small.
//!
//! # Size
//!
//! The game asks for one size for everything (1024 is meant for the big graphics cards, 512 for small
//! ones). Surfaces that cars drive on are made finer than that, see [`recipe::scaled_size`].
//!
//! # Cost
//!
//! A set is made on all cores and kept in the disk cache. The cache key contains a hash of the recipe
//! file and of the shared tools, so changing a recipe makes its old files useless by itself. A finished
//! game brings the sets along (see [`cache`](crate::cache)). A smaller set than one that is in the cache
//! already is not painted again: the biggest levels of the finer one are left out.

pub mod bc4;
pub mod canvas;
pub mod color;
pub mod decals;
pub mod fields;
mod gate;
pub mod ink;
pub mod maps;
pub mod mips;
pub mod motifs;
pub mod noise;
pub mod outline;
pub mod pack;
pub mod preview;
pub mod raster;
pub mod recipe;
pub mod recipes;
pub mod scrawl;
pub mod text;
pub mod timber;
pub mod wear;
pub mod weave;
pub mod yarn;

use crate::cache;
use crate::look::look;
use crate::surface::{Surface, SurfaceKind};
use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use pack::Packed;
use std::sync::atomic::{AtomicUsize, Ordering};
use wgpu_types::{Extent3d, TextureDimension, TextureFormat};

pub use recipe::{Ctx, variants};
pub use recipes::print as prints;

include!(concat!(env!("OUT_DIR"), "/texture_hashes.rs"));

/// The images of one surface. All tile and cover
/// [`SurfaceKind::tile`](crate::surface::SurfaceKind::tile) centimetres. `normal` and `orm` may have
/// half the size of `albedo`.
#[derive(Clone, Debug)]
pub struct TextureSet {
    /// sRGB colour (BC7). Alpha is the tint mask: 1 where the surface colour applies fully, 0 where
    /// the texture keeps its own colour.
    pub albedo: Image,
    /// Tangent-space normal, OpenGL style (`+Y` up), two channels (BC5).
    pub normal: Image,
    /// Linear (BC7): ambient occlusion, roughness, metallic.
    pub orm: Image,
    /// Linear height (BC4), 1 = the top. Only for deep surfaces such as the rug.
    pub height: Option<Image>,
    /// Depth of the height map in centimetres.
    pub depth: f32,
}

/// The size to ask for when the caller has no opinion.
pub const DEFAULT_SIZE: u32 = 1024;

/// Smallest and largest edge length a set is made with.
pub const SIZE_RANGE: (u32, u32) = (16, 4096);

/// The seed that really selects a texture: seeds wrap at the number of variants of the kind.
pub fn canonical_seed(kind: SurfaceKind, seed: u8) -> u8 {
    seed % variants(kind).max(1)
}

/// Names everything a set depends on. `None` for kinds without textures.
fn cache_key(kind: SurfaceKind, seed: u8, size: u32) -> Option<String> {
    let file = recipe::source(kind)?.file;
    let recipe = RECIPE_HASHES
        .iter()
        .find(|(name, _)| *name == file)
        .map_or(0, |(_, hash)| *hash);
    Some(format!(
        "tex:{TOOLS_HASH:x}:{recipe:x}:{}:{seed}:{size}:{}:{:?}",
        kind.name(),
        kind.tile(),
        look(Surface::new(kind)),
    ))
}

/// The cache key for what the game gets when it asks for a surface.
fn stored_under(kind: SurfaceKind, seed: u8, size: u32) -> Option<String> {
    cache_key(
        kind,
        canonical_seed(kind, seed),
        recipe::scaled_size(kind, size),
    )
}

/// Makes the full-resolution maps of a surface without compressing them, `size` texels wide. `None`
/// for kinds that need no texture. This is what the contact sheet and the tests look at.
pub fn generate_maps(kind: SurfaceKind, seed: u8, size: u32) -> Option<maps::Maps> {
    recipe::make(kind, canonical_seed(kind, seed), size as usize)
}

fn stored(key: &str) -> Option<Packed> {
    cache::load(key).and_then(|bytes| Packed::from_bytes(&bytes))
}

/// The set made from a finer one that is in the cache already, as it happens when somebody lowers the
/// quality of the textures.
fn from_finer(kind: SurfaceKind, seed: u8, size: u32) -> Option<Packed> {
    let own = recipe::scaled_size(kind, size);
    let mut asked = size.clamp(SIZE_RANGE.0, SIZE_RANGE.1).next_power_of_two() * 2;
    while asked <= SIZE_RANGE.1 {
        let edge = recipe::scaled_size(kind, asked);
        if edge > own
            && let Some(finer) = stored(&stored_under(kind, seed, asked)?)
        {
            return Some(finer.halved((edge / own).ilog2()));
        }
        asked *= 2;
    }
    None
}

/// Loads the compressed data of a surface from the disk cache, or makes and stores it.
fn packed(kind: SurfaceKind, seed: u8, size: u32) -> Option<Packed> {
    let key = stored_under(kind, seed, size)?;
    if let Some(packed) = stored(&key).or_else(|| from_finer(kind, seed, size)) {
        return Some(packed);
    }
    let size = recipe::scaled_size(kind, size);
    let _turn = gate::enter((size * size) as usize);
    // Somebody else may have made the same set while this one waited.
    if let Some(packed) = stored(&key) {
        return Some(packed);
    }
    let packed = pack::pack(maps::finish(generate_maps(kind, seed, size)?));
    cache::store(&key, &packed.to_bytes());
    Some(packed)
}

/// Generates the textures of a surface or loads them from the disk cache. `size` is the wanted
/// quality as an edge length in pixels, see the module documentation. `None` for surfaces that need no
/// textures (plain glow).
///
/// The tint colour of `surface` does not matter here: the renderer applies it through the mask.
/// Takes up to a few seconds when the set is not cached: call it from a background task, never from a
/// rayon worker.
pub fn texture_set(surface: Surface, size: u32) -> Option<TextureSet> {
    packed(surface.kind, surface.seed, size).map(images)
}

/// The finished floor for flat slabs. The room and the studio lay real boards on the endless sheet, so
/// a start does not have to wait for this one, which is among the biggest.
const SPARE: (SurfaceKind, u8) = (SurfaceKind::Floorboards, 1);

/// Every surface the game asks for: each kind with each of its variants, except for the one that is
/// only made on demand.
pub fn required_surfaces() -> Vec<Surface> {
    SurfaceKind::ALL
        .iter()
        .flat_map(|&kind| (0..variants(kind).max(1)).map(move |s| Surface::new(kind).seeded(s)))
        .filter(|s| recipe::source(s.kind).is_some() && (s.kind, s.seed) != SPARE)
        .collect()
}

/// Fills the disk cache with every set that is missing, for the loading screen. `progress` is called
/// after each set with `(done, total)`, from any thread.
pub fn preload(size: u32, progress: &(dyn Fn(usize, usize) + Sync)) {
    let mut all = required_surfaces();
    // The big ones first, so the last seconds are not spent waiting for a single one.
    all.sort_by_key(|s| std::cmp::Reverse(recipe::scaled_size(s.kind, size)));
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    // Plain threads, because making a set waits at the gate and then spreads over rayon's workers.
    std::thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| {
                while let Some(surface) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let known = stored_under(surface.kind, surface.seed, size)
                        .is_some_and(|key| cache::contains(&key));
                    if !known {
                        let _ = packed(surface.kind, surface.seed, size);
                    }
                    progress(done.fetch_add(1, Ordering::Relaxed) + 1, all.len());
                }
            });
        }
    });
}

fn image(data: Vec<u8>, size: u32, format: TextureFormat) -> Image {
    let mut image = Image::new(
        Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_descriptor.mip_level_count = size.ilog2() + 1;
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });
    image
}

/// Wraps compressed data into Bevy images.
fn images(p: Packed) -> TextureSet {
    TextureSet {
        albedo: image(p.albedo, p.size, TextureFormat::Bc7RgbaUnormSrgb),
        normal: image(p.normal, p.normal_size, TextureFormat::Bc5RgUnorm),
        orm: image(p.orm, p.orm_size, TextureFormat::Bc7RgbaUnorm),
        height: p.height.map(|h| image(h, p.size, TextureFormat::Bc4RUnorm)),
        depth: p.depth,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_are_powers_of_two_in_range() {
        for kind in SurfaceKind::ALL {
            for wanted in [1, 500, 1000, 1024, 100_000] {
                let size = recipe::scaled_size(*kind, wanted);
                assert!(size.is_power_of_two());
                assert!((SIZE_RANGE.0..=SIZE_RANGE.1).contains(&size));
            }
        }
        assert_eq!(recipe::scaled_size(SurfaceKind::Chrome, 1000), 1024);
    }

    /// The build script finds every recipe file, so an edited recipe always gets a new cache key.
    #[test]
    fn every_recipe_file_has_a_hash() {
        for kind in SurfaceKind::ALL {
            if let Some(source) = recipe::source(*kind) {
                assert!(
                    RECIPE_HASHES.iter().any(|(name, _)| *name == source.file),
                    "{}",
                    source.file
                );
            }
        }
    }

    #[test]
    fn required_surfaces_cover_every_kind_with_textures() {
        let all = required_surfaces();
        for kind in SurfaceKind::ALL {
            assert_eq!(
                all.iter().any(|s| s.kind == *kind),
                recipe::source(*kind).is_some()
            );
        }
    }
}
