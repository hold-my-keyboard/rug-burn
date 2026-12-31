//! Palette, spacing, type sizes and the three fonts.
//!
//! Every number a designer would tune is here. All sizes are "design pixels": the layout is drawn
//! for a window 1080 high and [`UiScale`](bevy::ui::UiScale) stretches it to the real window.

use bevy::asset::uuid_handle;
use bevy::prelude::*;
use bevy::text::{Font, FontSource};
use std::sync::OnceLock;

/// The toy-package palette: few colours, used flat, always with an ink outline.
pub mod color {
    use bevy::prelude::Color;

    /// Outlines, shadows and text on light paper. Not black: a very dark violet.
    pub const INK: Color = Color::srgb(0.106, 0.078, 0.149);
    /// A lighter ink for secondary text on paper.
    pub const INK_SOFT: Color = Color::srgb(0.30, 0.25, 0.36);
    /// Card and button paper.
    pub const PAPER: Color = Color::srgb(1.0, 0.953, 0.82);
    /// Paper in shade: pressed, disabled and inset areas.
    pub const PAPER_DIM: Color = Color::srgb(0.90, 0.82, 0.62);
    /// Paper when the pointer is over it.
    pub const PAPER_LIT: Color = Color::srgb(1.0, 0.985, 0.90);
    /// The orange of the stunt track: primary actions.
    pub const ORANGE: Color = Color::srgb(1.0, 0.478, 0.102);
    pub const ORANGE_LIT: Color = Color::srgb(1.0, 0.60, 0.25);
    pub const ORANGE_DEEP: Color = Color::srgb(0.80, 0.30, 0.0);
    /// Hazard tape, focus rings, highlights.
    pub const YELLOW: Color = Color::srgb(1.0, 0.79, 0.16);
    /// Second accent: information, selection.
    pub const BLUE: Color = Color::srgb(0.18, 0.44, 0.93);
    pub const BLUE_LIT: Color = Color::srgb(0.36, 0.58, 0.98);
    /// Danger and destructive actions.
    pub const RED: Color = Color::srgb(0.90, 0.21, 0.17);
    pub const RED_LIT: Color = Color::srgb(0.96, 0.36, 0.30);
    /// Ready, success, on.
    pub const MINT: Color = Color::srgb(0.145, 0.76, 0.60);
    /// Dark solid panels and the dimmer behind dialogs.
    pub const NIGHT: Color = Color::srgb(0.13, 0.10, 0.22);
    /// What is not available.
    pub const GREY: Color = Color::srgb(0.69, 0.66, 0.60);
    /// Dimmer behind a dialog.
    pub const DIM: Color = Color::srgba(0.05, 0.03, 0.10, 0.72);
    pub const WHITE: Color = Color::srgb(1.0, 0.99, 0.96);
    pub const CLEAR: Color = Color::NONE;
}

/// Spacing on a 4 px grid, in design pixels.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 16.0;
    pub const L: f32 = 24.0;
    pub const XL: f32 = 40.0;
    pub const XXL: f32 = 64.0;
}

/// Corner radii.
pub mod radius {
    pub const SMALL: f32 = 8.0;
    pub const MEDIUM: f32 = 14.0;
    pub const LARGE: f32 = 22.0;
}

/// Outline widths. Thick on purpose: die-cut stickers have a heavy edge.
pub mod edge {
    pub const THIN: f32 = 2.0;
    pub const NORMAL: f32 = 4.0;
    pub const HEAVY: f32 = 6.0;
}

/// Font sizes.
pub mod size {
    pub const CAPTION: f32 = 20.0;
    pub const BODY: f32 = 26.0;
    pub const LABEL: f32 = 30.0;
    pub const BUTTON: f32 = 34.0;
    pub const HEADING: f32 = 48.0;
    pub const TITLE: f32 = 96.0;
}

/// Height of the layout the sizes above are drawn for.
pub const DESIGN_HEIGHT: f32 = 1080.0;
/// Widest shape of the area the interface uses. Anything wider stays empty at both sides.
pub const MAX_ASPECT: f32 = 21.0 / 9.0;

/// Which of the three faces to use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    /// Noto Sans Black Italic: titles, buttons, numbers.
    Display,
    /// Noto Sans Bold: labels.
    Bold,
    /// Noto Sans Regular: sentences.
    Regular,
}

// Fixed handles, so that text can be built anywhere without a resource: `FontsPlugin` puts the
// loaded files under these ids before any text is laid out.
const DISPLAY: Handle<Font> = uuid_handle!("7f1c0d56-2a3b-4c1e-9b8a-52e6f1d3a001");
const BOLD: Handle<Font> = uuid_handle!("7f1c0d56-2a3b-4c1e-9b8a-52e6f1d3a002");
const REGULAR: Handle<Font> = uuid_handle!("7f1c0d56-2a3b-4c1e-9b8a-52e6f1d3a003");

impl Face {
    fn handle(self) -> Handle<Font> {
        match self {
            Self::Display => DISPLAY,
            Self::Bold => BOLD,
            Self::Regular => REGULAR,
        }
    }

    fn file(self) -> &'static str {
        match self {
            Self::Display => "fonts/NotoSans-BlackItalic.ttf",
            Self::Bold => "fonts/NotoSans-Bold.ttf",
            Self::Regular => "fonts/NotoSans-Regular.ttf",
        }
    }

    /// The font settings for this face at `size` design pixels.
    pub fn font(self, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.handle()),
            font_size: bevy::text::FontSize::Px(size),
            ..default()
        }
    }
}

/// The file of a face, read once. Empty if it is missing, which is logged once.
pub fn font_bytes(face: Face) -> &'static [u8] {
    static FILES: [OnceLock<Vec<u8>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    FILES[face as usize].get_or_init(|| {
        let path = asset_gen::assets_dir().join(face.file());
        std::fs::read(&path).unwrap_or_else(|error| {
            error!("font {} is missing: {error}", path.display());
            Vec::new()
        })
    })
}

/// Puts the fonts into the asset storage under the fixed handles. For a missing file the text falls
/// back to Bevy's built-in font.
pub(super) fn load_fonts(mut fonts: ResMut<Assets<Font>>) {
    for face in [Face::Display, Face::Bold, Face::Regular] {
        let bytes = font_bytes(face);
        if !bytes.is_empty() {
            let _ = fonts.insert(face.handle().id(), Font::from_bytes(bytes.to_vec()));
        }
    }
}

/// A line of text. `size` is in design pixels.
pub fn text(content: impl Into<String>, face: Face, size: f32, color: Color) -> impl Bundle {
    (Text::new(content), face.font(size), TextColor(color))
}

/// Big italic lettering for titles, buttons and numbers.
pub fn display(content: impl Into<String>, size: f32, color: Color) -> impl Bundle {
    text(content, Face::Display, size, color)
}

/// Section title on paper.
pub fn heading(content: impl Into<String>) -> impl Bundle {
    display(content, size::HEADING, color::INK)
}

/// A bold one-line label on paper. It never wraps.
pub fn label(content: impl Into<String>) -> impl Bundle {
    (
        text(content, Face::Bold, size::LABEL, color::INK),
        TextLayout::new(Justify::Left, LineBreak::NoWrap),
    )
}

/// Running text on paper.
pub fn body(content: impl Into<String>) -> impl Bundle {
    text(content, Face::Regular, size::BODY, color::INK)
}

/// Small print: hints, units, footnotes.
pub fn caption(content: impl Into<String>) -> impl Bundle {
    text(content, Face::Regular, size::CAPTION, color::INK_SOFT)
}
