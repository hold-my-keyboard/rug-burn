//! The list of every material in the game.
//!
//! Meshes never carry a material. They carry a [`Surface`]: a kind, a colour and a seed. The renderer
//! (`render_rt::surfaces`) turns that into textures and shaders. Models from Blender name their
//! material slots after [`SurfaceKind`] variants.

use bevy::prelude::*;

/// Declares the enum together with its name table, so slot names and variants cannot drift apart.
macro_rules! surface_kinds {
    ($($(#[$doc:meta])* $name:ident $tile:literal,)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Reflect)]
        pub enum SurfaceKind {
            #[default]
            $($(#[$doc])* $name,)*
        }

        impl SurfaceKind {
            pub const ALL: &'static [Self] = &[$(Self::$name,)*];

            /// The material slot name used in Blender.
            pub fn name(self) -> &'static str {
                match self { $(Self::$name => stringify!($name),)* }
            }

            /// Centimetres one repeat of the texture covers.
            pub fn tile(self) -> f32 {
                match self { $(Self::$name => $tile,)* }
            }

            /// Blender appends `.001` to duplicate names; that is ignored.
            pub fn from_slot_name(name: &str) -> Option<Self> {
                let stem = name.split('.').next().unwrap_or(name);
                match stem { $(stringify!($name) => Some(Self::$name),)* _ => None }
            }
        }
    };
}

surface_kinds! {
    // ---- vehicles and weapons ----
    /// Injection-moulded ABS plastic in any colour: slight glow-through, mould seams, worn edges.
    ColorPlastic 8.0,
    /// The layered paint of the paint shop, over zinc. Takes its look from the `PaintJob`.
    BodyPaint 8.0,
    /// The paint job's accent colour as a plain coat.
    TrimPaint 8.0,
    /// Grained black plastic: bumpers, grilles, trim.
    BlackPlastic 6.0,
    /// Car windows with a light tint, very glossy: one sees the cabin behind them.
    WindowTint 8.0,
    Chrome 8.0,
    /// Bare die-cast zinc alloy.
    ZincAlloy 6.0,
    /// Dark blued steel for weapons.
    Gunmetal 6.0,
    BrushedSteel 8.0,
    Copper 6.0,
    TireRubber 4.0,
    /// Emissive when the lights are on.
    HeadlightLens 2.0,
    TaillightLens 2.0,
    /// Amber markers and warning beacons.
    SignalLens 2.0,
    /// Barrel tips and exhausts: glows with heat.
    HotMetal 4.0,
    /// Emissive weapon energy: rail coils, EMP, hover pads, boosters.
    EnergyGlow 4.0,
    /// Emissive in any colour, given by the tint: pickup rings, status lamps, charge bars.
    ColorGlow 4.0,
    /// Seats, dashboards, driver figures.
    InteriorDark 6.0,

    // ---- the room ----
    /// Varnished floorboards.
    Floorboards 96.0,
    /// Varnished oak: dresser, desk.
    OakVarnish 64.0,
    /// Raw light wood: bed slats, blocks, drawer insides, rulers.
    PineRaw 48.0,
    WalnutDark 64.0,
    /// Painted wood in any colour: letter faces, door, chair.
    PaintedWood 48.0,
    /// Matte wall paint with roller texture.
    WallPaint 80.0,
    /// Patterned wallpaper (original rocket-and-star print).
    Wallpaper 64.0,
    /// White gloss skirting board with dust on top.
    Baseboard 48.0,
    CeilingPlaster 80.0,
    /// Brushed brass handles.
    Brass 8.0,
    /// Sheet metal under a coat of enamel in any colour: desk lamp, fan, alarm clock, air vent.
    EnamelMetal 12.0,
    /// Silvered glass: the sliding closet door.
    Mirror 100.0,
    /// Deep woven shag pile.
    ShagRug 24.0,
    /// Cotton bedding.
    BedSheet 12.0,
    /// Quilt with a printed pattern.
    Quilt 60.0,
    /// Chunky knit: socks, jumpers.
    Knit 12.0,
    Denim 8.0,
    /// Sneaker canvas.
    Canvas 8.0,
    SneakerRubber 12.0,
    Leather 10.0,
    /// Leather in any colour: sneaker panels, patches, labels.
    ColorLeather 10.0,
    /// Plush toy fur in any colour.
    Plush 8.0,
    /// Towel loops: bath towel, slipper lining.
    Terry 8.0,
    /// Coated rip-stop weave with a slight shine: raincoat, backpack.
    Nylon 8.0,
    Cardboard 32.0,
    /// Page edges of books and notebooks.
    PaperEdge 8.0,
    /// Notebook pages and posters.
    PaperSheet 21.0,
    /// Cloth and card book covers in any colour.
    BookCover 24.0,
    /// Posters, drawings, book fronts and games: `asset_gen::textures::prints` knows what is where.
    Print 64.0,
    /// Smooth coated card in any colour: playing cards, jigsaws, game boards.
    CardStock 12.0,
    /// Coloured clear glass with a swirl.
    MarbleGlass 4.0,
    SodaLiquid 24.0,
    /// Printed drinks can (original label).
    SodaCan 20.735,
    PencilPaint 8.0,
    Eraser 6.0,
    Graphite 4.0,
    /// Glossy snap-together stunt track.
    TrackPlastic 16.0,
    /// Interlocking bricks.
    BrickPlastic 8.0,
    /// Milky see-through storage bins.
    StorageBin 40.0,
    /// Nightlight and glow-in-the-dark stars: emissive.
    GlowPlastic 8.0,
    /// Fabric lamp shade lit from inside: emissive when on.
    LampShade 12.0,
    /// The bulb itself: strongly emissive.
    LampBulb 4.0,
    /// Grey fluff under the bed.
    DustFluff 12.0,
    BlindSlat 32.0,
    WindowGlass 60.0,
    /// The bright outdoors behind the window: emissive.
    SkyBackdrop 200.0,
    /// Screens and clock digits: emissive.
    Display 6.0,
}

impl SurfaceKind {
    pub fn is_emissive(self) -> bool {
        matches!(
            self,
            Self::HeadlightLens
                | Self::TaillightLens
                | Self::SignalLens
                | Self::HotMetal
                | Self::EnergyGlow
                | Self::ColorGlow
                | Self::GlowPlastic
                | Self::LampShade
                | Self::LampBulb
                | Self::SkyBackdrop
                | Self::Display
        )
    }

    pub fn is_metal(self) -> bool {
        matches!(
            self,
            Self::Chrome
                | Self::ZincAlloy
                | Self::Gunmetal
                | Self::BrushedSteel
                | Self::Copper
                | Self::Brass
                | Self::Mirror
                | Self::HotMetal
                | Self::SodaCan
        )
    }
}

/// One material: what it is, which colour, and which variation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
pub struct Surface {
    pub kind: SurfaceKind,
    /// sRGB tint. White leaves the natural colour of the material alone.
    pub color: [u8; 3],
    /// Different seeds give different grain, print or swirl. Keep the number of seeds small: every
    /// one is another texture set.
    pub seed: u8,
}

impl Surface {
    pub const fn new(kind: SurfaceKind) -> Self {
        Self {
            kind,
            color: [255, 255, 255],
            seed: 0,
        }
    }

    pub const fn tinted(kind: SurfaceKind, color: [u8; 3]) -> Self {
        Self {
            kind,
            color,
            seed: 0,
        }
    }

    pub const fn seeded(mut self, seed: u8) -> Self {
        self.seed = seed;
        self
    }
}

impl From<SurfaceKind> for Surface {
    fn from(kind: SurfaceKind) -> Self {
        Self::new(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slot_names_round_trip() {
        for kind in SurfaceKind::ALL {
            assert_eq!(SurfaceKind::from_slot_name(kind.name()), Some(*kind));
        }
        assert_eq!(
            SurfaceKind::from_slot_name("Chrome.003"),
            Some(SurfaceKind::Chrome)
        );
        assert_eq!(SurfaceKind::from_slot_name("Material"), None);
    }
}
