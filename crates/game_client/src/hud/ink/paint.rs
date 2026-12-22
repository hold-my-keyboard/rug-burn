//! How a shape is painted, and how text and bars are laid out.

use bevy::prelude::*;

/// Colours and edges of a shape.
#[derive(Clone, Copy, Debug)]
pub struct Paint {
    pub fill: Color,
    /// Colour at the bottom, or of every other stripe.
    pub end: Color,
    /// Outline around the shape.
    pub rim: f32,
    pub rim_color: Color,
    /// Thickness of the sticker: a hard shadow straight below in the rim colour.
    pub drop: f32,
}

impl Paint {
    /// One colour, no rim.
    pub const fn flat(fill: Color) -> Self {
        Self {
            fill,
            end: fill,
            rim: 0.0,
            rim_color: crate::ui::color::INK,
            drop: 0.0,
        }
    }

    /// The look of the interface kit: an ink rim and a little thickness below.
    pub const fn sticker(fill: Color, rim: f32) -> Self {
        Self {
            rim,
            drop: rim * 0.6,
            ..Self::flat(fill)
        }
    }

    /// Fades to another colour at the bottom.
    pub const fn to(self, end: Color) -> Self {
        Self { end, ..self }
    }

    pub const fn rim(self, rim: f32) -> Self {
        Self { rim, ..self }
    }

    pub const fn rim_color(self, rim_color: Color) -> Self {
        Self { rim_color, ..self }
    }

    pub const fn drop(self, drop: f32) -> Self {
        Self { drop, ..self }
    }
}

/// Which part of a line of text sits on the given point. Vertically it is always the middle of the
/// capital letters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

/// How a bar or an arc is cut into cells.
#[derive(Clone, Copy, Debug, Default)]
pub struct Cells {
    pub count: u32,
    pub gap: f32,
}
