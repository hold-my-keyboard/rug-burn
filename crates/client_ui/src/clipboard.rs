//! Copy and paste with other programs, for buttons.
//!
//! The engine's [`Clipboard`] is the one of the desktop (`system_clipboard` in Cargo.toml). Lines of
//! text use it by themselves when somebody presses Ctrl+C or Ctrl+V. It is asked only then: the
//! answer comes from another program, and the game stands still until it is there.

use bevy::clipboard::Clipboard;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use client_base::cli::Args;

/// What a scripted run copies. It has no business in the clipboard of whoever sits at the computer.
#[derive(Resource, Default)]
pub struct Scrap(String);

/// The way for systems to copy and paste text.
#[derive(SystemParam)]
pub struct ClipboardAccess<'w> {
    desktop: ResMut<'w, Clipboard>,
    scrap: ResMut<'w, Scrap>,
    args: Res<'w, Args>,
}

impl ClipboardAccess<'_> {
    /// Whether there is a clipboard that took it.
    pub fn copy(&mut self, text: &str) -> bool {
        if self.args.scripted() {
            text.clone_into(&mut self.scrap.0);
            return true;
        }
        self.desktop
            .set_text(text.to_owned())
            .inspect_err(|error| warn!("cannot copy: {error}"))
            .is_ok()
    }

    /// `None` if there is nothing in it, or no text.
    pub fn paste(&mut self) -> Option<String> {
        if self.args.scripted() {
            return Some(self.scrap.0.clone());
        }
        self.desktop.fetch_text().poll_result()?.ok()
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Scrap>().init_resource::<Clipboard>();
}
