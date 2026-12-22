//! Pictures of the interface, drawn in code: the logo, big sticker lettering, icons.
//!
//! * [`StickerText`]: lettering like a die-cut sticker, with an ink line, a paper rim and a thick
//!   edge: `(StickerText::new("VICTORY", 120.0), Node::default())`.
//! * [`icon`]: a small picture from [`Icon`], tinted: `ui::icon(Icon::Crown, 48.0, color::INK)`.
//! * [`Sketch`] and [`Shape`] are the pencil: build shapes, fill and outline them, and
//!   [`Sketch::finish`] makes an [`Image`] with mipmaps, sharp from 720p to 4K.
//!
//! Sizes are design pixels, like everywhere in the kit.

mod icon;
mod shape;
mod sketch;
mod sticker;

pub use icon::{Icon, icon};
pub use shape::Shape;
pub use sketch::Sketch;
pub use sticker::{StickerStyle, StickerText};

use bevy::prelude::*;

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((icon::plugin, sticker::plugin));
}
