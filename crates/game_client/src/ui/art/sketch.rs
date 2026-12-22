//! A sheet of paper to draw [`Shape`]s on.

use super::Shape;
use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use tiny_skia::{
    BlendMode, FillRule, GradientStop, LinearGradient, Mask, Paint, Pixmap, Point, SpreadMode,
    Transform,
};

/// Image pixels per design pixel: a window 2160 high shows them one to one.
const DENSITY: f32 = 2.0;

/// Draws shapes on top of each other and turns the result into an [`Image`].
pub struct Sketch {
    pixels: Pixmap,
    /// Design pixels.
    size: Vec2,
    clip: Option<Mask>,
}

fn ink(color: Color) -> tiny_skia::Color {
    let c = color.to_srgba();
    tiny_skia::Color::from_rgba(
        c.red.clamp(0.0, 1.0),
        c.green.clamp(0.0, 1.0),
        c.blue.clamp(0.0, 1.0),
        c.alpha.clamp(0.0, 1.0),
    )
    .unwrap_or(tiny_skia::Color::BLACK)
}

impl Sketch {
    /// An empty, see-through sheet of this many design pixels.
    pub fn new(size: Vec2) -> Self {
        let size = size.max(Vec2::ONE).ceil();
        let (w, h) = ((size.x * DENSITY) as u32, (size.y * DENSITY) as u32);
        // Only fails for sizes of zero or beyond 32 bits.
        let pixels = Pixmap::new(w.clamp(1, 8192), h.clamp(1, 8192))
            .or_else(|| Pixmap::new(1, 1))
            .expect("a sheet of one pixel always fits");
        Self {
            pixels,
            size,
            clip: None,
        }
    }

    pub fn size(&self) -> Vec2 {
        self.size
    }

    fn paint(&mut self, shape: &Shape, paint: &Paint) {
        if let Some(path) = &shape.0 {
            self.pixels.fill_path(
                path,
                paint,
                FillRule::Winding,
                Transform::from_scale(DENSITY, DENSITY),
                self.clip.as_ref(),
            );
        }
    }

    pub fn fill(&mut self, shape: &Shape, color: Color) {
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color(ink(color));
        self.paint(shape, &paint);
    }

    /// Fills with a vertical gradient over the height of the shape.
    pub fn fade(&mut self, shape: &Shape, top: Color, bottom: Color) {
        let bounds = shape.bounds();
        let shader = LinearGradient::new(
            Point::from_xy(0.0, bounds.min.y),
            Point::from_xy(0.0, bounds.max.y.max(bounds.min.y + 1.0)),
            vec![
                GradientStop::new(0.0, ink(top)),
                GradientStop::new(1.0, ink(bottom)),
            ],
            SpreadMode::Pad,
            Transform::identity(),
        );
        if let Some(shader) = shader {
            self.paint(
                shape,
                &Paint {
                    shader,
                    anti_alias: true,
                    ..Paint::default()
                },
            );
        }
    }

    /// Fills and cuts holes in turn: `(shape, true)` adds white, `(shape, false)` takes away.
    pub fn cut_outs(&mut self, parts: &[(Shape, bool)]) {
        for (shape, solid) in parts {
            let mut paint = Paint {
                anti_alias: true,
                ..Paint::default()
            };
            paint.set_color(tiny_skia::Color::WHITE);
            if !solid {
                paint.blend_mode = BlendMode::DestinationOut;
            }
            self.paint(shape, &paint);
        }
    }

    /// Everything `draw` does stays inside `shape`.
    pub fn inside(&mut self, shape: &Shape, draw: impl FnOnce(&mut Self)) {
        let mask = Mask::new(self.pixels.width(), self.pixels.height());
        if let (Some(mut mask), Some(path)) = (mask, &shape.0) {
            mask.fill_path(
                path,
                FillRule::Winding,
                true,
                Transform::from_scale(DENSITY, DENSITY),
            );
            let before = self.clip.replace(mask);
            draw(self);
            self.clip = before;
        }
    }

    /// The finished picture, with mipmaps. `rim` is the colour at its outer edge: see-through
    /// pixels take it, so that filtering leaves no dark fringe.
    pub fn finish(self, rim: Color) -> Image {
        let (width, height) = (self.pixels.width(), self.pixels.height());
        // Premultiplied sRGB, as tiny-skia blends. Averaging it is right for a flat-coloured
        // picture and keeps the edges clean.
        let mut level: Vec<[f32; 4]> = self
            .pixels
            .pixels()
            .iter()
            .map(|p| [p.red(), p.green(), p.blue(), p.alpha()].map(|v| f32::from(v) / 255.0))
            .collect();
        let rim = rim.to_srgba();
        let rim = [rim.red, rim.green, rim.blue];
        let levels = 32 - width.max(height).leading_zeros();
        let mut data = Vec::with_capacity((width * height * 4) as usize * 4 / 3 + 64);
        let (mut w, mut h) = (width as usize, height as usize);
        for step in 0..levels {
            if step > 0 {
                (level, w, h) = halve(&level, w, h);
            }
            for [r, g, b, a] in &level {
                let straight = |c: f32, rim: f32| {
                    if *a > 0.004 { c / a } else { rim }
                };
                let byte = |v: f32| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                data.extend([
                    byte(straight(*r, rim[0])),
                    byte(straight(*g, rim[1])),
                    byte(straight(*b, rim[2])),
                    byte(*a),
                ]);
            }
        }
        let mut image = Image::new_uninit(
            Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        );
        image.texture_descriptor.mip_level_count = levels;
        image.data = Some(data);
        image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            mipmap_filter: ImageFilterMode::Linear,
            ..ImageSamplerDescriptor::linear()
        });
        image
    }
}

/// The next smaller mip level: averages of two by two pixels.
fn halve(from: &[[f32; 4]], w: usize, h: usize) -> (Vec<[f32; 4]>, usize, usize) {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let mut to = Vec::with_capacity(nw * nh);
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let p = from[(y * 2 + dy).min(h - 1) * w + (x * 2 + dx).min(w - 1)];
                for (s, v) in sum.iter_mut().zip(p) {
                    *s += v * 0.25;
                }
            }
            to.push(sum);
        }
    }
    (to, nw, nh)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::Face;

    #[test]
    fn a_finished_sketch_has_all_its_mip_levels() {
        let mut sketch = Sketch::new(Vec2::new(33.0, 10.0));
        sketch.fill(&Shape::circle(Vec2::splat(5.0), 4.0), Color::WHITE);
        let image = sketch.finish(Color::BLACK);
        let descriptor = &image.texture_descriptor;
        assert_eq!((descriptor.size.width, descriptor.size.height), (66, 20));
        let mut expected = 0;
        let (mut w, mut h) = (66, 20);
        for _ in 0..descriptor.mip_level_count {
            expected += w * h * 4;
            (w, h) = ((w / 2).max(1), (h / 2).max(1));
        }
        assert_eq!((w, h), (1, 1));
        assert_eq!(image.data.map(|d| d.len()), Some(expected));
    }

    #[test]
    fn letters_have_outlines_that_can_grow() {
        let text = Shape::text("64", Face::Display, 100.0);
        let bounds = text.bounds();
        assert!(
            bounds.width() > 60.0 && bounds.height() > 50.0,
            "{bounds:?}"
        );
        let grown = text.grown(10.0).bounds();
        assert!(
            (grown.width() - bounds.width() - 20.0).abs() < 2.0,
            "{grown:?}"
        );
    }
}
