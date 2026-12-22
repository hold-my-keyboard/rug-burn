//! Fetches texture sets on background threads. A surface shows its plain colour until its textures
//! are there, so nothing ever waits for them.

use super::recipe::{Structure, wants_textures};
use super::toy::{Family, ToyMaterial, flag};
use crate::settings::RenderSettings;
use crate::surfaces::SurfaceLibrary;
use asset_gen::prelude::*;
use asset_gen::textures::{TextureSet, canonical_seed, decals, texture_set};
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};

/// Texture sets made at the same time. Each one keeps a few threads busy.
const AT_ONCE: usize = 3;
/// Texture sets handed to the graphics card in one frame, so that uploads do not cause a hitch.
const PER_FRAME: usize = 1;
const ANISOTROPY: u16 = 8;
/// The texture already shows structure this many texels wide; the shader then only adds a little.
const TEXELS_PER_DETAIL: f32 = 3.0;
const DETAIL_LEFT: f32 = 0.35;
/// Loose fibres on the threads of a texture: width in centimetres, slope, and how much of them shows.
const FUZZ: (f32, f32, f32) = (0.012, 0.3, 0.35);
/// Cars stand on the ground of a rug, so a deeper pile would swallow small wheels.
const DEEPEST_PILE: f32 = 0.5;
/// Width in centimetres, slope and stretch of the fibres of wood.
const WOOD_FIBRE: (f32, f32, f32) = (0.007, 0.07, 45.0);

/// A kind and one of its variants; colours share the textures of their kind.
pub type SetKey = (SurfaceKind, u8);

/// The texture set a surface uses.
pub fn set_of(surface: Surface) -> SetKey {
    (surface.kind, canonical_seed(surface.kind, surface.seed))
}

/// The images of one set on their way to the materials.
#[derive(Clone, Debug)]
pub struct SetImages {
    pub albedo: Handle<Image>,
    pub normal: Handle<Image>,
    pub orm: Handle<Image>,
    pub height: Option<Handle<Image>>,
    /// Depth of the height map in centimetres.
    pub depth: f32,
    /// Centimetres one texel covers.
    pub texel: f32,
}

enum Set {
    Wanted,
    Working(Task<Option<TextureSet>>),
    Ready(SetImages),
    /// The generator has none for this kind.
    Plain,
}

/// The sheet with all sticker artwork and digits. It is the same for every paint job.
#[derive(Default)]
enum Stickers {
    #[default]
    Unused,
    Wanted,
    Working(Task<Image>),
    Ready(Handle<Image>),
}

/// Every texture set asked for so far.
#[derive(Default)]
pub struct TextureShelf {
    sets: HashMap<SetKey, Set>,
    stickers: Stickers,
}

impl TextureShelf {
    /// The images if they are ready. Otherwise they are fetched in the background.
    pub fn ask(&mut self, surface: Surface) -> Option<&SetImages> {
        if !wants_textures(surface.kind) {
            return None;
        }
        match self.sets.entry(set_of(surface)).or_insert(Set::Wanted) {
            Set::Ready(images) => Some(images),
            _ => None,
        }
    }

    /// The sticker sheet if it is ready. Otherwise it is made in the background.
    pub fn ask_stickers(&mut self) -> Option<&Handle<Image>> {
        if matches!(self.stickers, Stickers::Unused) {
            self.stickers = Stickers::Wanted;
        }
        match &self.stickers {
            Stickers::Ready(sheet) => Some(sheet),
            _ => None,
        }
    }

    /// The images of a finished set.
    pub fn ready(&self, key: SetKey) -> Option<&SetImages> {
        match self.sets.get(&key) {
            Some(Set::Ready(images)) => Some(images),
            _ => None,
        }
    }

    /// Finished sets and all sets asked for. The sticker sheet counts as one.
    pub fn progress(&self) -> (usize, usize) {
        let done = self
            .sets
            .values()
            .filter(|s| matches!(s, Set::Ready(_) | Set::Plain))
            .count();
        let (sheet_done, sheet) = match self.stickers {
            Stickers::Unused => (0, 0),
            Stickers::Wanted | Stickers::Working(_) => (0, 1),
            Stickers::Ready(_) => (1, 1),
        };
        (done + sheet_done, self.sets.len() + sheet)
    }
}

/// Puts the sticker sheet into a paint job.
pub fn dress_paint(toy: &mut ToyMaterial, sheet: &Handle<Image>) {
    toy.stickers = Some(sheet.clone());
    toy.uniform.ids.z |= flag::STICKERS;
}

/// Puts a texture set into the material the camera sees.
pub fn dress_toy(toy: &mut ToyMaterial, surface: Surface, images: &SetImages) {
    toy.albedo = Some(images.albedo.clone());
    toy.normal = Some(images.normal.clone());
    toy.orm = Some(images.orm.clone());
    toy.height.clone_from(&images.height);
    let pile = toy.family == Family::Pile;
    let u = &mut toy.uniform;
    u.ids.z |= flag::TEXTURED;
    // From here on the natural colour comes from the texture.
    u.tint = tint_of(surface).extend(u.tint.w);
    if u.ids.w == Structure::Pores as u32 {
        // The pores belong to the growth rings of the texture. Only the fibres are finer than it.
        u.ids.w = Structure::Fibres as u32;
        u.micro = Vec4::new(WOOD_FIBRE.0, WOOD_FIBRE.1, WOOD_FIBRE.2, u.micro.w);
    } else if u.maps.x > 0.0 {
        // The texture has its own threads. A second cloth from the shader on top of them beats against
        // the first, and waves run over it. What is left to add is the fuzz.
        u.ids.w = Structure::Fluff as u32;
        u.micro = Vec4::new(FUZZ.0, FUZZ.1, 1.0, u.micro.w);
        u.maps.y = FUZZ.2;
    } else if images.texel * TEXELS_PER_DETAIL < u.micro.x {
        u.maps.y = DETAIL_LEFT;
    }
    // Knitwear and plush have a height map too, but only the pile is drawn with real depth. For
    // everything else this number is the varnish over the colour.
    if pile && images.height.is_some() && images.depth > 0.0 {
        u.optics.z = images.depth.min(DEEPEST_PILE);
    }
}

/// Puts a texture set into the material that rays see.
pub fn dress_twin(twin: &mut StandardMaterial, surface: Surface, images: &SetImages) {
    let tint = tint_of(surface);
    twin.base_color = Color::linear_rgb(tint.x, tint.y, tint.z);
    twin.base_color_texture = Some(images.albedo.clone());
    twin.metallic_roughness_texture = Some(images.orm.clone());
    twin.metallic = 1.0;
    twin.perceptual_roughness = 1.0;
}

fn tint_of(surface: Surface) -> Vec3 {
    let [r, g, b] = surface.color;
    let c = Color::srgb_u8(r, g, b).to_linear();
    Vec3::new(c.red, c.green, c.blue)
}

fn start(mut library: ResMut<SurfaceLibrary>, settings: Res<RenderSettings>) {
    let shelf = &mut library.bypass_change_detection().textures;
    if matches!(shelf.stickers, Stickers::Wanted) {
        shelf.stickers =
            Stickers::Working(AsyncComputeTaskPool::get().spawn(async { decals::atlas() }));
    }
    let working = shelf
        .sets
        .values()
        .filter(|s| matches!(s, Set::Working(_)))
        .count();
    if working >= AT_ONCE || !shelf.sets.values().any(|s| matches!(s, Set::Wanted)) {
        return;
    }
    let size = settings.texture_size;
    let waiting = library
        .textures
        .sets
        .iter_mut()
        .filter(|(_, s)| matches!(s, Set::Wanted));
    for (&(kind, seed), set) in waiting.take(AT_ONCE - working) {
        let surface = Surface::new(kind).seeded(seed);
        *set = Set::Working(
            AsyncComputeTaskPool::get().spawn(async move { texture_set(surface, size) }),
        );
    }
}

fn sampler() -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: ANISOTROPY,
        ..default()
    })
}

fn shelve(set: TextureSet, tile: f32, images: &mut Assets<Image>) -> SetImages {
    let texel = tile / set.albedo.width().max(1) as f32;
    let mut add = |mut image: Image| {
        image.sampler = sampler();
        // The graphics card has it from now on; a second copy in memory would only cost.
        image.asset_usage = RenderAssetUsages::RENDER_WORLD;
        images.add(image)
    };
    SetImages {
        albedo: add(set.albedo),
        normal: add(set.normal),
        orm: add(set.orm),
        height: set.height.map(&mut add),
        depth: set.depth,
        texel,
    }
}

fn finish(
    mut library: ResMut<SurfaceLibrary>,
    mut images: ResMut<Assets<Image>>,
    mut toys: ResMut<Assets<ToyMaterial>>,
    mut twins: ResMut<Assets<StandardMaterial>>,
) {
    if let Stickers::Working(task) = &mut library.bypass_change_detection().textures.stickers
        && let Some(sheet) = block_on(poll_once(task))
    {
        let sheet = images.add(sheet);
        library.textures.stickers = Stickers::Ready(sheet.clone());
        library.dress_paint(&sheet, &mut toys);
    }
    let mut arrived = Vec::new();
    for (key, set) in &mut library.bypass_change_detection().textures.sets {
        if arrived.len() >= PER_FRAME {
            break;
        }
        let Set::Working(task) = set else { continue };
        let Some(made) = block_on(poll_once(task)) else {
            continue;
        };
        *set = match made {
            Some(made) => {
                arrived.push(*key);
                Set::Ready(shelve(made, key.0.tile(), &mut images))
            }
            None => Set::Plain,
        };
    }
    for key in arrived {
        library.dress(key, &mut toys, &mut twins);
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(Update, (finish, start).chain());
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials::recipe::uniform;
    use crate::materials::toy::ToyUniform;

    #[test]
    fn glass_and_lamps_never_wait_for_textures() {
        let mut shelf = TextureShelf::default();
        for kind in [
            SurfaceKind::WindowGlass,
            SurfaceKind::MarbleGlass,
            SurfaceKind::HeadlightLens,
            SurfaceKind::BodyPaint,
            SurfaceKind::Mirror,
        ] {
            assert!(shelf.ask(kind.into()).is_none());
        }
        assert_eq!(shelf.progress(), (0, 0));
    }

    #[test]
    fn colours_and_spare_seeds_share_one_set() {
        let mut shelf = TextureShelf::default();
        let kind = SurfaceKind::BrickPlastic;
        shelf.ask(Surface::tinted(kind, [255, 0, 0]));
        shelf.ask(Surface::tinted(kind, [0, 0, 255]));
        assert_eq!(shelf.progress(), (0, 1));
        // More seeds than variants share as well.
        for seed in 0..=255 {
            shelf.ask(Surface::new(SurfaceKind::Floorboards).seeded(seed));
        }
        let boards = usize::from(asset_gen::textures::recipe::variants(
            SurfaceKind::Floorboards,
        ));
        assert_eq!(shelf.progress(), (0, 1 + boards));
        assert!(shelf.ask_stickers().is_none());
        assert_eq!(shelf.progress(), (0, 2 + boards));
    }

    /// The numbers of a surface before and after a set with texels of 0.008 cm arrives.
    fn dressed(kind: SurfaceKind) -> [ToyUniform; 2] {
        let (family, bare) = uniform(kind.into());
        let mut toy = ToyMaterial::plain(family, bare);
        let images = SetImages {
            albedo: Handle::default(),
            normal: Handle::default(),
            orm: Handle::default(),
            height: Some(Handle::default()),
            depth: 0.3,
            texel: 0.008,
        };
        dress_toy(&mut toy, kind.into(), &images);
        [bare, toy.uniform]
    }

    #[test]
    fn a_woven_texture_takes_the_place_of_the_woven_shader() {
        for kind in [
            SurfaceKind::Canvas,
            SurfaceKind::BedSheet,
            SurfaceKind::Denim,
            SurfaceKind::Nylon,
            SurfaceKind::Knit,
            SurfaceKind::Terry,
        ] {
            let [bare, dressed] = dressed(kind);
            assert_ne!(bare.ids.w, Structure::Fluff as u32, "{kind:?}");
            assert_eq!(dressed.ids.w, Structure::Fluff as u32, "{kind:?}");
            assert!(dressed.maps.y < 1.0, "{kind:?}");
            assert_eq!(dressed.maps.x, bare.maps.x, "{kind:?}: spacing stays");
        }
        // The threads of the quilt are finer than its texture, so the shader still draws them.
        let [_, quilt] = dressed(SurfaceKind::Quilt);
        assert_eq!(quilt.ids.w, Structure::Weave as u32);
    }

    #[test]
    fn only_the_rug_has_real_depth() {
        let [_, rug] = dressed(SurfaceKind::ShagRug);
        assert_eq!(rug.optics.z, 0.3);
        for kind in [SurfaceKind::Knit, SurfaceKind::Plush, SurfaceKind::Terry] {
            let [bare, dressed] = dressed(kind);
            assert_eq!(dressed.optics.z, bare.optics.z, "{kind:?}");
        }
    }

    #[test]
    fn the_shader_draws_little_of_what_the_texture_shows_already() {
        // Pebbles of 0.14 cm are many texels wide, the grain of 0.02 cm is not.
        let [bare, leather] = dressed(SurfaceKind::Leather);
        assert_eq!((bare.maps.y, leather.maps.y), (1.0, DETAIL_LEFT));
        let [_, plastic] = dressed(SurfaceKind::BlackPlastic);
        assert_eq!(plastic.maps.y, 1.0);
        // The pores of the wood are in the texture, too. Its fibres are finer than that.
        let [_, floor] = dressed(SurfaceKind::Floorboards);
        assert_eq!(floor.ids.w, Structure::Fibres as u32);
        assert_eq!(floor.maps.y, 1.0);
    }
}
