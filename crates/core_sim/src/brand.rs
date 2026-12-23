//! What the game is called. Programs, windows, messages and the player's folders take the name from here.
//!
//! What cannot: the names of the two programs (`Cargo.toml`, `tools/game`, `tools/release`), the package
//! (`tools/arch`), the documents, and the lettering below the cars, which `tools/blender` puts there.

/// In sentences.
pub const NAME: &str = "Rug Burn";
/// On windows and in headlines.
pub const TITLE: &str = "RUG BURN";
/// The title as the logo breaks it.
pub const LOGO: [&str; 2] = ["RUG", "BURN"];
/// Above the logo.
pub const TAGLINE: &str = "1:64 SCALE";
/// Where the settings, cars, textures and reports of a player lie, inside the usual folders of the system.
pub const FOLDER: &str = "rug-burn";
/// Eight letters for the toy blocks on the rug: the lower four of the towers, then the upper four.
pub const BLOCKS: &str = "RUGSBURN";
