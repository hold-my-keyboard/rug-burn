//! What each kind of surface is made of, and how that becomes numbers for the shader.
//!
//! Colour, roughness and metal come from [`asset_gen::look`], which the ray-traced twin uses too. A
//! [`Recipe`] adds everything only the camera gets close enough to see. `kinds.rs` has one for every
//! kind, `paint.rs` turns the sliders of the paint shop into the same numbers.

mod kinds;
mod paint;

pub use kinds::recipe;
pub use paint::{paint_gloss, paint_metallic, paint_roughness, paint_uniform};

use super::toy::{Family, ToyUniform, flag};
use asset_gen::prelude::*;
use asset_gen::textures::canonical_seed;
use bevy::prelude::*;

/// Fine structure of laminated and embossed book covers: size, slope, stretch, waviness.
const SMOOTH_COVER: [f32; 4] = [0.12, 0.012, 1.0, 0.0];

/// Fine structure. Same numbers as in `relief.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Structure {
    Plain = 0,
    /// Spark-eroded mould: fine and even.
    Grain = 1,
    /// Orange peel of sprayed or poured coats.
    Peel = 2,
    /// Lines along U: brushed metal.
    Brushed = 3,
    Weave = 4,
    Twill = 5,
    /// Rough casting with pits.
    Cast = 6,
    /// Short fibres in all directions: paper, card.
    Fibre = 7,
    /// Paint roller.
    Stipple = 8,
    /// Open pores of wood along V.
    Pores = 9,
    /// Leather.
    Hide = 10,
    /// Towel loops and stitches.
    Loops = 11,
    /// Edges of stacked paper, sheets along U.
    Stack = 12,
    Fluff = 13,
    /// Fibres of wood along V, for wood whose pores are in the texture.
    Fibres = 14,
    /// Lines along V: paint put on with a brush.
    Strokes = 15,
    /// The clean glass of a mirror, with dust and marks of fingers along its frame.
    Silver = 16,
}

/// What kind of light a glowing surface is. Same numbers as in `glow.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Lamp {
    Lens = 32,
    Heat = 33,
    Energy = 34,
    Plain = 35,
    Shade = 36,
    Bulb = 37,
    Screen = 38,
}

#[derive(Clone, Copy, Debug)]
pub struct Recipe {
    pub family: Family,
    /// [`Structure`] or [`Lamp`].
    pub structure: u32,
    /// Size, slope and stretch of the fine structure, and slow waviness.
    pub micro: [f32; 4],
    /// Slow variation: size, colour, roughness, warm-cold.
    pub drift: [f32; 4],
    /// Edges: worn through, polished, lightened, parting line.
    pub edges: [f32; 4],
    /// Scratch density, scratch strength, dust, fingerprints.
    pub marks: [f32; 4],
    /// Depth of the pile, or of the varnish over the grain.
    pub depth: f32,
    /// Bright outline of loose fibres.
    pub sheen: f32,
    /// Roughness of the lacquer or varnish on top, if there is one.
    pub gloss: f32,
    /// Linear colour under the coat, and whether it is metal.
    pub below: ([f32; 3], bool),
    /// From thread to thread or stitch to stitch in the texture, in centimetres. Has to be the number of
    /// the recipe in `asset_gen`: the shader blurs the cloth before the pixels get too coarse for it.
    pub threads: f32,
    pub flags: u32,
}

impl Recipe {
    const fn new(family: Family, structure: u32) -> Self {
        Self {
            family,
            structure,
            micro: [0.1, 0.0, 1.0, 0.0],
            drift: [3.0, 0.0, 0.0, 0.0],
            edges: [0.0; 4],
            marks: [0.0; 4],
            depth: 0.0,
            sheen: 0.0,
            gloss: 0.06,
            below: ([0.5; 3], false),
            threads: 0.0,
            flags: 0,
        }
    }

    const fn solid(structure: Structure, cell: f32, slope: f32) -> Self {
        let mut r = Self::new(Family::Solid, structure as u32);
        r.micro = [cell, slope, 1.0, 0.0];
        r
    }

    const fn lamp(lamp: Lamp) -> Self {
        Self::new(Family::Glow, lamp as u32)
    }

    const fn stretch(mut self, along: f32) -> Self {
        self.micro[2] = along;
        self
    }

    const fn wavy(mut self, slope: f32) -> Self {
        self.micro[3] = slope;
        self
    }

    const fn drift(mut self, size: f32, color: f32, rough: f32, warm: f32) -> Self {
        self.drift = [size, color, rough, warm];
        self
    }

    /// Slow variation that runs on across neighbouring pieces.
    const fn across_the_room(mut self) -> Self {
        self.flags |= flag::WORLD_SPACE;
        self
    }

    const fn worn(mut self, through: f32, below: ([f32; 3], bool)) -> Self {
        self.edges[0] = through;
        self.below = below;
        self
    }

    const fn edges(mut self, polish: f32, lighten: f32) -> Self {
        self.edges[1] = polish;
        self.edges[2] = lighten;
        self
    }

    const fn seam(mut self, strength: f32) -> Self {
        self.edges[3] = strength;
        self
    }

    const fn scratched(mut self, density: f32, strength: f32) -> Self {
        self.marks[0] = density;
        self.marks[1] = strength;
        self
    }

    const fn dusty(mut self, amount: f32) -> Self {
        self.marks[2] = amount;
        self
    }

    const fn touched(mut self, amount: f32) -> Self {
        self.marks[3] = amount;
        self
    }

    const fn deep(mut self, depth: f32) -> Self {
        self.depth = depth;
        self
    }

    const fn sheen(mut self, amount: f32) -> Self {
        self.sheen = amount;
        self
    }

    const fn gloss(mut self, roughness: f32) -> Self {
        self.gloss = roughness;
        self
    }

    const fn threads(mut self, spacing: f32) -> Self {
        self.threads = spacing;
        self
    }

    const fn two_sided(mut self) -> Self {
        self.flags |= flag::TWO_SIDED;
        self
    }
}

/// Roughness of the lacquer or varnish of a kind that has a clear coat.
pub fn coat_gloss(kind: SurfaceKind) -> f32 {
    recipe(kind).gloss
}

/// Brightness of a lamp averaged over its surface, compared to the brightest spot. Rays see lamps as
/// evenly lit; the shader draws bulb, bowl and ribs.
pub fn mean_glow(kind: SurfaceKind) -> f32 {
    match recipe(kind).structure {
        s if s == Lamp::Lens as u32 => 0.35,
        _ => 1.0,
    }
}

/// Whether the texture generator is worth asking.
pub fn wants_textures(kind: SurfaceKind) -> bool {
    let r = recipe(kind);
    // A clean mirror has nothing to show but the room.
    if r.structure == Structure::Silver as u32 {
        return false;
    }
    match r.family {
        Family::Solid | Family::Pile => true,
        Family::Glow => kind == SurfaceKind::Display,
        _ => false,
    }
}

fn rgb(color: LinearRgba) -> Vec3 {
    Vec3::new(color.red, color.green, color.blue)
}

/// Second colour of a marble's swirl: the first one moved a third around the colour wheel.
fn swirl_partner(color: Vec3) -> Vec3 {
    let c = color * 0.85 + 0.03;
    Vec3::new(c.z, c.x, c.y)
}

/// Whether this is a book bound in something smooth. Only the first variant of the covers is linen.
fn smooth_cover(surface: Surface) -> bool {
    surface.kind == SurfaceKind::BookCover && canonical_seed(surface.kind, surface.seed) != 0
}

/// The shader numbers of a surface, before its textures arrive.
pub fn uniform(surface: Surface) -> (Family, ToyUniform) {
    let mut r = recipe(surface.kind);
    if smooth_cover(surface) {
        r.structure = Structure::Peel as u32;
        r.micro = SMOOTH_COVER;
        r.threads = 0.0;
    }
    let look = look(surface);
    let tint = rgb(look.color);
    let accent = match r.family {
        Family::Marble => swirl_partner(tint).extend(0.0),
        _ => Vec3::from(r.below.0).extend(f32::from(u8::from(r.below.1))),
    };
    let uniform = ToyUniform {
        tint: tint.extend(surface.kind.tile()),
        accent,
        ids: UVec4::new(
            u32::from(surface.seed),
            look.class as u32,
            r.flags,
            r.structure,
        ),
        base: Vec4::new(
            look.roughness,
            look.metallic,
            look.reflectance,
            look.clearcoat,
        ),
        variation: r.drift.into(),
        micro: r.micro.into(),
        edges: r.edges.into(),
        marks: r.marks.into(),
        // The same byte of the G-buffer holds both: nothing shines through a lacquered surface.
        optics: Vec4::new(
            match look.class {
                MaterialClass::Coat => r.gloss,
                _ => look.thickness,
            },
            look.emission,
            r.depth,
            r.sheen,
        ),
        maps: Vec4::new(r.threads, 1.0, 0.0, 0.0),
        ..default()
    };
    (r.family, uniform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_sane_numbers() {
        for kind in SurfaceKind::ALL {
            let (_, u) = uniform((*kind).into());
            for v in [
                u.tint,
                u.accent,
                u.base,
                u.variation,
                u.micro,
                u.edges,
                u.marks,
                u.optics,
                u.maps,
            ] {
                assert!(v.is_finite() && v.min_element() >= 0.0, "{kind:?}: {v}");
            }
            assert!(
                u.tint.w > 0.0 && u.variation.x > 0.0 && u.micro.x > 0.0,
                "{kind:?}"
            );
            assert_eq!(kind.is_emissive(), u.optics.y > 0.0, "{kind:?}");
        }
    }

    #[test]
    fn light_comes_only_from_the_glowing_families() {
        for kind in SurfaceKind::ALL {
            let family = recipe(*kind).family;
            assert_eq!(
                kind.is_emissive(),
                matches!(family, Family::Glow | Family::Sky),
                "{kind:?} is drawn by {family:?}"
            );
        }
    }

    #[test]
    fn a_class_has_the_same_number_here_in_our_shaders_and_in_the_lighting_pass() {
        let ours = include_str!("gbuffer.wesl");
        let lighting = include_str!("../../../../vendor/room_solari/src/realtime/surface.wesl");
        for (class, our_name, their_name) in [
            (MaterialClass::Standard, "CLASS_STANDARD", "CLASS_STANDARD"),
            (MaterialClass::Coat, "CLASS_COAT", "CLASS_COATED"),
            (
                MaterialClass::GlowThrough,
                "CLASS_GLOW_THROUGH",
                "CLASS_GLOW_THROUGH",
            ),
            (MaterialClass::Cloth, "CLASS_CLOTH", "CLASS_CLOTH"),
            (MaterialClass::Glass, "CLASS_GLASS", "CLASS_GLASS"),
        ] {
            let number = class as u32;
            let line = format!("const {our_name}: u32 = {number}u;");
            assert!(ours.contains(&line), "gbuffer.wesl lacks: {line}");
            let line = format!("const {their_name} = {number}u;");
            assert!(lighting.contains(&line), "surface.wesl lacks: {line}");
        }
    }

    #[test]
    fn structures_have_the_same_numbers_in_the_shader() {
        use Structure as S;
        let shader = include_str!("relief.wesl");
        for (structure, name) in [
            (S::Plain, "PLAIN"),
            (S::Grain, "GRAIN"),
            (S::Peel, "PEEL"),
            (S::Brushed, "BRUSHED"),
            (S::Weave, "WEAVE"),
            (S::Twill, "TWILL"),
            (S::Cast, "CAST"),
            (S::Fibre, "FIBRE"),
            (S::Stipple, "STIPPLE"),
            (S::Pores, "PORES"),
            (S::Hide, "HIDE"),
            (S::Loops, "LOOPS"),
            (S::Stack, "STACK"),
            (S::Fluff, "FLUFF"),
            (S::Fibres, "FIBRES"),
            (S::Strokes, "STROKES"),
            (S::Silver, "SILVER"),
        ] {
            let line = format!("const {name}: u32 = {}u;", structure as u32);
            assert!(shader.contains(&line), "relief.wesl lacks: {line}");
        }
    }

    #[test]
    fn only_linen_covers_show_threads() {
        let cover = |seed| uniform(Surface::new(SurfaceKind::BookCover).seeded(seed)).1;
        let linen = cover(0);
        assert_eq!(linen.ids.w, Structure::Weave as u32);
        assert!(linen.maps.x > 0.0);
        for seed in 1..asset_gen::textures::recipe::variants(SurfaceKind::BookCover) {
            let smooth = cover(seed);
            assert_ne!(smooth.ids.w, Structure::Weave as u32, "variant {seed}");
            assert_eq!(smooth.maps.x, 0.0, "variant {seed}");
        }
    }

    #[test]
    fn a_mirror_is_clean() {
        let kind = SurfaceKind::Mirror;
        assert!(!wants_textures(kind), "its dust would be white dots");
        let (_, u) = uniform(kind.into());
        assert!(u.base.x <= 0.02 && u.base.y == 1.0, "sharp and all metal");
        assert_eq!(u.marks, Vec4::ZERO, "no dust or scratches all over it");
    }
}
