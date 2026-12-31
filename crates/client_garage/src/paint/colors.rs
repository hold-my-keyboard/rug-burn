//! Colours: the palette, the numbers behind the picker, and ready-made finishes.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use core_sim::loadout::PaintJob;

/// A paint pot of the palette: sRGB and what the lid says.
pub type Pot = ([u8; 3], &'static str);

/// Ten to a row: bright toy colours, softer ones, metals and darks.
pub const PALETTE: [Pot; 30] = [
    ([214, 38, 30], "Fire engine"),
    ([255, 110, 20], "Track orange"),
    ([250, 190, 40], "School bus"),
    ([206, 226, 34], "Highlighter"),
    ([62, 168, 62], "Tree frog"),
    ([20, 98, 66], "Pine needle"),
    ([22, 168, 178], "Swimming pool"),
    ([72, 156, 232], "Summer sky"),
    ([34, 78, 190], "Blueprint"),
    ([100, 52, 166], "Grape soda"),
    ([240, 104, 158], "Bubble gum"),
    ([238, 130, 110], "Salmon"),
    ([248, 190, 146], "Peach fuzz"),
    ([250, 230, 166], "Butter"),
    ([150, 220, 184], "Mint chip"),
    ([156, 208, 222], "Duck egg"),
    ([188, 168, 230], "Lavender"),
    ([204, 176, 130], "Sandpit"),
    ([112, 112, 48], "Olive drab"),
    ([148, 66, 34], "Rusty nail"),
    ([245, 243, 236], "Correction fluid"),
    ([188, 193, 200], "Tin foil"),
    ([214, 192, 150], "Champagne"),
    ([152, 106, 58], "Old penny"),
    ([92, 98, 108], "Gunmetal"),
    ([48, 50, 56], "Pencil lead"),
    ([16, 16, 20], "Midnight snack"),
    ([98, 16, 36], "Jam jar"),
    ([18, 26, 66], "Deep end"),
    ([8, 60, 40], "Racing green"),
];

/// Flake, roughness, clear coat and weathering in one press.
pub struct Finish {
    pub label: &'static str,
    pub help: &'static str,
    values: [u8; 4],
}

pub const FINISHES: [Finish; 5] = [
    Finish {
        label: "Gloss",
        help: "Fresh from the box",
        values: [30, 40, 255, 10],
    },
    Finish {
        label: "Metal",
        help: "Fat metal flakes under a deep clear coat",
        values: [235, 70, 255, 20],
    },
    Finish {
        label: "Satin",
        help: "Smooth, but it does not shout",
        values: [90, 140, 70, 30],
    },
    Finish {
        label: "Chalk",
        help: "Dead flat, like a blackboard",
        values: [0, 250, 0, 40],
    },
    Finish {
        label: "Barn",
        help: "Forty years under a tarp",
        values: [60, 170, 60, 235],
    },
];

impl Finish {
    pub fn apply(&self, paint: &mut PaintJob) {
        [
            paint.flake,
            paint.roughness,
            paint.clearcoat,
            paint.weathering,
        ] = self.values;
    }
}

/// Hue in degrees, saturation and value from 0 to 1.
pub fn to_hsv(rgb: [u8; 3]) -> Vec3 {
    let hsv = Hsva::from(Srgba::rgb_u8(rgb[0], rgb[1], rgb[2]));
    Vec3::new(hsv.hue, hsv.saturation, hsv.value)
}

pub fn to_rgb(hsv: Vec3) -> [u8; 3] {
    let [r, g, b, _] = Srgba::from(Hsva::new(hsv.x, hsv.y, hsv.z, 1.0)).to_u8_array();
    [r, g, b]
}

pub fn ui_color(rgb: [u8; 3]) -> Color {
    Color::srgb_u8(rgb[0], rgb[1], rgb[2])
}

/// `D6261E`.
pub fn hex(rgb: [u8; 3]) -> String {
    format!("{:02X}{:02X}{:02X}", rgb[0], rgb[1], rgb[2])
}

/// Reads `D6261E`, `#d6261e` and the short form `D21`.
pub fn from_hex(text: &str) -> Option<[u8; 3]> {
    let digits = text.trim().trim_start_matches('#');
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let long: String = match digits.len() {
        3 => digits.chars().flat_map(|c| [c, c]).collect(),
        6 => digits.to_owned(),
        _ => return None,
    };
    let byte = |at: usize| u8::from_str_radix(&long[at..at + 2], 16).ok();
    Some([byte(0)?, byte(2)?, byte(4)?])
}

/// How far apart two colours look, 0 to about 1.
pub fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
    let lab = |c: [u8; 3]| Oklaba::from(Srgba::rgb_u8(c[0], c[1], c[2]));
    let (a, b) = (lab(a), lab(b));
    Vec3::new(a.lightness - b.lightness, a.a - b.a, a.b - b.b).length()
}

/// Side of the picture of shades.
const SHADES: u32 = 48;

/// Every shade of one hue: saturation to the right, value upwards.
pub fn shades(hue: f32) -> Image {
    let pixels = (0..SHADES * SHADES)
        .flat_map(|i| {
            let (x, y) = (i % SHADES, i / SHADES);
            let at = |k: u32| k as f32 / (SHADES - 1) as f32;
            let [r, g, b] = to_rgb(Vec3::new(hue, at(x), 1.0 - at(y)));
            [r, g, b, 255]
        })
        .collect();
    picture(SHADES, SHADES, pixels)
}

/// The rainbow under the hue knob.
pub fn hues() -> Image {
    const WIDTH: u32 = 180;
    let pixels = (0..WIDTH)
        .flat_map(|x| {
            let hue = x as f32 / (WIDTH - 1) as f32 * 360.0;
            let [r, g, b] = to_rgb(Vec3::new(hue.min(359.9), 1.0, 1.0));
            [r, g, b, 255]
        })
        .collect();
    picture(WIDTH, 1, pixels)
}

fn picture(width: u32, height: u32, pixels: Vec<u8>) -> Image {
    Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_survive_the_picker() {
        for (rgb, name) in PALETTE {
            let back = to_rgb(to_hsv(rgb));
            for k in 0..3 {
                assert!(rgb[k].abs_diff(back[k]) <= 1, "{name} {rgb:?} {back:?}");
            }
        }
    }

    #[test]
    fn hex_reads_what_people_type() {
        assert_eq!(from_hex("#D6261E"), Some([214, 38, 30]));
        assert_eq!(from_hex(" d6261e "), Some([214, 38, 30]));
        assert_eq!(from_hex("f80"), Some([255, 136, 0]));
        assert_eq!(from_hex("f8"), None);
        assert_eq!(from_hex("zzzzzz"), None);
        assert_eq!(from_hex("ü12345"), None);
        assert_eq!(from_hex(&hex([1, 200, 30])), Some([1, 200, 30]));
    }

    #[test]
    fn no_two_pots_look_the_same() {
        for (i, a) in PALETTE.iter().enumerate() {
            for b in &PALETTE[i + 1..] {
                assert!(contrast(a.0, b.0) > 0.04, "{} and {}", a.1, b.1);
            }
        }
    }
}
