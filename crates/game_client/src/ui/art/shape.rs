//! Outlines: circles, polygons, letters, and what can be made from them.

use crate::ui::theme::{Face, font_bytes};
use bevy::math::{Rect, Vec2};
use swash::FontRef;
use swash::scale::ScaleContext;
use swash::shape::ShapeContext;
use swash::text::Script;
use swash::zeno::{Command, PathData};
use tiny_skia::{LineCap, LineJoin, Path, PathBuilder, Stroke, Transform};

/// An outline in design pixels, `y` down. Overlapping parts count as one.
#[derive(Clone, Debug, Default)]
pub struct Shape(pub(super) Option<Path>);

/// How finely curves are cut up when an outline is grown.
const CURVE_DETAIL: f32 = 4.0;

impl Shape {
    fn built(draw: impl FnOnce(&mut PathBuilder)) -> Self {
        let mut path = PathBuilder::new();
        draw(&mut path);
        Self(path.finish())
    }

    /// A rectangle with round corners.
    pub fn block(at: Vec2, size: Vec2, radius: f32) -> Self {
        let r = radius.min(size.x / 2.0).min(size.y / 2.0);
        // A quarter circle as one cubic.
        const K: f32 = 0.447_715_3;
        let (x0, y0, x1, y1) = (at.x, at.y, at.x + size.x, at.y + size.y);
        Self::built(|p| {
            p.move_to(x0 + r, y0);
            p.line_to(x1 - r, y0);
            p.cubic_to(x1 - r * K, y0, x1, y0 + r * K, x1, y0 + r);
            p.line_to(x1, y1 - r);
            p.cubic_to(x1, y1 - r * K, x1 - r * K, y1, x1 - r, y1);
            p.line_to(x0 + r, y1);
            p.cubic_to(x0 + r * K, y1, x0, y1 - r * K, x0, y1 - r);
            p.line_to(x0, y0 + r);
            p.cubic_to(x0, y0 + r * K, x0 + r * K, y0, x0 + r, y0);
            p.close();
        })
    }

    pub fn circle(center: Vec2, radius: f32) -> Self {
        Self::built(|p| p.push_circle(center.x, center.y, radius))
    }

    pub fn polygon(points: &[Vec2]) -> Self {
        Self::built(|p| {
            for (i, point) in points.iter().enumerate() {
                if i == 0 {
                    p.move_to(point.x, point.y);
                } else {
                    p.line_to(point.x, point.y);
                }
            }
            p.close();
        })
    }

    /// A star with its first point up.
    pub fn star(center: Vec2, outer: f32, inner: f32, points: usize) -> Self {
        let corners: Vec<Vec2> = (0..points * 2)
            .map(|i| {
                let angle = i as f32 * std::f32::consts::PI / points as f32;
                let reach = if i % 2 == 0 { outer } else { inner };
                center + Vec2::new(angle.sin(), -angle.cos()) * reach
            })
            .collect();
        Self::polygon(&corners)
    }

    /// A line of this width through the points, with round ends.
    pub fn line(points: &[Vec2], width: f32) -> Self {
        let open = Self::built(|p| {
            for (i, point) in points.iter().enumerate() {
                if i == 0 {
                    p.move_to(point.x, point.y);
                } else {
                    p.line_to(point.x, point.y);
                }
            }
        });
        Self(
            open.0
                .and_then(|path| path.stroke(&pen(width), CURVE_DETAIL)),
        )
    }

    /// Part of a ring. Angles in degrees, clockwise, 0 is up.
    pub fn arc(center: Vec2, radius: f32, from: f32, to: f32, width: f32) -> Self {
        let steps = ((to - from).abs() / 6.0).ceil().max(2.0) as usize;
        let points: Vec<Vec2> = (0..=steps)
            .map(|i| {
                let angle = (from + (to - from) * i as f32 / steps as f32).to_radians();
                center + Vec2::new(angle.sin(), -angle.cos()) * radius
            })
            .collect();
        Self::line(&points, width)
    }

    /// Letters with the start of their baseline at the origin.
    pub fn text(text: &str, face: Face, size: f32) -> Self {
        let mut all = Self::default();
        for letter in Self::letters(text, face, size) {
            all = all.and(letter);
        }
        all
    }

    /// Like [`text`](Self::text), one shape per letter, already in its place.
    pub fn letters(text: &str, face: Face, size: f32) -> Vec<Self> {
        let Some(font) = FontRef::from_index(font_bytes(face), 0) else {
            return Vec::new();
        };
        let mut placed = Vec::new();
        let mut pen = 0.0;
        let mut context = ShapeContext::new();
        let mut shaper = context
            .builder(font)
            .script(Script::Latin)
            .size(size)
            .build();
        shaper.add_str(text);
        shaper.shape_with(|cluster| {
            for glyph in cluster.glyphs {
                placed.push((glyph.id, Vec2::new(pen + glyph.x, -glyph.y)));
                pen += glyph.advance;
            }
        });
        let mut context = ScaleContext::new();
        let mut scaler = context.builder(font).size(size).hint(false).build();
        placed
            .into_iter()
            .filter_map(|(id, at)| {
                let outline = scaler.scale_outline(id)?;
                let shape = Self::built(|path| {
                    for command in outline.path().commands() {
                        let p = |v: swash::zeno::Point| (at.x + v.x, at.y - v.y);
                        match command {
                            Command::MoveTo(a) => path.move_to(p(a).0, p(a).1),
                            Command::LineTo(a) => path.line_to(p(a).0, p(a).1),
                            Command::QuadTo(a, b) => {
                                path.quad_to(p(a).0, p(a).1, p(b).0, p(b).1);
                            }
                            Command::CurveTo(a, b, c) => {
                                path.cubic_to(p(a).0, p(a).1, p(b).0, p(b).1, p(c).0, p(c).1);
                            }
                            Command::Close => path.close(),
                        }
                    }
                });
                shape.0.is_some().then_some(shape)
            })
            .collect()
    }

    /// Both shapes together.
    pub fn and(self, other: Self) -> Self {
        match (self.0, other.0) {
            (Some(a), Some(b)) => Self::built(|p| {
                p.push_path(&a);
                p.push_path(&b);
            }),
            (a, b) => Self(a.or(b)),
        }
    }

    fn mapped(self, by: Transform) -> Self {
        Self(self.0.and_then(|p| p.transform(by)))
    }

    pub fn moved(self, by: Vec2) -> Self {
        self.mapped(Transform::from_translate(by.x, by.y))
    }

    /// Turned clockwise around a point, in degrees.
    pub fn turned(self, degrees: f32, around: Vec2) -> Self {
        self.mapped(Transform::from_rotate_at(degrees, around.x, around.y))
    }

    pub fn scaled(self, by: Vec2) -> Self {
        self.mapped(Transform::from_scale(by.x, by.y))
    }

    /// The shape with `by` more on every side and round corners.
    pub fn grown(&self, by: f32) -> Self {
        let rim = self
            .0
            .as_ref()
            .and_then(|p| p.stroke(&pen(by * 2.0), CURVE_DETAIL));
        self.clone().and(Self(rim))
    }

    /// The smallest box around it.
    pub fn bounds(&self) -> Rect {
        self.0
            .as_ref()
            .and_then(Path::compute_tight_bounds)
            .map_or(Rect::default(), |b| {
                Rect::new(b.left(), b.top(), b.right(), b.bottom())
            })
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
