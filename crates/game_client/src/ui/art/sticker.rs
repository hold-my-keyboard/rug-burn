//! Lettering as die-cut stickers: coloured letters, an ink line round them, a paper rim, and a
//! thick dark edge below.

use super::{Shape, Sketch};
use crate::ui::theme::{Face, color};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

/// Pictures kept for lettering that is not on screen any more.
const KEEP: usize = 48;

/// Colours and rims of a sticker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum StickerStyle {
    /// Yellow to orange with a paper rim: titles.
    #[default]
    Title,
    /// Paper-white with an ink rim only: secondary titles on the 3D scene.
    Paper,
    /// Red with a paper rim: defeat, danger.
    Alarm,
    /// Mint with a paper rim: success.
    Mint,
    /// Blue with a paper rim.
    Blue,
}

/// Measures of [`die_cut`], in design pixels.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub top: Color,
    pub bottom: Color,
    /// Ink line round the shape.
    pub line: f32,
    /// Paper rim round that. 0 = none.
    pub rim: f32,
    /// Thickness of the edge below.
    pub depth: f32,
}

impl StickerStyle {
    /// Proportions for letters of this size.
    fn cut(self, size: f32) -> Cut {
        let (top, bottom) = match self {
            Self::Title => (Color::srgb(1.0, 0.86, 0.24), color::ORANGE),
            Self::Paper => (color::WHITE, Color::srgb(1.0, 0.92, 0.74)),
            Self::Alarm => (Color::srgb(1.0, 0.42, 0.32), color::RED),
            Self::Mint => (Color::srgb(0.42, 0.93, 0.76), color::MINT),
            Self::Blue => (color::BLUE_LIT, color::BLUE),
        };
        Cut {
            top,
            bottom,
            line: (size * 0.055).max(2.5),
            rim: if self == Self::Paper {
                0.0
            } else {
                size * 0.05
            },
            depth: (size * 0.07).max(3.0),
        }
    }
}

/// Room a sticker needs on each side beyond its letters.
fn margin(cut: &Cut) -> f32 {
    let outer = if cut.rim > 0.0 { cut.line * 0.6 } else { 0.0 };
    cut.line + cut.rim + outer + 2.0
}

/// Draws a shape as a sticker.
pub fn die_cut(sketch: &mut Sketch, shape: &Shape, cut: &Cut) {
    let outer = if cut.rim > 0.0 {
        shape.grown(cut.line + cut.rim + cut.line * 0.6)
    } else {
        shape.grown(cut.line)
    };
    // The edge: the outline pushed down step by step.
    let steps = cut.depth.ceil().max(1.0) as u32;
    for step in (0..=steps).rev() {
        let down = cut.depth * step as f32 / steps as f32;
        sketch.fill(&outer.clone().moved(Vec2::new(0.0, down)), color::INK);
    }
    if cut.rim > 0.0 {
        sketch.fill(&shape.grown(cut.line + cut.rim), color::PAPER);
        sketch.fill(&shape.grown(cut.line), color::INK);
    }
    sketch.fade(shape, cut.top, cut.bottom);
    // Light from above on the upper part of the shape.
    let bounds = shape.bounds();
    let shine = Shape::block(
        bounds.min,
        Vec2::new(bounds.width(), bounds.height() * 0.42),
        0.0,
    );
    sketch.inside(shape, |sketch| {
        sketch.fade(
            &shine,
            Color::srgba(1.0, 1.0, 1.0, 0.42),
            Color::srgba(1.0, 1.0, 1.0, 0.06),
        );
    });
}

/// Lettering drawn as a sticker. Sets the size of its [`Node`] by itself.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Node, ImageNode, Pickable::IGNORE)]
pub struct StickerText {
    pub text: String,
    /// Letter size in design pixels.
    pub size: f32,
    pub style: StickerStyle,
}

impl StickerText {
    pub fn new(text: impl Into<String>, size: f32) -> Self {
        Self {
            text: text.into(),
            size,
            style: StickerStyle::Title,
        }
    }

    pub fn style(mut self, style: StickerStyle) -> Self {
        self.style = style;
        self
    }

    fn draw(&self) -> (Image, Vec2) {
        let cut = self.style.cut(self.size);
        let letters = Shape::text(&self.text, Face::Display, self.size);
        let bounds = letters.bounds();
        let space = margin(&cut);
        let size = bounds.size() + Vec2::new(space * 2.0, space * 2.0 + cut.depth);
        let mut sketch = Sketch::new(size);
        let shape = letters.moved(Vec2::splat(space) - bounds.min);
        die_cut(&mut sketch, &shape, &cut);
        let size = sketch.size();
        (sketch.finish(color::INK), size)
    }
}

type Key = (String, u32, StickerStyle);

/// Lettering drawn before, so that the same word costs nothing the second time.
#[derive(Resource, Default)]
struct Drawn(HashMap<Key, (Handle<Image>, Vec2)>);

fn show(
    mut stickers: Query<(&StickerText, &mut ImageNode, &mut Node), Changed<StickerText>>,
    mut drawn: ResMut<Drawn>,
    mut images: ResMut<Assets<Image>>,
) {
    for (sticker, mut image, mut node) in &mut stickers {
        if drawn.0.len() > KEEP {
            // What is on screen holds its own handle.
            drawn.0.clear();
        }
        let key = (sticker.text.clone(), sticker.size.to_bits(), sticker.style);
        let (handle, size) = drawn
            .0
            .entry(key)
            .or_insert_with(|| {
                let (picture, size) = sticker.draw();
                (images.add(picture), size)
            })
            .clone();
        image.image = handle;
        node.width = px(size.x);
        node.height = px(size.y);
        node.flex_shrink = 0.0;
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Drawn>()
        .add_systems(PostUpdate, show.before(bevy::ui::UiSystems::Prepare));
}
