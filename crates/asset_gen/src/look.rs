//! Average look of every material: what it would be without any texture.
//!
//! Used for ray hits seen in reflections, for tinting textures, and as the fallback on machines
//! that cannot run the detailed shaders. The renderer builds both its shader table and the plain
//! twin that rays see from this one list, so the two cannot drift apart.

use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;

/// How the lighting pass treats a surface beyond the plain metallic / roughness model. The numbers
/// are the ones written into the G-buffer, see `docs/RENDERING.md`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MaterialClass {
    #[default]
    Standard = 0,
    /// A clear coat over a metallic or solid base: paint, varnish, lacquer.
    Coat = 1,
    /// Part of the light from behind comes out in front: thin plastic, paper, lamp shades.
    GlowThrough = 2,
    /// Soft sheen at grazing angles: cloth, felt, fluff.
    Cloth = 3,
    /// One sees through it: windows, lenses, clear bins. The colour tints what passes.
    Glass = 4,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BaseLook {
    /// Linear colour.
    pub color: LinearRgba,
    /// Perceptual roughness.
    pub roughness: f32,
    pub metallic: f32,
    /// Bevy's reflectance: 0.5 is ordinary plastic and varnish.
    pub reflectance: f32,
    /// Clear coat strength on top.
    pub clearcoat: f32,
    /// Emitted light in nits, tinted by the colour. 0 for everything that does not glow.
    pub emission: f32,
    pub class: MaterialClass,
    /// 0 is solid. For [`MaterialClass::GlowThrough`] and cloth: how much of the light that reaches
    /// the back comes out in front (a sheet of paper 0.3, a moulded part 0.1). For glass: how much of
    /// it is clear; the rest is haze.
    pub thickness: f32,
}

/// The look of a surface with its tint applied.
pub fn look(surface: Surface) -> BaseLook {
    let base = kind_look(surface.kind);
    let [r, g, b] = surface.color;
    let tint = Color::srgb_u8(r, g, b).to_linear();
    BaseLook {
        color: LinearRgba::rgb(
            base.color.red * tint.red,
            base.color.green * tint.green,
            base.color.blue * tint.blue,
        ),
        ..base
    }
}

/// The brightest pigment there is throws back about five sixths of the light. Whiter than that, light
/// never comes to rest between two walls, and sunlit colours turn into lamps.
const WHITE: u32 = 0xebebeb;

/// The look of a kind in its natural colour, before any tint.
pub fn kind_look(kind: SurfaceKind) -> BaseLook {
    use SurfaceKind as K;
    let l = |hex: u32, roughness: f32, metallic: f32| {
        let [_, r, g, b] = hex.to_be_bytes();
        BaseLook {
            color: Color::srgb_u8(r, g, b).to_linear(),
            roughness,
            metallic,
            reflectance: 0.5,
            clearcoat: 0.0,
            emission: 0.0,
            class: MaterialClass::Standard,
            thickness: 0.0,
        }
    };
    let coat = |mut b: BaseLook, c: f32| {
        b.clearcoat = c;
        b.class = MaterialClass::Coat;
        b
    };
    let glow = |mut b: BaseLook, nits: f32| {
        b.emission = nits;
        b
    };
    let through = |mut b: BaseLook, thickness: f32| {
        b.class = MaterialClass::GlowThrough;
        b.thickness = thickness;
        b
    };
    let glass = |mut b: BaseLook, clear: f32| {
        b.class = MaterialClass::Glass;
        b.thickness = clear;
        b
    };
    let cloth = |mut b: BaseLook, thickness: f32| {
        b.class = MaterialClass::Cloth;
        b.thickness = thickness;
        b
    };
    match kind {
        K::ColorPlastic => through(l(WHITE, 0.34, 0.0), 0.1),
        K::BodyPaint => coat(l(WHITE, 0.35, 0.35), 0.9),
        K::TrimPaint => coat(l(WHITE, 0.35, 0.2), 0.9),
        K::BlackPlastic => l(0x17181a, 0.55, 0.0),
        K::WindowTint => glass(l(0xb9c2c4, 0.04, 0.0), 0.95),
        K::Chrome => l(0xd9dde0, 0.08, 1.0),
        K::ZincAlloy => l(0x9a9c9e, 0.42, 1.0),
        K::Gunmetal => l(0x3a3d42, 0.38, 1.0),
        K::BrushedSteel => l(0xa9adb1, 0.3, 1.0),
        K::Copper => l(0xc0713d, 0.28, 1.0),
        K::TireRubber => l(0x1a1a1b, 0.86, 0.0),
        K::HeadlightLens => glow(glass(l(0xfff2dc, 0.06, 0.0), 0.92), 20_000.0),
        // Many of these sit right on the body without a bowl behind them, so they need a colour of
        // their own when they are off.
        K::TaillightLens => glow(glass(l(0xff1a10, 0.08, 0.0), 0.65), 2_400.0),
        K::SignalLens => glow(glass(l(0xff8a10, 0.08, 0.0), 0.65), 3_000.0),
        K::HotMetal => glow(l(0xff5a1e, 0.5, 0.6), 1_500.0),
        K::EnergyGlow => glow(l(0x52c8ff, 0.3, 0.0), 18_000.0),
        K::ColorGlow => glow(l(0xffffff, 0.3, 0.0), 4_000.0),
        K::InteriorDark => l(0x202226, 0.7, 0.0),
        K::Floorboards => coat(l(0x9c6b3f, 0.38, 0.0), 0.35),
        K::OakVarnish => coat(l(0xb07c46, 0.42, 0.0), 0.4),
        K::PineRaw => l(0xd9b98a, 0.68, 0.0),
        K::WalnutDark => coat(l(0x5b3a24, 0.4, 0.0), 0.4),
        K::PaintedWood => l(WHITE, 0.45, 0.0),
        K::WallPaint => l(0xb8c4c8, 0.85, 0.0),
        K::Wallpaper => l(0x7d93a8, 0.82, 0.0),
        K::Baseboard => l(0xe8e6e0, 0.35, 0.0),
        K::CeilingPlaster => l(0xeceae4, 0.92, 0.0),
        K::Brass => l(0xc9a14f, 0.28, 1.0),
        K::EnamelMetal => coat(l(WHITE, 0.3, 0.0), 0.7),
        K::Mirror => l(0xe6ecec, 0.015, 1.0),
        K::ShagRug => cloth(l(0xc7b9a0, 0.95, 0.0), 0.3),
        K::BedSheet => cloth(l(0xe4e8ee, 0.88, 0.0), 0.45),
        // The mean of its printed squares, see textures/recipes/quilt.rs.
        K::Quilt => cloth(l(0x959397, 0.9, 0.0), 0.25),
        K::Knit => cloth(l(WHITE, 0.95, 0.0), 0.3),
        K::Denim => cloth(l(0x3b5377, 0.92, 0.0), 0.12),
        K::Canvas => cloth(l(WHITE, 0.88, 0.0), 0.2),
        K::SneakerRubber => l(0xf0ece2, 0.6, 0.0),
        K::Leather => l(0x6d4630, 0.55, 0.0),
        K::ColorLeather => l(WHITE, 0.55, 0.0),
        K::Plush => cloth(l(WHITE, 0.98, 0.0), 0.35),
        K::Terry => cloth(l(WHITE, 0.97, 0.0), 0.35),
        K::Nylon => cloth(l(WHITE, 0.42, 0.0), 0.5),
        K::Cardboard => l(0xb48d5f, 0.84, 0.0),
        K::PaperEdge => l(0xeee6d2, 0.9, 0.0),
        K::PaperSheet => through(l(0xf5f1e6, 0.88, 0.0), 0.3),
        K::BookCover => l(WHITE, 0.52, 0.0),
        K::Print => through(l(WHITE, 0.5, 0.0), 0.15),
        K::CardStock => l(WHITE, 0.36, 0.0),
        K::MarbleGlass => through(l(0xffffff, 0.03, 0.0), 0.6),
        K::SodaLiquid => l(0x3a1606, 0.04, 0.0),
        K::SodaCan => coat(l(0xffffff, 0.24, 0.9), 0.6),
        K::PencilPaint => coat(l(0xf0b41c, 0.35, 0.0), 0.6),
        K::Eraser => l(0xe58a90, 0.85, 0.0),
        K::Graphite => l(0x2c2d30, 0.45, 0.3),
        K::TrackPlastic => through(l(0xf07818, 0.24, 0.0), 0.08),
        K::BrickPlastic => through(l(WHITE, 0.26, 0.0), 0.08),
        K::StorageBin => glass(l(0xcfdbe2, 0.36, 0.0), 0.55),
        K::GlowPlastic => glow(through(l(0xbdf7a8, 0.5, 0.0), 0.3), 400.0),
        K::LampShade => glow(through(l(0xffd9a0, 0.9, 0.0), 0.8), 2_500.0),
        K::LampBulb => glow(l(0xffd6a0, 0.4, 0.0), 60_000.0),
        K::DustFluff => cloth(l(0x8f8b86, 1.0, 0.0), 0.5),
        K::BlindSlat => l(0xf2efe8, 0.5, 0.0),
        K::WindowGlass => l(0xe8f0f4, 0.02, 0.0),
        K::SkyBackdrop => glow(l(0xbcd8ff, 1.0, 0.0), 12_000.0),
        K::Display => glow(l(0x34e07a, 0.3, 0.0), 900.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_sane_look() {
        for kind in SurfaceKind::ALL {
            let look = kind_look(*kind);
            assert!((0.0..=1.0).contains(&look.roughness), "{kind:?}");
            assert!((0.0..=1.0).contains(&look.metallic), "{kind:?}");
            assert!((0.0..=1.0).contains(&look.thickness), "{kind:?}");
            assert!(look.color.red <= 1.0 && look.color.green <= 1.0 && look.color.blue <= 1.0);
            // The G-buffer stores emission as a shared-exponent float with this ceiling.
            assert!(
                look.emission <= 65_000.0,
                "{kind:?} glows brighter than the G-buffer holds"
            );
            assert_eq!(kind.is_emissive(), look.emission > 0.0, "{kind:?}");
            assert!(!kind.is_metal() || look.metallic >= 0.5, "{kind:?}");
        }
    }

    #[test]
    fn tint_multiplies_the_natural_colour() {
        let plain = look(Surface::new(SurfaceKind::Quilt));
        let red = look(Surface::tinted(SurfaceKind::Quilt, [255, 0, 0]));
        assert!(red.color.green == 0.0 && red.color.red == plain.color.red);
    }
}
