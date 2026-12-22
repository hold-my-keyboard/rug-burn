//! Paper: posters on the free walls, a child's drawings where a toy car can see them, and pages that
//! were dropped and never picked up again. Nothing here is solid.

use super::{Builder, show};
use crate::plan::*;
use asset_gen::furniture::{Facing, OnWall};
use asset_gen::prints::{
    A4, Bend, Print, calendar, cover, hanging, lying, paper, postcard, poster, sign, stickers,
    voucher,
};
use bevy::prelude::*;

/// Paper lies this far above what is below it.
const OVER: f32 = 0.002;

/// Hangs a sheet on a wall. `along` is the world's x or z, `tilt` is in degrees.
fn hang(b: &mut Builder, print: Print, size: Vec2, wall: Facing, [along, y, tilt]: [f32; 3]) {
    let place = match wall {
        Facing::South => OnWall::new(along, y, ROOM.min.z, wall),
        Facing::North => OnWall::new(along, y, ROOM.max.z, wall),
        Facing::West => OnWall::new(ROOM.max.x, y, along, wall),
        Facing::East => OnWall::new(ROOM.min.x, y, along, wall),
    };
    // Every sheet comes loose in its own way.
    let loose = 0.5 + 0.5 * (along * 0.37 + y * 0.11).sin();
    let bend = Bend {
        corners: [0.1 * loose, 0.0, 0.4 + 1.6 * loose, 1.9 - 1.3 * loose],
        fold: 0.0,
    };
    let at = place.transform() * Transform::from_rotation(Quat::from_rotation_z(tilt.to_radians()));
    let piece = hanging(print, size, bend, b.kit.detail);
    show(b, piece, at);
}

/// Lays a sheet on something flat, turned by some degrees.
fn lay(b: &mut Builder, print: Print, bend: Bend, at: [f32; 3], turn: f32) {
    let at = Transform::from_translation(Vec3::from(at) + Vec3::Y * OVER)
        .with_rotation(Quat::from_rotation_y(turn.to_radians()));
    let piece = lying(print, print.size, bend, b.kit.detail);
    show(b, piece, at);
}

pub fn dress(b: &mut Builder) {
    posters(b);
    pages(b);
}

/// Furniture's own posters hang over the bed and beside the closet; these take the other free walls.
fn posters(b: &mut Builder) {
    let large = Vec2::new(50.0, 70.0);
    let small = Vec2::new(42.0, 58.8);
    // East, between the toy chest and the dresser: where to go on holiday.
    hang(b, poster(0), large, Facing::West, [-108.0, 132.0, 0.8]);
    // North, on the wallpaper left of the bookshelf.
    hang(b, poster(1), large, Facing::South, [-138.0, 146.0, -0.6]);
    hang(b, poster(3), small, Facing::South, [-204.0, 152.0, -1.2]);
    // South, over the storage bins.
    hang(b, poster(2), large, Facing::North, [-166.0, 128.0, 1.4]);
    // South, between the light switch and the closet.
    let year = Vec2::new(25.5, 36.0);
    hang(b, calendar(), year, Facing::North, [31.0, 140.0, 0.5]);
    let plate = Vec2::new(27.2, 19.2);
    hang(b, sign(), plate, Facing::North, [30.0, 98.0, -2.0]);
}

fn pages(b: &mut Builder) {
    // On the walls, as high as somebody reaches who is three and a half.
    hang(b, paper(0), A4, Facing::East, [109.0, 38.0, 2.5]);
    hang(b, paper(4), A4, Facing::North, [36.0, 44.0, -3.0]);
    hang(b, paper(5), A4, Facing::West, [86.0, 46.0, -2.0]);

    let creased = Bend::folded(1.1);
    let dropped = Bend {
        corners: [0.2, 1.4, 0.6, 0.0],
        fold: 0.0,
    };
    // On the floor: the maths test beside the chair, the apology before the dresser (its drawers
    // stand out as far as x 154), two comics on the way to the bookshelf.
    lay(b, paper(2), creased, [148.0, 0.0, -96.0], 24.0);
    lay(b, paper(3), creased, [146.0, 0.0, 34.0], -64.0);
    lay(b, cover(10), dropped, [-112.0, 0.0, -156.0], 31.0);
    lay(b, cover(5), dropped, [-86.0, 0.0, -138.0], -12.0);
    // Two more under the bed, where somebody reads them with a torch.
    lay(b, cover(1), dropped, [-172.0, 0.0, -34.0], 22.0);
    lay(b, cover(7), creased, [-156.0, 0.0, -66.0], -35.0);
    // Between the bed and the rug, not on it: its pile would stand through anything flat.
    lay(b, stickers(), dropped, [-114.0, 0.0, 36.0], 17.0);

    // On the furniture: the secret plan in the light of the desk lamp.
    let desk = DESK.max.y;
    lay(b, paper(1), creased, [104.0, desk, -170.0], 12.0);
    lay(b, postcard(), Bend::FLAT, [132.0, desk, -158.0], -14.0);
    let nightstand = NIGHTSTAND.max.y;
    lay(b, voucher(), dropped, [-208.0, nightstand, -118.0], -20.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posters_hang_beside_the_window_and_the_doors() {
        // Half of the biggest poster on each side of its middle.
        let clear = |middle: f32, from: f32, to: f32| middle - 25.0 > from && middle + 25.0 < to;
        assert!(clear(-138.0, ROOM.min.x, BOOKSHELF.min.x));
        assert!(clear(-166.0, ROOM.min.x, DOOR.min.x));
        assert!(clear(-108.0, CHEST.max.z, DRESSER.min.z));
    }
}
