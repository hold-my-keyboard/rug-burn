//! The paint every shell comes in, straight from the box.

use super::{Decal, DecalArt, DecalFace, PaintJob, StripePattern};
use crate::shells::Shell;

const CREAM: [u8; 3] = [245, 240, 226];
const INK: [u8; 3] = [30, 30, 36];

impl Decal {
    /// Where a sticker sits whole on the side of a shell, measured on the models: `u`, `v` and
    /// `size` of the door or of the largest plain panel.
    pub fn side_spot(shell: Shell) -> (u8, u8, u8) {
        match shell {
            Shell::Dustmite => (129, 105, 48),
            // The side pod, in front of the gills.
            Shell::Zipline => (137, 109, 42),
            // So large that it paints the whole door white.
            Shell::Brickhouse => (128, 110, 120),
            Shell::Nightshift => (128, 106, 58),
            // Between the sill and the shoulder line, clear of the handle.
            Shell::BigGulch => (129, 144, 49),
            // Clear of the hinges and the leg of the cage.
            Shell::Ridgeback => (136, 143, 60),
            // The lower half of the door.
            Shell::Longhaul => (136, 141, 33),
            // The big panel of the box, above the white line.
            Shell::Slabside => (79, 171, 49),
            Shell::Thimble => (128, 110, 120),
            // The middle skirt plate. Higher up the edge of the mudguard cuts through.
            Shell::Bulwark => (128, 89, 41),
            // The battery door between the wheels.
            Shell::Forkful => (105, 64, 46),
            // The bow, between the name and the side pod.
            Shell::Skiff => (171, 154, 45),
        }
    }
}

impl PaintJob {
    /// The colours a shell is sold in: no two alike, so that a shelf of new cars is worth looking at.
    pub fn factory(shell: Shell) -> Self {
        use DecalArt as A;
        use StripePattern as S;
        // Base, accent, stripes, number, then flake, roughness, clear coat and wear.
        let (base, accent, stripes, number, coat) = match shell {
            Shell::Dustmite => ([236, 112, 16], CREAM, S::Chevron, 7, [90, 70, 220, 60]),
            Shell::Zipline => ([10, 158, 152], CREAM, S::Chevron, 22, [170, 45, 245, 25]),
            Shell::Brickhouse => {
                // The one on the poster.
                let poster = Self::default();
                (
                    poster.base,
                    poster.accent,
                    poster.stripes,
                    poster.number,
                    [
                        poster.flake,
                        poster.roughness,
                        poster.clearcoat,
                        poster.weathering,
                    ],
                )
            }
            Shell::Nightshift => (
                [34, 18, 58],
                [226, 62, 160],
                S::SideWedge,
                2,
                [235, 38, 255, 15],
            ),
            Shell::BigGulch => (
                [20, 74, 190],
                [244, 240, 228],
                S::Flames,
                88,
                [130, 60, 235, 80],
            ),
            Shell::Ridgeback => (
                [204, 172, 122],
                [232, 106, 28],
                S::TwoTone,
                41,
                [20, 120, 140, 130],
            ),
            Shell::Longhaul => (
                [92, 32, 124],
                [226, 206, 240],
                S::Rally,
                18,
                [150, 55, 245, 45],
            ),
            Shell::Slabside => (
                [206, 148, 22],
                [64, 40, 26],
                S::Center,
                5,
                [20, 85, 205, 80],
            ),
            Shell::Thimble => (
                [98, 108, 44],
                [214, 44, 34],
                S::None,
                3,
                [10, 110, 160, 110],
            ),
            Shell::Bulwark => (
                [104, 122, 104],
                [58, 70, 62],
                S::TwoTone,
                77,
                [20, 125, 130, 120],
            ),
            Shell::Forkful => ([248, 188, 18], INK, S::Chevron, 12, [60, 80, 200, 90]),
            Shell::Skiff => (
                [236, 240, 242],
                [24, 96, 196],
                S::Center,
                9,
                [60, 55, 245, 30],
            ),
        };
        let sticker = |art, face, (u, v, size), color| Decal {
            art,
            face,
            u,
            v,
            size,
            turn: 0,
            color,
        };
        let on_top = |art, place, color| sticker(art, DecalFace::Top, place, color);
        // The bonnet carries a picture where it is large enough, the number is on the doors.
        let second = match shell {
            Shell::Dustmite => on_top(A::Bolt, (128, 189, 68), INK),
            Shell::Zipline => on_top(A::Rocket, (128, 201, 92), CREAM),
            Shell::Nightshift => on_top(A::Eye, (128, 204, 90), accent),
            Shell::BigGulch => on_top(A::Skull, (128, 206, 96), CREAM),
            Shell::Ridgeback => on_top(A::Paw, (128, 208, 84), INK),
            _ => Decal::default(),
        };
        let third = match shell {
            // The wing: whoever drives this car sees nothing else.
            Shell::Zipline => on_top(A::Roundel, (128, 6, 88), CREAM),
            _ => Decal::default(),
        };
        let [flake, roughness, clearcoat, weathering] = coat;
        Self {
            base,
            accent,
            flake,
            roughness,
            clearcoat,
            weathering,
            stripes,
            number,
            decals: [
                sticker(A::Roundel, DecalFace::Sides, Decal::side_spot(shell), CREAM),
                second,
                third,
                Decal::default(),
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_shells_are_sold_in_the_same_paint() {
        let paints = Shell::ALL.map(PaintJob::factory);
        for (i, a) in paints.iter().enumerate() {
            assert!(a.number <= 99);
            for b in &paints[i + 1..] {
                assert_ne!(a.base, b.base);
                assert_ne!(a.number, b.number);
            }
        }
    }
}
