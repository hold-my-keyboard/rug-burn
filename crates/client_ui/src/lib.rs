//! The shared look of every screen.

#![allow(
    dead_code,
    reason = "this is the kit every screen builds on: it offers more than any one screen uses"
)]

pub mod art;
mod button;
mod card;
mod clipboard;
mod entrance;
mod gallery;
mod keyhint;
mod layout;
mod list;
mod modal;
mod nav;
mod neighbour;
mod plane;
mod progress;
mod skin;
mod slider;
mod stepper;
mod tabs;
mod text_field;
mod theme;
mod toast;
mod toggle;
mod tooltip;

use bevy::input_focus::InputFocusVisible;
use bevy::input_focus::directional_navigation::DirectionalNavigationPlugin;
use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::prelude::*;

pub use art::{Icon, StickerStyle, StickerText, icon};
#[allow(unused_imports)]
pub use bevy::ui::InteractionDisabled;
#[allow(unused_imports)]
pub use bevy::ui_widgets::{Activate, ValueChange, observe};
pub use button::*;
pub use card::*;
pub use clipboard::ClipboardAccess;
pub use entrance::*;
pub use keyhint::*;
pub use layout::*;
pub use list::*;
pub use modal::*;
pub use nav::*;
pub use neighbour::*;
pub use plane::*;
pub use progress::*;
#[allow(unused_imports)]
pub use skin::{Skin, SkinText};
pub use slider::*;
pub use stepper::*;
pub use tabs::*;
pub use text_field::*;
pub use theme::*;
pub use toast::*;
pub use toggle::*;
pub use tooltip::*;

pub fn plugin(app: &mut App) {
    app.add_plugins((TabNavigationPlugin, DirectionalNavigationPlugin))
        .insert_resource(InputFocusVisible(false))
        .add_systems(Startup, theme::load_fonts)
        .add_plugins((
            art::plugin,
            entrance::plugin,
            skin::plugin,
            nav::plugin,
            layout::plugin,
            button::plugin,
        ));
    app.add_plugins((
        toggle::plugin,
        slider::plugin,
        stepper::plugin,
        tabs::plugin,
        list::plugin,
        plane::plugin,
        clipboard::plugin,
    ));
    app.add_plugins((
        modal::plugin,
        tooltip::plugin,
        keyhint::plugin,
        progress::plugin,
        text_field::plugin,
        toast::plugin,
        gallery::plugin,
    ));
}
