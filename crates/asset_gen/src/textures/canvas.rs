//! Drawing prints: shapes and letters in centimetres, with crisp edges at any resolution.
//!
//! x runs right and y runs down, like the texture. A canvas with as many pixels per centimetre as the
//! texture has texels can be read texel by texel.

use super::color;
use super::text::Font;
use std::sync::OnceLock;
use tiny_skia::{
    BlendMode, Color, FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, Rect,
    Stroke, StrokeDash, Transform,
};

/// A sheet to draw on. Colours are given as `0xRRGGBB` (sRGB).
pub struct Canvas {
    map: Pixmap,
    /// Size in centimetres.
    size: [f32; 2],
    /// Pixels per centimetre.
    density: f32,
    /// From the current drawing space to centimetres on the sheet.
    place: Transform,
    /// Shapes that leave the sheet on one side come back on the other one.
    wrap: bool,
    mask: Option<Mask>,
    /// What to go back to, see [`Canvas::enter`].
    outside: Vec<(Transform, Option<Mask>)>,
}

/// Where a text sits relative to its anchor point.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Centre,
    Right,
}

/// How a text looks.
#[derive(Clone, Copy, Debug)]
pub struct Type {
    pub font: Font,
    /// Height of a capital letter in centimetres. Easier to plan a print with than the font size.
    pub capital: f32,
    pub align: Align,
    /// Extra space between letters, in capital heights.
    pub spacing: f32,
}

impl Type {
    pub const fn new(font: Font, capital: f32) -> Self {
        Self {
            font,
            capital,
            align: Align::Centre,
            spacing: 0.0,
        }
    }

    pub const fn left(mut self) -> Self {
        self.align = Align::Left;
        self
    }

    pub const fn right(mut self) -> Self {
        self.align = Align::Right;
        self
    }

    pub const fn spaced(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }
}

fn paint(rgb: u32, alpha: f32) -> Paint<'static> {
    let [_, r, g, b] = rgb.to_be_bytes();
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    let part = |c: u8| f32::from(c) / 255.0;
    if let Some(c) = Color::from_rgba(part(r), part(g), part(b), alpha.clamp(0.0, 1.0)) {
        paint.set_color(c);
    }
    paint
}

impl Canvas {
    /// An empty, transparent sheet.
    pub fn new(size: [f32; 2], density: f32) -> Self {
        let pixels = size.map(|s| ((s * density).round() as u32).max(1));
        Self {
            map: Pixmap::new(pixels[0], pixels[1]).expect("a sheet has at least one pixel"),
            size,
            density,
            place: Transform::identity(),
            wrap: false,
            mask: None,
            outside: Vec::new(),
        }
    }

    /// A sheet of coloured paper.
    pub fn paper(size: [f32; 2], density: f32, rgb: u32) -> Self {
        let mut canvas = Self::new(size, density);
        let [_, r, g, b] = rgb.to_be_bytes();
        canvas.map.fill(Color::from_rgba8(r, g, b, 255));
        canvas
    }

    /// Lets shapes that leave one side come back on the other one, for tiling prints.
    pub fn wrapping(mut self) -> Self {
        self.wrap = true;
        self
    }

    pub fn size(&self) -> [f32; 2] {
        self.size
    }

    /// Draws with the origin moved to `at`, turned clockwise by `degrees` and scaled.
    pub fn at(&mut self, at: [f32; 2], degrees: f32, scale: f32, draw: impl FnOnce(&mut Self)) {
        let before = self.place;
        self.place = before
            .pre_translate(at[0], at[1])
            .pre_rotate(degrees)
            .pre_scale(scale, scale);
        draw(self);
        self.place = before;
    }

    /// Moves the origin and clips to a shape there until [`leave`](Self::leave): like
    /// [`at`](Self::at) and [`inside`](Self::inside) together, for several canvases at once.
    pub fn enter(&mut self, at: [f32; 2], shape: &Path) {
        self.outside.push((self.place, self.mask.clone()));
        self.place = self.place.pre_translate(at[0], at[1]);
        self.mask = Some(self.clip(shape));
    }

    /// Undoes the last [`enter`](Self::enter).
    pub fn leave(&mut self) {
        if let Some((place, mask)) = self.outside.pop() {
            self.place = place;
            self.mask = mask;
        }
    }

    /// Draws only inside a shape.
    pub fn inside(&mut self, shape: &Path, draw: impl FnOnce(&mut Self)) {
        let mask = self.clip(shape);
        let before = self.mask.replace(mask);
        draw(self);
        self.mask = before;
    }

    /// A mask of a shape at the current place, inside the mask that is there already.
    fn clip(&self, shape: &Path) -> Mask {
        let mut mask =
            Mask::new(self.map.width(), self.map.height()).expect("the sheet has a size");
        let to_pixels = self.place.post_scale(self.density, self.density);
        mask.fill_path(shape, FillRule::Winding, true, to_pixels);
        if let Some(outer) = &self.mask {
            for (m, o) in mask.data_mut().iter_mut().zip(outer.data()) {
                *m = (u16::from(*m) * u16::from(*o) / 255) as u8;
            }
        }
        mask
    }

    fn draw(
        &mut self,
        path: &Path,
        reach: f32,
        mut each: impl FnMut(&mut Pixmap, Transform, Option<&Mask>),
    ) {
        let scale = self.density;
        if !self.wrap {
            each(
                &mut self.map,
                self.place.post_scale(scale, scale),
                self.mask.as_ref(),
            );
            return;
        }
        let Some(bounds) = path.bounds().transform(self.place) else {
            return;
        };
        let (sx, sy) = self.place.get_scale();
        let reach = reach * sx.max(sy) + 2.0 / scale;
        let turns = |lo: f32, hi: f32, size: f32| {
            let first = -((hi + reach) / size).floor() as i32;
            let last = -((lo - reach) / size).floor() as i32;
            first..=last
        };
        for j in turns(bounds.top(), bounds.bottom(), self.size[1]) {
            for i in turns(bounds.left(), bounds.right(), self.size[0]) {
                let shift = [i as f32 * self.size[0], j as f32 * self.size[1]];
                let place = self.place.post_translate(shift[0], shift[1]);
                each(
                    &mut self.map,
                    place.post_scale(scale, scale),
                    self.mask.as_ref(),
                );
            }
        }
    }

    pub fn fill(&mut self, path: &Path, rgb: u32) {
        self.fill_alpha(path, rgb, 1.0);
    }

    pub fn fill_alpha(&mut self, path: &Path, rgb: u32, alpha: f32) {
        let paint = paint(rgb, alpha);
        self.draw(path, 0.0, |map, place, mask| {
            map.fill_path(path, &paint, FillRule::Winding, place, mask);
        });
    }

    /// Cuts a shape out of what is there.
    pub fn erase(&mut self, path: &Path) {
        let mut paint = paint(0, 1.0);
        paint.blend_mode = BlendMode::Clear;
        self.draw(path, 0.0, |map, place, mask| {
            map.fill_path(path, &paint, FillRule::Winding, place, mask);
        });
    }

    pub fn stroke(&mut self, path: &Path, width: f32, rgb: u32) {
        self.stroke_alpha(path, width, rgb, 1.0);
    }

    pub fn stroke_alpha(&mut self, path: &Path, width: f32, rgb: u32, alpha: f32) {
        self.stroke_with(path, rgb, alpha, &pen(width));
    }

    /// A line of dashes of length `on` with gaps of length `off`.
    pub fn dashes(&mut self, path: &Path, width: f32, on: f32, off: f32, rgb: u32) {
        let stroke = Stroke {
            dash: StrokeDash::new(vec![on, off], 0.0),
            ..pen(width)
        };
        self.stroke_with(path, rgb, 1.0, &stroke);
    }

    fn stroke_with(&mut self, path: &Path, rgb: u32, alpha: f32, stroke: &Stroke) {
        let paint = paint(rgb, alpha);
        self.draw(path, stroke.width, |map, place, mask| {
            map.stroke_path(path, &paint, stroke, place, mask);
        });
    }

    /// Writes a line of text. `at` is the anchor on the baseline.
    pub fn text(&mut self, text: &str, style: Type, at: [f32; 2], rgb: u32) {
        if let Some(path) = lettering(text, style, at) {
            self.fill(&path, rgb);
        }
    }

    /// Linear colour and coverage of a pixel. Pixels beyond the edge come from the other side.
    #[inline]
    pub fn ink(&self, x: usize, y: usize) -> [f32; 4] {
        static TABLE: OnceLock<[f32; 256]> = OnceLock::new();
        let table =
            TABLE.get_or_init(|| std::array::from_fn(|i| color::to_linear(i as f32 / 255.0)));
        let (w, h) = (self.map.width() as usize, self.map.height() as usize);
        // Nearly every pixel that is asked for lies on the sheet, and divisions are slow.
        let x = if x < w { x } else { x % w };
        let y = if y < h { y } else { y % h };
        let p = self.map.pixels()[y * w + x];
        if p.alpha() == 0 {
            return [0.0; 4];
        }
        let p = p.demultiply();
        [
            table[usize::from(p.red())],
            table[usize::from(p.green())],
            table[usize::from(p.blue())],
            f32::from(p.alpha()) / 255.0,
        ]
    }

    /// Colour of an opaque sheet at a pixel.
    #[inline]
    pub fn color(&self, x: usize, y: usize) -> [f32; 3] {
        let [r, g, b, _] = self.ink(x, y);
        [r, g, b]
    }

    /// Width and height in pixels.
    pub fn pixels(&self) -> [usize; 2] {
        [self.map.width() as usize, self.map.height() as usize]
    }
}

fn pen(width: f32) -> Stroke {
    Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

/// The outline of a line of text.
pub fn lettering(text: &str, style: Type, at: [f32; 2]) -> Option<Path> {
    let size = style.capital / style.font.capital_height();
    let line = style
        .font
        .line(text, style.spacing * style.capital / size)?;
    let start = match style.align {
        Align::Left => 0.0,
        Align::Centre => -0.5 * line.width,
        Align::Right => -line.width,
    };
    line.path.transform(
        Transform::from_translate(at[0], at[1])
            .pre_scale(size, size)
            .pre_translate(start, 0.0),
    )
}

/// Width of a line of text in centimetres.
pub fn text_width(text: &str, style: Type) -> f32 {
    let size = style.capital / style.font.capital_height();
    style
        .font
        .line(text, style.spacing * style.capital / size)
        .map_or(0.0, |l| l.width * size)
}

/// Shapes. Centres and sizes in centimetres.
pub mod shape {
    use super::{Path, PathBuilder, Rect};
    use std::f32::consts::TAU;

    fn finish(b: PathBuilder) -> Path {
        // Only a shape without any point is refused.
        b.finish().unwrap_or_else(|| PathBuilder::from_rect(tiny()))
    }

    fn tiny() -> Rect {
        Rect::from_xywh(0.0, 0.0, 1e-4, 1e-4).expect("a valid rectangle")
    }

    pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Path {
        PathBuilder::from_rect(Rect::from_xywh(x, y, w, h).unwrap_or_else(tiny))
    }

    /// A rectangle around a centre with rounded corners.
    pub fn plate(cx: f32, cy: f32, w: f32, h: f32, r: f32) -> Path {
        let (x0, y0, x1, y1) = (cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
        let r = r.min(w / 2.0).min(h / 2.0);
        // Distance of the control points for a quarter circle.
        let k = r * 0.5523;
        let mut b = PathBuilder::new();
        b.move_to(x0 + r, y0);
        b.line_to(x1 - r, y0);
        b.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
        b.line_to(x1, y1 - r);
        b.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
        b.line_to(x0 + r, y1);
        b.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
        b.line_to(x0, y0 + r);
        b.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
        b.close();
        finish(b)
    }

    pub fn circle(cx: f32, cy: f32, r: f32) -> Path {
        ellipse(cx, cy, r, r)
    }

    pub fn ellipse(cx: f32, cy: f32, rx: f32, ry: f32) -> Path {
        let mut b = PathBuilder::new();
        if let Some(r) = Rect::from_xywh(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry) {
            b.push_oval(r);
        }
        finish(b)
    }

    /// Straight lines through all points.
    pub fn line(points: &[[f32; 2]]) -> Path {
        let mut b = PathBuilder::new();
        for (i, p) in points.iter().enumerate() {
            if i == 0 {
                b.move_to(p[0], p[1]);
            } else {
                b.line_to(p[0], p[1]);
            }
        }
        finish(b)
    }

    pub fn polygon(points: &[[f32; 2]]) -> Path {
        let mut b = PathBuilder::new();
        for (i, p) in points.iter().enumerate() {
            if i == 0 {
                b.move_to(p[0], p[1]);
            } else {
                b.line_to(p[0], p[1]);
            }
        }
        b.close();
        finish(b)
    }

    /// A smooth line through all points; `closed` joins the end to the start.
    pub fn curve(points: &[[f32; 2]], closed: bool) -> Path {
        let n = points.len() as i32;
        let get = |i: i32| {
            let i = if closed {
                i.rem_euclid(n)
            } else {
                i.clamp(0, n - 1)
            };
            points[i as usize]
        };
        let mut b = PathBuilder::new();
        if n > 1 {
            b.move_to(points[0][0], points[0][1]);
            for i in 0..if closed { n } else { n - 1 } {
                let (a, p, q, z) = (get(i - 1), get(i), get(i + 1), get(i + 2));
                b.cubic_to(
                    p[0] + (q[0] - a[0]) / 6.0,
                    p[1] + (q[1] - a[1]) / 6.0,
                    q[0] - (z[0] - p[0]) / 6.0,
                    q[1] - (z[1] - p[1]) / 6.0,
                    q[0],
                    q[1],
                );
            }
            if closed {
                b.close();
            }
        }
        finish(b)
    }

    /// A star or, with `inner` equal to `outer`, a regular polygon with twice the corners. The first
    /// point is at the top.
    pub fn star(cx: f32, cy: f32, outer: f32, inner: f32, points: usize) -> Path {
        let corners: Vec<[f32; 2]> = (0..2 * points)
            .map(|i| {
                let r = if i % 2 == 0 { outer } else { inner };
                let a = i as f32 / (2 * points) as f32 * TAU;
                [cx + r * a.sin(), cy - r * a.cos()]
            })
            .collect();
        polygon(&corners)
    }

    /// Part of a circle line, angles in degrees clockwise from the top.
    pub fn arc(cx: f32, cy: f32, r: f32, from: f32, to: f32) -> Path {
        let steps = (((to - from).abs() / 8.0).ceil() as usize).max(2);
        let points: Vec<[f32; 2]> = (0..=steps)
            .map(|i| {
                let a = (from + (to - from) * i as f32 / steps as f32).to_radians();
                [cx + r * a.sin(), cy - r * a.cos()]
            })
            .collect();
        curve(&points, false)
    }

    /// Several shapes as one. Shapes inside others stay filled.
    pub fn all(paths: &[Path]) -> Path {
        let mut b = PathBuilder::new();
        for p in paths {
            b.push_path(p);
        }
        finish(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shape_over_the_edge_comes_back() {
        let mut c = Canvas::paper([4.0, 4.0], 16.0, 0x000000).wrapping();
        c.fill(&shape::circle(0.0, 2.0, 1.0), 0xffffff);
        assert!(c.color(2, 32)[0] > 0.9);
        assert!(c.color(61, 32)[0] > 0.9);
        assert!(c.color(32, 32)[0] < 0.1);
    }

    #[test]
    fn text_has_the_asked_height_and_place() {
        let mut c = Canvas::new([10.0, 4.0], 40.0);
        c.text("HE", Type::new(Font::Bold, 2.0), [5.0, 3.0], 0xffffff);
        let [w, h] = c.pixels();
        let rows: Vec<usize> = (0..h)
            .filter(|y| (0..w).any(|x| c.ink(x, *y)[3] > 0.5))
            .collect();
        let (top, bottom) = (rows[0] as f32 / 40.0, rows[rows.len() - 1] as f32 / 40.0);
        assert!(
            (top - 1.0).abs() < 0.1 && (bottom - 3.0).abs() < 0.1,
            "{top} {bottom}"
        );
        let columns: Vec<usize> = (0..w)
            .filter(|x| (0..h).any(|y| c.ink(*x, y)[3] > 0.5))
            .collect();
        let middle = (columns[0] + columns[columns.len() - 1]) as f32 / 80.0;
        assert!((middle - 5.0).abs() < 0.2, "{middle}");
    }
}
