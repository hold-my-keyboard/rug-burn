//! What makes the room somebody's room: everything on the walls, everything soft, everything left
//! lying around. One file per maker, so they can work at the same time.
//!
//! The roads belong to the other files of the level. Dressing stands beside them: the navigation is
//! checked with it in place, so a thing on a road shows up as a fault in the level's tests.

mod prints;
mod soft;
mod toys;
mod walls;

use super::Builder;
use asset_gen::prelude::*;
use bevy::prelude::*;

pub fn build(b: &mut Builder) {
    walls::dress(b);
    soft::dress(b);
    toys::dress(b);
    prints::dress(b);
}

/// Puts a thing into the room that cars bump into.
fn stand(b: &mut Builder, piece: Piece, at: Transform) {
    b.kit.place(piece, at);
}

/// Puts a thing into the room that nobody can touch: too high, too flat, or meant to be driven
/// through. Wheels stand on what is below it, so what lies on a road may end at most 0.02 above that.
fn show(b: &mut Builder, mut piece: Piece, at: Transform) {
    piece.solids.clear();
    b.kit.place(piece, at);
}
