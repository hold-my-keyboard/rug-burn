//! Which recipe makes which surface, how many variants each kind has, and how fine it is.

use super::maps::Maps;
use super::noise::{cells, fbm};
use super::recipes;
use crate::look::look;
use crate::surface::{Surface, SurfaceKind};

/// What a recipe knows about the surface it makes.
#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub kind: SurfaceKind,
    /// Edge length in texels.
    pub n: usize,
    /// Edge length of the tile in centimetres.
    pub tile: f32,
    /// Variant, already wrapped by [`variants`].
    pub seed: u32,
}

impl Ctx {
    pub fn new(kind: SurfaceKind, n: usize, seed: u32) -> Self {
        Self {
            kind,
            n,
            tile: kind.tile(),
            seed,
        }
    }

    /// Centimetres per texel.
    pub fn px(&self) -> f32 {
        self.tile / self.n as f32
    }

    /// Fresh maps of the right size.
    pub fn maps(&self) -> Maps {
        Maps::new(self.n, self.tile)
    }

    /// A number that differs between kinds and variants. Made from the name, so adding a kind to the
    /// list does not change the others.
    pub fn salt(&self) -> u32 {
        self.kind
            .name()
            .bytes()
            .fold(0x811c_9dc5 ^ self.seed.wrapping_mul(0x0100_0193), |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            })
    }

    /// The average colour of the material, linear.
    pub fn base(&self) -> [f32; 3] {
        let c = look(Surface::new(self.kind)).color;
        [c.red, c.green, c.blue]
    }

    /// The average roughness of the material.
    pub fn rough(&self) -> f32 {
        look(Surface::new(self.kind)).roughness
    }

    /// Tiling fractal noise whose biggest features are about `size` centimetres, about -1 to 1.
    #[inline]
    pub fn fbm(&self, u: f32, v: f32, size: f32, octaves: u32, seed: u32) -> f32 {
        self.streaks(u, v, size, size, octaves, seed)
    }

    /// Like [`fbm`](Self::fbm) with different feature sizes along u and v.
    #[inline]
    pub fn streaks(
        &self,
        u: f32,
        v: f32,
        size_u: f32,
        size_v: f32,
        octaves: u32,
        seed: u32,
    ) -> f32 {
        let (cu, cv) = (cells(self.tile, size_u), cells(self.tile, size_v));
        fbm(
            u * cu as f32 / self.tile,
            v * cv as f32 / self.tile,
            cu,
            cv,
            octaves,
            seed ^ self.salt(),
        )
    }
}

/// How many different texture sets a kind has. Seeds beyond this wrap around.
pub fn variants(kind: SurfaceKind) -> u8 {
    use SurfaceKind as K;
    match kind {
        K::Floorboards => 2,
        K::SodaCan | K::PaperSheet | K::BookCover => 3,
        K::Print => recipes::print::SHEETS,
        _ => 1,
    }
}

/// How much finer than the asked size a kind is made, in powers of two. The game asks for one size
/// for everything; big surfaces that cars drive on need more texels, plain ones need fewer.
fn detail(kind: SurfaceKind) -> i32 {
    use SurfaceKind as K;
    match kind {
        K::Floorboards | K::OakVarnish | K::Quilt | K::Print => 2,
        K::ShagRug | K::WalnutDark | K::PineRaw | K::Cardboard | K::TrackPlastic => 1,
        K::BedSheet | K::Denim | K::Wallpaper | K::SodaCan => 1,
        K::HeadlightLens | K::TaillightLens | K::SignalLens | K::SkyBackdrop => -1,
        _ => 0,
    }
}

/// The edge length in texels a kind is made with when the game asks for `size`.
pub fn scaled_size(kind: SurfaceKind, size: u32) -> u32 {
    let (low, high) = super::SIZE_RANGE;
    let size = size.clamp(low, high).next_power_of_two();
    let shift = detail(kind);
    let scaled = if shift >= 0 {
        size << shift
    } else {
        size >> -shift
    };
    scaled.clamp(low, high)
}

/// A recipe and the file it is in.
#[derive(Clone, Copy)]
pub struct Source {
    /// File name without extension, for the hash in the cache key.
    pub file: &'static str,
    pub make: fn(&Ctx) -> Maps,
}

macro_rules! from {
    ($file:ident :: $function:ident) => {
        Some(Source {
            file: stringify!($file),
            make: recipes::$file::$function,
        })
    };
}

/// The recipe for a kind, or `None` when the kind needs no texture.
pub fn source(kind: SurfaceKind) -> Option<Source> {
    use SurfaceKind as K;
    // There is nothing to see on a glowing bulb.
    if matches!(kind, K::LampBulb) {
        return None;
    }
    match kind {
        K::Floorboards => from!(wood::floorboards),
        K::OakVarnish => from!(wood::oak_varnish),
        K::WalnutDark => from!(wood::walnut_dark),
        K::PineRaw => from!(wood::pine_raw),
        K::BodyPaint | K::TrimPaint => from!(paint::lacquer),
        K::EnamelMetal => from!(paint::enamel),
        K::PaintedWood => from!(paint::wood),
        K::Baseboard => from!(paint::baseboard),
        K::PencilPaint => from!(paint::pencil),
        K::BlindSlat => from!(paint::slat),
        K::Chrome => from!(metal::chrome),
        K::ZincAlloy => from!(metal::cast),
        K::Gunmetal => from!(metal::gunmetal),
        K::BrushedSteel => from!(metal::brushed_steel),
        K::Copper => from!(metal::copper),
        K::Brass => from!(metal::brass),
        K::HotMetal => from!(metal::hot),
        K::Graphite => from!(metal::graphite),
        K::WindowTint => from!(glass::car_window),
        K::WindowGlass => from!(glass::window),
        K::Mirror => from!(glass::mirror),
        K::HeadlightLens => from!(glass::headlight),
        K::TaillightLens => from!(glass::taillight),
        K::SignalLens => from!(glass::signal),
        K::EnergyGlow => from!(glass::energy),
        K::ColorGlow => from!(glass::diffuser),
        K::GlowPlastic => from!(glass::glow_star),
        K::MarbleGlass => from!(glass::marble),
        K::SodaLiquid => from!(glass::soda),
        K::SkyBackdrop => from!(glass::sky),
        K::ShagRug => from!(rug::shag),
        K::Knit => from!(pile::knit),
        K::Terry => from!(pile::terry),
        K::Plush => from!(pile::plush),
        K::DustFluff => from!(pile::dust),
        K::Leather | K::ColorLeather => from!(leather::leather),
        K::Cardboard => from!(paper::cardboard),
        K::PaperEdge => from!(paper::page_edges),
        K::Quilt => from!(quilt::patchwork),
        K::BedSheet => from!(cloth::bed_sheet),
        K::Denim => from!(cloth::denim),
        K::Canvas => from!(cloth::canvas),
        K::Nylon => from!(cloth::nylon),
        K::LampShade => from!(cloth::lamp_shade),
        K::ColorPlastic => from!(plastic::color),
        K::BlackPlastic | K::InteriorDark => from!(plastic::black),
        K::BrickPlastic => from!(plastic::brick),
        K::TrackPlastic => from!(plastic::track),
        K::TireRubber => from!(rubber::tire),
        K::SneakerRubber => from!(rubber::sneaker),
        K::Eraser => from!(rubber::eraser),
        K::StorageBin => from!(plastic::bin),
        K::Wallpaper => from!(wallpaper::rockets),
        K::SodaCan => from!(can::soda),
        K::PaperSheet => from!(paper::sheet),
        K::Print => from!(print::sheet),
        K::CardStock => from!(paper::card),
        K::BookCover => from!(cover::binding),
        K::Display => from!(glass::display),
        K::WallPaint => from!(wall::painted),
        K::CeilingPlaster => from!(wall::ceiling),
        // A kind that is newer than this table looks plain, but it works.
        _ => from!(plain::plain),
    }
}

/// Makes the maps of one surface with `n` texels along each edge.
pub fn make(kind: SurfaceKind, seed: u8, n: usize) -> Option<Maps> {
    Some((source(kind)?.make)(&Ctx::new(kind, n, u32::from(seed))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::SurfaceKind as K;
    use crate::textures::color::luma;

    /// These cover floors, furniture and clothes far wider than a tile. One step over its edge must
    /// not differ more than the biggest step anywhere inside of it.
    #[test]
    fn wide_surfaces_have_no_seam() {
        const N: usize = 128;
        for (kind, seed) in [
            (K::Floorboards, 0),
            (K::Floorboards, 1),
            (K::OakVarnish, 0),
            (K::WalnutDark, 0),
            (K::Canvas, 0),
            (K::Denim, 0),
            (K::BedSheet, 0),
            (K::BlackPlastic, 0),
        ] {
            let maps = make(kind, seed, N).expect("the kind has a recipe");
            let light = maps.channel(|t| luma(t.albedo));
            // Mean difference between two rows, or between two columns.
            let step = |a: usize, b: usize, rows: bool| {
                let apart = |k: usize| {
                    if rows {
                        light[a * N + k] - light[b * N + k]
                    } else {
                        light[k * N + a] - light[k * N + b]
                    }
                };
                (0..N).map(|k| apart(k).abs()).sum::<f32>() / N as f32
            };
            for rows in [true, false] {
                // The finished floor has the joint between two rows of boards there.
                if !rows && (kind, seed) == (K::Floorboards, 1) {
                    continue;
                }
                let inside = (1..N).map(|i| step(i - 1, i, rows)).fold(0.0, f32::max);
                let edge = step(N - 1, 0, rows);
                let name = kind.name();
                assert!(
                    edge < 1.3 * inside,
                    "{name} {seed}: {edge} against {inside}"
                );
            }
        }
    }
}
