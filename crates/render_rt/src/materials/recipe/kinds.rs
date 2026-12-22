//! The table: one row per kind of surface, in centimetres. What a number means stands at [`Recipe`].

use super::{Lamp, Recipe, Structure};
use crate::materials::toy::Family;
use asset_gen::prelude::*;

const RAW_WOOD: ([f32; 3], bool) = ([0.52, 0.35, 0.18], false);
const STEEL: ([f32; 3], bool) = ([0.42, 0.43, 0.45], true);
const CARD: ([f32; 3], bool) = ([0.45, 0.38, 0.28], false);
const NICKEL: ([f32; 3], bool) = ([0.48, 0.40, 0.27], true);

/// The recipe of a kind.
pub fn recipe(kind: SurfaceKind) -> Recipe {
    use Structure as S;
    use SurfaceKind as K;
    let solid = Recipe::solid;
    let lamp = Recipe::lamp;
    match kind {
        // Plastics.
        K::ColorPlastic => solid(S::Grain, 0.022, 0.05)
            .wavy(0.012)
            .drift(3.0, 0.03, 0.06, 0.01)
            .edges(0.12, 0.35)
            .seam(0.5)
            .scratched(0.25, 0.5)
            .dusty(0.12)
            .touched(0.4),
        // Smooth moulded nylon. Its fine matt grain is in the texture, and anything deeper looks like
        // leather or wood on a car this small.
        K::BlackPlastic => solid(S::Grain, 0.02, 0.05)
            .drift(2.0, 0.08, 0.07, 0.0)
            .edges(0.18, 0.3)
            .scratched(0.3, 0.5)
            .dusty(0.22)
            .touched(0.2),
        K::InteriorDark => solid(S::Grain, 0.03, 0.12)
            .drift(1.5, 0.1, 0.06, 0.0)
            .dusty(0.3),
        K::TrackPlastic => solid(S::Grain, 0.05, 0.012)
            .wavy(0.01)
            .drift(9.0, 0.03, 0.05, 0.0)
            .edges(0.08, 0.3)
            .seam(0.4)
            .scratched(0.6, 0.6)
            .dusty(0.2)
            .touched(0.3),
        K::BrickPlastic => solid(S::Peel, 0.3, 0.006)
            .wavy(0.006)
            .drift(4.0, 0.03, 0.04, 0.0)
            .edges(0.06, 0.3)
            .scratched(0.3, 0.4)
            .dusty(0.15)
            .touched(0.6),
        K::StorageBin => solid(S::Grain, 0.03, 0.06)
            .wavy(0.02)
            .drift(12.0, 0.03, 0.06, 0.0)
            .edges(0.08, 0.4)
            .scratched(0.5, 0.6)
            .dusty(0.35),
        K::SneakerRubber => solid(S::Grain, 0.03, 0.08)
            .drift(4.0, 0.06, 0.05, 0.02)
            .edges(0.08, 0.2)
            .scratched(0.3, 0.4)
            .dusty(0.3),
        K::TireRubber => solid(S::Grain, 0.03, 0.1)
            .drift(1.2, 0.14, 0.05, 0.01)
            .edges(0.1, 0.4)
            .scratched(0.2, 0.4)
            .dusty(0.22),
        K::Eraser => solid(S::Cast, 0.04, 0.12)
            .drift(1.5, 0.07, 0.04, 0.0)
            .dusty(0.3),

        // Glossy things.
        K::WindowTint => solid(S::Plain, 0.1, 0.0)
            .wavy(0.004)
            .scratched(0.15, 0.25)
            .dusty(0.12)
            .touched(0.7),
        K::Mirror => solid(S::Silver, 0.1, 0.0),
        K::BodyPaint | K::TrimPaint => {
            let mut r = Recipe::new(Family::Paint, S::Peel as u32);
            r.micro = [0.13, 0.004, 1.0, 0.0];
            r.dusty(0.1).touched(0.5)
        }
        K::EnamelMetal => solid(S::Peel, 0.16, 0.02)
            .wavy(0.008)
            .drift(6.0, 0.03, 0.05, 0.0)
            .worn(0.55, STEEL)
            .edges(0.05, 0.2)
            .scratched(0.25, 0.4)
            .dusty(0.25)
            .touched(0.5),
        K::SodaCan => solid(S::Peel, 0.2, 0.006)
            .drift(5.0, 0.02, 0.05, 0.0)
            .worn(0.35, STEEL)
            .scratched(0.3, 0.4)
            .dusty(0.15)
            .touched(0.6),
        K::PencilPaint => solid(S::Peel, 0.12, 0.02)
            .drift(3.0, 0.03, 0.05, 0.0)
            .worn(0.6, RAW_WOOD)
            .edges(0.05, 0.2)
            .scratched(0.4, 0.5)
            .dusty(0.1),
        K::BlindSlat => solid(S::Peel, 0.1, 0.01)
            .drift(9.0, 0.02, 0.05, 0.01)
            .scratched(0.1, 0.3)
            .dusty(0.8),

        // Metals.
        K::Chrome => solid(S::Peel, 0.3, 0.004)
            .wavy(0.006)
            .drift(2.0, 0.02, 0.03, 0.0)
            .worn(0.3, NICKEL)
            .scratched(0.25, 0.3)
            .dusty(0.1)
            .touched(0.9),
        K::ZincAlloy => solid(S::Cast, 0.03, 0.045)
            .drift(2.0, 0.08, 0.08, 0.0)
            .edges(0.18, 0.4)
            .scratched(0.3, 0.5)
            .dusty(0.15),
        K::Gunmetal => solid(S::Cast, 0.018, 0.025)
            .drift(2.0, 0.08, 0.07, 0.03)
            .worn(0.8, STEEL)
            .edges(0.15, 0.4)
            .scratched(0.35, 0.4)
            .dusty(0.12)
            .touched(0.3),
        K::BrushedSteel => solid(S::Brushed, 0.006, 0.14)
            .stretch(60.0)
            .drift(4.0, 0.04, 0.06, 0.0)
            .edges(0.08, 0.3)
            .scratched(0.3, 0.4)
            .dusty(0.15)
            .touched(0.8),
        K::Copper => solid(S::Brushed, 0.01, 0.08)
            .stretch(30.0)
            .drift(1.6, 0.12, 0.1, 0.05)
            .edges(0.12, 0.3)
            .scratched(0.3, 0.3)
            .touched(0.6),
        K::Brass => solid(S::Brushed, 0.008, 0.11)
            .stretch(60.0)
            .drift(3.5, 0.09, 0.09, 0.05)
            .edges(0.14, 0.3)
            .scratched(0.25, 0.3)
            .dusty(0.2)
            .touched(1.0),
        K::Graphite => solid(S::Grain, 0.012, 0.08).drift(0.6, 0.15, 0.1, 0.0),

        // Wood and walls.
        K::Floorboards => solid(S::Pores, 0.03, 0.3)
            .gloss(0.09)
            .stretch(26.0)
            .wavy(0.006)
            .drift(35.0, 0.06, 0.07, 0.02)
            .across_the_room()
            .deep(0.05)
            .edges(0.04, 0.1)
            .scratched(0.5, 0.5)
            .dusty(0.22)
            .touched(0.1),
        K::OakVarnish => solid(S::Pores, 0.028, 0.26)
            .gloss(0.10)
            .stretch(30.0)
            .wavy(0.006)
            .drift(22.0, 0.06, 0.06, 0.02)
            .deep(0.05)
            .worn(0.3, RAW_WOOD)
            .edges(0.06, 0.15)
            .scratched(0.3, 0.4)
            .dusty(0.18)
            .touched(0.4),
        K::WalnutDark => solid(S::Pores, 0.03, 0.3)
            .gloss(0.09)
            .stretch(24.0)
            .wavy(0.006)
            .drift(18.0, 0.07, 0.06, 0.02)
            .deep(0.05)
            .worn(0.35, RAW_WOOD)
            .edges(0.06, 0.15)
            .scratched(0.25, 0.4)
            .dusty(0.22)
            .touched(0.4),
        K::PineRaw => solid(S::Pores, 0.035, 0.3)
            .stretch(40.0)
            .drift(14.0, 0.07, 0.05, 0.02)
            .edges(0.08, 0.2)
            .scratched(0.25, 0.4)
            .dusty(0.15),
        K::PaintedWood => solid(S::Strokes, 0.035, 0.035)
            .stretch(40.0)
            .drift(8.0, 0.03, 0.06, 0.01)
            .worn(0.6, RAW_WOOD)
            .edges(0.08, 0.2)
            .scratched(0.25, 0.4)
            .dusty(0.25)
            .touched(0.3),
        K::Baseboard => solid(S::Strokes, 0.04, 0.02)
            .stretch(60.0)
            .drift(40.0, 0.02, 0.05, 0.01)
            .across_the_room()
            .worn(0.3, RAW_WOOD)
            .scratched(0.2, 0.4)
            .dusty(0.95),
        K::WallPaint => solid(S::Stipple, 0.16, 0.1)
            .drift(45.0, 0.03, 0.04, 0.01)
            .across_the_room(),
        K::CeilingPlaster => solid(S::Stipple, 0.25, 0.22)
            .drift(60.0, 0.03, 0.03, 0.01)
            .across_the_room(),
        K::Wallpaper => solid(S::Fibre, 0.03, 0.06)
            .stretch(8.0)
            .drift(50.0, 0.03, 0.03, 0.01)
            .across_the_room(),

        // Cloth.
        K::ShagRug => {
            let mut r = Recipe::new(Family::Pile, S::Plain as u32);
            r.depth = 0.42;
            r.drift(13.0, 0.1, 0.0, 0.0).dusty(0.1)
        }
        K::BedSheet => solid(S::Weave, 0.03, 0.35)
            .threads(0.036)
            .wavy(0.03)
            .drift(14.0, 0.02, 0.0, 0.01)
            .sheen(0.35)
            .two_sided(),
        K::Quilt => solid(S::Weave, 0.035, 0.35)
            .wavy(0.04)
            .drift(14.0, 0.04, 0.0, 0.01)
            .sheen(0.3)
            .two_sided(),
        K::Canvas => solid(S::Weave, 0.06, 0.45)
            .threads(0.074)
            .drift(6.0, 0.05, 0.0, 0.01)
            .edges(0.0, 0.2)
            .sheen(0.2)
            .dusty(0.2)
            .two_sided(),
        K::Nylon => solid(S::Weave, 0.02, 0.22)
            .threads(0.031)
            .wavy(0.05)
            .drift(8.0, 0.03, 0.05, 0.0)
            .sheen(0.25)
            .two_sided(),
        K::Denim => solid(S::Twill, 0.045, 0.5)
            .threads(0.054)
            .drift(7.0, 0.12, 0.0, 0.01)
            .edges(0.0, 0.7)
            .sheen(0.2)
            .two_sided(),
        K::Knit => solid(S::Loops, 0.22, 0.45)
            .threads(0.5)
            .drift(8.0, 0.05, 0.0, 0.01)
            .sheen(0.5)
            .two_sided(),
        K::Terry => solid(S::Loops, 0.12, 0.45)
            .threads(0.105)
            .drift(8.0, 0.05, 0.0, 0.01)
            .sheen(0.5)
            .two_sided(),
        K::Plush => solid(S::Fluff, 0.09, 0.4)
            .drift(4.0, 0.08, 0.0, 0.01)
            .sheen(0.6),
        K::DustFluff => solid(S::Fluff, 0.12, 0.6)
            .drift(2.0, 0.15, 0.0, 0.01)
            .sheen(0.8)
            .two_sided(),
        K::Leather | K::ColorLeather => solid(S::Hide, 0.14, 0.32)
            .drift(6.0, 0.08, 0.08, 0.02)
            .edges(0.18, 0.35)
            .scratched(0.3, 0.4)
            .dusty(0.12),

        // Paper.
        K::Cardboard => solid(S::Fibre, 0.03, 0.12)
            .stretch(8.0)
            .wavy(0.02)
            .drift(9.0, 0.05, 0.03, 0.02)
            .edges(0.0, 0.3)
            .scratched(0.2, 0.3)
            .dusty(0.12)
            .two_sided(),
        K::PaperSheet => solid(S::Fibre, 0.02, 0.05)
            .stretch(8.0)
            .wavy(0.015)
            .drift(12.0, 0.02, 0.02, 0.01)
            .two_sided(),
        K::Print => solid(S::Fibre, 0.02, 0.02)
            .wavy(0.01)
            .drift(20.0, 0.01, 0.02, 0.005)
            .scratched(0.1, 0.3)
            .dusty(0.06)
            .two_sided(),
        K::PaperEdge => solid(S::Stack, 0.012, 0.5)
            .drift(5.0, 0.06, 0.0, 0.03)
            .dusty(0.1),
        K::BookCover => solid(S::Weave, 0.04, 0.12)
            .threads(0.058)
            .drift(8.0, 0.05, 0.05, 0.01)
            .worn(0.55, CARD)
            .edges(0.05, 0.3)
            .scratched(0.3, 0.4)
            .dusty(0.2)
            .touched(0.3),
        K::CardStock => solid(S::Fibre, 0.02, 0.03)
            .drift(9.0, 0.02, 0.05, 0.01)
            .worn(0.35, CARD)
            .edges(0.03, 0.25)
            .scratched(0.25, 0.3)
            .dusty(0.12)
            .touched(0.5),

        // Seen through.
        K::MarbleGlass => Recipe::new(Family::Marble, 0)
            .scratched(0.12, 0.3)
            .dusty(0.08)
            .touched(0.5),
        K::SodaLiquid => Recipe::new(Family::Liquid, 0).deep(0.35),
        K::WindowGlass => Recipe::new(Family::Pane, 0).dusty(0.6).two_sided(),

        // Light.
        K::HeadlightLens | K::TaillightLens | K::SignalLens => lamp(Lamp::Lens),
        K::HotMetal => lamp(Lamp::Heat),
        K::EnergyGlow => lamp(Lamp::Energy),
        K::ColorGlow | K::GlowPlastic => lamp(Lamp::Plain),
        K::LampShade => lamp(Lamp::Shade).two_sided(),
        K::LampBulb => lamp(Lamp::Bulb),
        K::Display => lamp(Lamp::Screen),
        K::SkyBackdrop => Recipe::new(Family::Sky, 0).two_sided(),
    }
}
