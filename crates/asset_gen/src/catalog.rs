//! Every piece the viewer can show by name: `rug_burn --scene viewer --model piece:dresser`.
//!
//! Each generator module lists its pieces once, here. A piece is built with its default size (the
//! numbers of the floor plan), so the picture shows what the arena will place.

use crate::piece::{Detail, Piece};
use crate::{furniture, toys};

/// Where a piece belongs, so the viewer can put it into a fitting setting.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mount {
    /// Stands on the floor; the viewer lays a floor under it.
    Floor,
    /// Hangs on a wall facing `-Z`, with its back at `z = 0`.
    Wall,
    /// Brings its own floor and walls.
    Room,
}

#[derive(Clone, Copy, Debug)]
pub struct Entry {
    pub name: &'static str,
    pub build: fn(Detail) -> Piece,
    pub mount: Mount,
}

/// All pieces, furniture first. Toys and wheels add their lists here.
pub fn entries() -> Vec<Entry> {
    let mut all = Vec::new();
    all.extend(furniture::catalog());
    all.extend(toys::catalog());
    all
}

/// The piece called `name`.
pub fn find(name: &str) -> Option<Entry> {
    entries().into_iter().find(|e| e.name == name)
}

/// Names of every piece, for error messages.
pub fn names() -> Vec<&'static str> {
    entries().iter().map(|e| e.name).collect()
}
