//! One texture with the distance field of every letter and icon.
//!
//! Letters are added when they are first written, so any name the fonts can spell works.

use super::font::{Face, Font, Letter};
use super::icon::Icon;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use half::f16;
use rayon::prelude::*;

/// How far the distance field of a letter reaches past its outline, in texels. Limits how thick a
/// rim can be.
pub const SPREAD: f32 = 14.0;
/// The same for icons and other drawings, which are often drawn small with a thick rim.
pub const WIDE_SPREAD: f32 = 24.0;
/// Edge length of the texture.
pub const ATLAS_SIZE: u32 = 2048;
/// Half the width of an icon, in icon units. One texel per unit.
const ICON_HALF: f32 = 50.0;
/// New letters allowed per frame. Each costs about a tenth of a millisecond.
const LETTERS_PER_FRAME: u32 = 6;

/// A block of texels: distance to the outline in texels, positive inside.
#[derive(Clone, Debug, Default)]
pub struct Tile {
    pub size: UVec2,
    /// Margin on every side, in texels.
    pub spread: f32,
    pub texels: Vec<f16>,
}

impl Tile {
    /// Fills a tile from a distance function that takes texel positions.
    pub fn draw(size: UVec2, spread: f32, depth: impl Fn(Vec2) -> f32) -> Self {
        let mut texels = Vec::with_capacity((size.x * size.y) as usize);
        for y in 0..size.y {
            for x in 0..size.x {
                let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                texels.push(f16::from_f32(depth(p).clamp(-spread, spread)));
            }
        }
        Self {
            size,
            spread,
            texels,
        }
    }
}

/// Where a tile ended up, in texels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cell {
    pub min: Vec2,
    pub size: Vec2,
    pub spread: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Glyph {
    pub cell: Cell,
    /// In em, see [`Letter`].
    pub middle: Vec2,
    pub advance: f32,
}

/// Texels that still have to be copied to the graphics card.
pub struct Patch {
    pub at: UVec2,
    pub tile: Tile,
}

/// Knows where everything is in the texture and hands out the changes.
pub struct Atlas {
    /// Next free place, and the height of the row it is in.
    next: UVec2,
    row: u32,
    fonts: HashMap<Face, Font>,
    glyphs: HashMap<(Face, char), Glyph>,
    icons: Vec<Cell>,
    pub patches: Vec<Patch>,
    allowance: u32,
}

impl Atlas {
    /// Loads the fonts and draws all icons and the usual letters. Takes some 20 ms on all cores.
    pub fn new() -> Self {
        let mut atlas = Self {
            next: UVec2::ZERO,
            row: 0,
            fonts: Face::ALL
                .into_par_iter()
                .filter_map(|face| Some((face, Font::load(face)?)))
                .collect::<Vec<_>>()
                .into_iter()
                .collect(),
            glyphs: HashMap::default(),
            icons: Vec::new(),
            patches: Vec::new(),
            allowance: 0,
        };
        let icons: Vec<Tile> = Icon::ALL
            .par_iter()
            .map(|icon| {
                let drawing = icon.drawing();
                let half = ICON_HALF + WIDE_SPREAD;
                Tile::draw(UVec2::splat((half * 2.0) as u32), WIDE_SPREAD, |p| {
                    drawing.depth(p - half)
                })
            })
            .collect();
        for tile in icons {
            let cell = atlas.place(tile);
            atlas.icons.push(cell);
        }
        let wanted: Vec<(Face, char)> = Face::ALL
            .into_iter()
            .flat_map(|face| (' '..='~').map(move |letter| (face, letter)))
            .collect();
        let letters: Vec<Option<Letter>> = wanted
            .par_iter()
            .map(|(face, letter)| atlas.fonts.get(face)?.letter(*letter))
            .collect();
        for (key, letter) in wanted.into_iter().zip(letters) {
            if let Some(letter) = letter {
                atlas.keep(key, letter);
            }
        }
        atlas
    }

    /// Call once per frame.
    pub fn begin_frame(&mut self) {
        self.allowance = LETTERS_PER_FRAME;
    }

    pub fn icon(&self, icon: Icon) -> Cell {
        self.icons.get(icon as usize).copied().unwrap_or_default()
    }

    /// Height of capital letters in em.
    pub fn cap(&self, face: Face) -> f32 {
        self.fonts.get(&face).map_or(0.714, |f| f.cap)
    }

    pub fn kern(&self, face: Face, left: char, right: char) -> f32 {
        self.fonts.get(&face).map_or(0.0, |f| f.kern(left, right))
    }

    /// A letter, drawn now if it is new. `None` while too many new ones come at once, or if there
    /// is no font.
    pub fn glyph(&mut self, face: Face, letter: char) -> Option<Glyph> {
        if let Some(glyph) = self.glyphs.get(&(face, letter)) {
            return Some(*glyph);
        }
        self.allowance = self.allowance.checked_sub(1)?;
        let new = self.fonts.get(&face)?.letter(letter)?;
        Some(self.keep((face, letter), new))
    }

    fn keep(&mut self, key: (Face, char), letter: Letter) -> Glyph {
        let glyph = Glyph {
            middle: letter.middle,
            advance: letter.advance,
            cell: self.place(letter.tile),
        };
        self.glyphs.insert(key, glyph);
        glyph
    }

    /// Finds room for a tile, row by row. A full texture leaves the tile out and says so.
    pub fn place(&mut self, tile: Tile) -> Cell {
        const GAP: u32 = 1;
        let (size, spread) = (tile.size, tile.spread);
        if size.x == 0 || size.y == 0 || size.x > ATLAS_SIZE {
            return Cell::default();
        }
        if self.next.x + size.x > ATLAS_SIZE {
            self.next = UVec2::new(0, self.next.y + self.row + GAP);
            self.row = 0;
        }
        if self.next.y + size.y > ATLAS_SIZE {
            warn_once!("the HUD's letter texture is full");
            return Cell::default();
        }
        let at = self.next;
        self.next.x += size.x + GAP;
        self.row = self.row.max(size.y);
        self.patches.push(Patch { at, tile });
        Cell {
            min: at.as_vec2(),
            size: size.as_vec2(),
            spread,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_fits_with_room_to_spare_and_nothing_overlaps() {
        let mut atlas = Atlas::new();
        assert!(
            atlas.next.y + atlas.row < ATLAS_SIZE * 6 / 10,
            "used {} of {ATLAS_SIZE} rows",
            atlas.next.y + atlas.row
        );
        atlas.begin_frame();
        assert!(
            atlas.glyph(Face::Bold, 'ß').is_some(),
            "names use more than ASCII"
        );
        let boxes: Vec<(UVec2, UVec2)> = atlas
            .patches
            .iter()
            .map(|p| (p.at, p.at + p.tile.size))
            .collect();
        for (i, a) in boxes.iter().enumerate() {
            assert!(a.1.cmple(UVec2::splat(ATLAS_SIZE)).all());
            for b in &boxes[i + 1..] {
                let apart = a.1.cmple(b.0).any() || b.1.cmple(a.0).any();
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    #[test]
    fn a_flood_of_new_letters_is_spread_over_frames() {
        let mut atlas = Atlas::new();
        atlas.begin_frame();
        let drawn = ('À'..='ÿ')
            .filter(|c| atlas.glyph(Face::Bold, *c).is_some())
            .count();
        assert_eq!(drawn, LETTERS_PER_FRAME as usize);
    }
}
