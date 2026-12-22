//! Letters as outlines, from the fonts in `assets/fonts`.

use std::sync::OnceLock;
use tiny_skia::{Path, PathBuilder};
use ttf_parser::gpos::{PairAdjustment, PositioningSubtable};
use ttf_parser::{Face, GlyphId, OutlineBuilder};

/// The typefaces prints are set in. Noto by Google, Open Font License, see `assets/fonts/OFL.txt`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Font {
    Regular,
    Bold,
    Black,
    BlackItalic,
    /// Heavy with serifs.
    Serif,
}

macro_rules! font_file {
    ($name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../assets/fonts/",
            $name
        ))
    };
}

impl Font {
    fn face(self) -> &'static Face<'static> {
        static FACES: [OnceLock<Face<'static>>; 5] = [const { OnceLock::new() }; 5];
        FACES[self as usize].get_or_init(|| {
            let data: &'static [u8] = match self {
                Self::Regular => font_file!("NotoSans-Regular.ttf"),
                Self::Bold => font_file!("NotoSans-Bold.ttf"),
                Self::Black => font_file!("NotoSans-Black.ttf"),
                Self::BlackItalic => font_file!("NotoSans-BlackItalic.ttf"),
                Self::Serif => font_file!("NotoSerif-Black.ttf"),
            };
            Face::parse(data, 0).expect("the fonts in the repository are valid")
        })
    }

    /// Height of a capital letter, in units of the font size.
    pub fn capital_height(self) -> f32 {
        let face = self.face();
        let height = face.capital_height().unwrap_or(714);
        f32::from(height) / f32::from(face.units_per_em())
    }

    /// Outline of one letter with its foot on the origin, y down, font size 1. `None` for blanks.
    pub fn glyph(self, letter: char) -> Option<Path> {
        self.line(&letter.to_string(), 0.0).map(|l| l.path)
    }

    /// Outlines of a line of text that starts at the origin, y down, font size 1. `spacing` is added
    /// after every letter. `None` if there is nothing to see.
    pub fn line(self, text: &str, spacing: f32) -> Option<Line> {
        let face = self.face();
        let em = 1.0 / f32::from(face.units_per_em());
        let mut pen = Pen {
            path: PathBuilder::new(),
            x: 0.0,
            em,
        };
        let mut last: Option<GlyphId> = None;
        let mut width = 0.0;
        for letter in text.chars() {
            let glyph = face.glyph_index(letter).unwrap_or(GlyphId(0));
            if let Some(last) = last {
                pen.x += kerning(face, last, glyph) * em;
            }
            face.outline_glyph(glyph, &mut pen);
            pen.x += f32::from(face.glyph_hor_advance(glyph).unwrap_or(500)) * em;
            width = pen.x;
            pen.x += spacing;
            last = Some(glyph);
        }
        Some(Line {
            path: pen.path.finish()?,
            width,
        })
    }
}

/// A set line of text.
pub struct Line {
    pub path: Path,
    pub width: f32,
}

/// How much closer (negative) two letters stand, in font units.
fn kerning(face: &Face, a: GlyphId, b: GlyphId) -> f32 {
    let Some(table) = face.tables().gpos else {
        return 0.0;
    };
    for lookup in table.lookups {
        for subtable in lookup.subtables.into_iter::<PositioningSubtable>() {
            let PositioningSubtable::Pair(pair) = subtable else {
                continue;
            };
            let Some(index) = pair.coverage().get(a) else {
                continue;
            };
            let found = match pair {
                PairAdjustment::Format1 { sets, .. } => sets.get(index).and_then(|s| s.get(b)),
                PairAdjustment::Format2 {
                    classes, matrix, ..
                } => matrix.get((classes.0.get(a), classes.1.get(b))),
            };
            if let Some((first, _)) = found
                && first.x_advance != 0
            {
                return f32::from(first.x_advance);
            }
        }
    }
    0.0
}

struct Pen {
    path: PathBuilder,
    x: f32,
    em: f32,
}

impl Pen {
    fn map(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.em, -y * self.em)
    }
}

impl OutlineBuilder for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.map(x, y);
        self.path.move_to(x, y);
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.map(x, y);
        self.path.line_to(x, y);
    }

    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        let ((x1, y1), (x, y)) = (self.map(x1, y1), self.map(x, y));
        self.path.quad_to(x1, y1, x, y);
    }

    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        let ((x1, y1), (x2, y2), (x, y)) = (self.map(x1, y1), self.map(x2, y2), self.map(x, y));
        self.path.cubic_to(x1, y1, x2, y2, x, y);
    }

    fn close(&mut self) {
        self.path.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_stand_on_the_baseline() {
        let b = Font::Bold.glyph('H').unwrap().bounds();
        assert!(b.bottom().abs() < 0.01 && (b.top() + Font::Bold.capital_height()).abs() < 0.02);
    }

    #[test]
    fn close_pairs_are_kerned() {
        let width = |t: &str| Font::Bold.line(t, 0.0).unwrap().width;
        assert!(width("AV") < width("A") + width("V") - 0.01);
        assert!((width("HH") - 2.0 * width("H")).abs() < 0.002);
    }
}
