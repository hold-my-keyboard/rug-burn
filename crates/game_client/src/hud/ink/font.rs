//! Letters: outlines, widths and kerning straight from the font files.

use super::atlas::{SPREAD, Tile};
use super::shape::contour_depth;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::sync::Arc;
use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{GlyphId, OutlineBuilder};

/// Texels per em the letters are stored at.
pub const EM: f32 = 72.0;
/// Straight pieces per curve. Letters are never drawn bigger than a few times [`EM`].
const CURVE_STEPS: u32 = 7;

/// The two faces of the interface kit that the HUD writes with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    /// Black italic: numbers and shouting.
    Display,
    /// Bold: names and small print.
    Bold,
}

impl Face {
    pub const ALL: [Self; 2] = [Self::Display, Self::Bold];

    fn file(self) -> &'static str {
        match self {
            Self::Display => "fonts/NotoSans-BlackItalic.ttf",
            Self::Bold => "fonts/NotoSans-Bold.ttf",
        }
    }
}

/// One font file.
#[derive(Clone)]
pub struct Font {
    bytes: Arc<[u8]>,
    units: f32,
    /// Height of capital letters in em.
    pub cap: f32,
    /// Kerning between plain letters, in em.
    pairs: HashMap<(char, char), f32>,
}

/// A letter ready for the atlas. Sizes are in em.
pub struct Letter {
    pub tile: Tile,
    /// Middle of the tile relative to the pen on the baseline, Y down.
    pub middle: Vec2,
    pub advance: f32,
}

impl Font {
    pub fn load(face: Face) -> Option<Self> {
        let path = asset_gen::assets_dir().join(face.file());
        let bytes: Arc<[u8]> = match std::fs::read(&path) {
            Ok(bytes) => bytes.into(),
            Err(error) => {
                error!("font {} is missing: {error}", path.display());
                return None;
            }
        };
        let parsed = ttf_parser::Face::parse(&bytes, 0).ok()?;
        let units = f32::from(parsed.units_per_em());
        let cap = parsed
            .capital_height()
            .map_or(0.714, |h| f32::from(h) / units);
        let pairs = kerning(&parsed, units);
        Some(Self {
            bytes,
            units,
            cap,
            pairs,
        })
    }

    pub fn kern(&self, left: char, right: char) -> f32 {
        self.pairs.get(&(left, right)).copied().unwrap_or(0.0)
    }

    /// Distance field of one letter. Letters the font does not have become its "missing" box.
    pub fn letter(&self, letter: char) -> Option<Letter> {
        let face = ttf_parser::Face::parse(&self.bytes, 0).ok()?;
        let id = face.glyph_index(letter).unwrap_or(GlyphId(0));
        let advance = f32::from(face.glyph_hor_advance(id).unwrap_or(0)) / self.units;
        let mut pen = Pen {
            scale: EM / self.units,
            ..default()
        };
        if face.outline_glyph(id, &mut pen).is_none() || pen.contours.is_empty() {
            // A space has a width and nothing to draw.
            return Some(Letter {
                tile: Tile::default(),
                middle: Vec2::ZERO,
                advance,
            });
        }
        let points = || pen.contours.iter().flatten();
        let lo = points().fold(Vec2::INFINITY, |a, p| a.min(*p)) - SPREAD;
        let hi = points().fold(Vec2::NEG_INFINITY, |a, p| a.max(*p)) + SPREAD;
        let (lo, hi) = (lo.floor(), hi.ceil());
        let tile = Tile::draw((hi - lo).as_uvec2(), SPREAD, |p| {
            // The outline runs the other way round because Y is flipped.
            contour_depth(&pen.contours, lo + p)
        });
        Some(Letter {
            tile,
            middle: (lo + hi) / 2.0 / EM,
            advance,
        })
    }
}

/// Collects a letter's outline as polygons, in texels with Y down.
#[derive(Default)]
struct Pen {
    scale: f32,
    contours: Vec<Vec<Vec2>>,
    at: Vec2,
}

impl Pen {
    fn place(&self, x: f32, y: f32) -> Vec2 {
        Vec2::new(x, -y) * self.scale
    }

    fn push(&mut self, p: Vec2) {
        self.at = p;
        if let Some(contour) = self.contours.last_mut() {
            contour.push(p);
        }
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(Vec::new());
        let p = self.place(x, y);
        self.push(p);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let p = self.place(x, y);
        self.push(p);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at, self.place(x1, y1), self.place(x, y));
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            self.push(a.lerp(b, t).lerp(b.lerp(c, t), t));
        }
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let (a, b, c, d) = (
            self.at,
            self.place(x1, y1),
            self.place(x2, y2),
            self.place(x, y),
        );
        for step in 1..=CURVE_STEPS {
            let t = step as f32 / CURVE_STEPS as f32;
            let (ab, bc, cd) = (a.lerp(b, t), b.lerp(c, t), c.lerp(d, t));
            self.push(ab.lerp(bc, t).lerp(bc.lerp(cd, t), t));
        }
    }

    fn close(&mut self) {}
}

/// Kerning of all pairs of printable ASCII letters, from the font's GPOS table.
fn kerning(face: &ttf_parser::Face, units: f32) -> HashMap<(char, char), f32> {
    let mut pairs = HashMap::default();
    let Some(gpos) = face.tables().gpos else {
        return pairs;
    };
    let kern = ttf_parser::Tag::from_bytes(b"kern");
    let mut lookups: Vec<u16> = gpos
        .features
        .into_iter()
        .filter(|feature| feature.tag == kern)
        .flat_map(|feature| feature.lookup_indices)
        .collect();
    lookups.sort_unstable();
    lookups.dedup();
    let letters: Vec<(char, GlyphId)> = (' '..='~')
        .filter_map(|c| Some((c, face.glyph_index(c)?)))
        .collect();
    let tables: Vec<PairAdjustment> = lookups
        .iter()
        .filter_map(|index| gpos.lookups.get(*index))
        .flat_map(|lookup| lookup.subtables.into_iter::<PositioningSubtable>())
        .filter_map(|table| match table {
            PositioningSubtable::Pair(pair) => Some(pair),
            _ => None,
        })
        .collect();
    for (left, first) in &letters {
        for (right, second) in &letters {
            // The first table that knows the pair decides.
            let shift = tables.iter().find_map(|table| {
                let row = table.coverage().get(*first)?;
                let (value, _) = match table {
                    PairAdjustment::Format1 { sets, .. } => sets.get(row)?.get(*second)?,
                    PairAdjustment::Format2 {
                        classes, matrix, ..
                    } => matrix.get((classes.0.get(*first), classes.1.get(*second)))?,
                };
                Some(f32::from(value.x_advance))
            });
            if let Some(shift) = shift.filter(|s| *s != 0.0) {
                pairs.insert((*left, *right), shift / units);
            }
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_have_shape_width_and_kerning() {
        let font = Font::load(Face::Display).expect("the font is in the repository");
        assert!((0.6..0.8).contains(&font.cap), "cap height {}", font.cap);
        let one = font.letter('1').unwrap();
        let eight = font.letter('8').unwrap();
        assert_eq!(one.advance, eight.advance, "numbers must not jump about");
        assert!(font.letter(' ').unwrap().tile.size == UVec2::ZERO);
        // The middle of an O is a hole, its rim is not.
        let o = font.letter('O').unwrap();
        let at = |x: f32, y: f32| {
            let p = (o.tile.size.as_vec2() * Vec2::new(x, y)).as_uvec2();
            o.tile.texels[(p.y * o.tile.size.x + p.x) as usize].to_f32()
        };
        assert!(at(0.5, 0.5) < 0.0 && at(0.02, 0.02) < 0.0);
        let row = (0..o.tile.size.x).filter(|x| at(*x as f32 / o.tile.size.x as f32, 0.5) > 0.0);
        assert!(row.count() > 10, "the stem of the O is missing");
        assert!(font.kern('A', 'V') < 0.0 || font.kern('T', 'o') < 0.0);
    }
}
