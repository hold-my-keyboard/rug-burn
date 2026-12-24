//! Books on the shelves, crayons and a drawing, a castle under construction, the parked train and all the toys that
//! stand and lie around.
//!
//! Every corner tells a small story: groups of a few things of different height, nothing in rows on a grid. What
//! stands on the ground stays close to walls and furniture, because the open floor belongs to the cars. Loose props
//! that cars can push around are not made here, see `props`.

use super::{Builder, show, stand};
use crate::plan::*;
use asset_gen::furniture;
use asset_gen::prelude::*;
use asset_gen::simplify;
use asset_gen::toys::pictures::Picture;
use asset_gen::toys::toy::{Group, Toy};
use asset_gen::toys::{
    art, board_game, books, brick_models, cardboard, figures, games, heap, spinning, stationery,
    sticks, train,
};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

pub fn dress(b: &mut Builder) {
    lower_shelf(b);
    yardstick_books(b);
    upper_shelf(b);
    on_the_bookshelf(b);
    desk_top(b);
    castle(b);
    parked_train(b);
    crane_corner(b);
    dinosaurs(b);
    under_the_bed(b);
    north_west(b);
    audience(b);
    nightstand(b);
    board(b);
    jigsaw(b);
    papers(b);
    stickers(b);
    bins(b);
}

/// Sheets lie this far above what is below them.
const OVER: f32 = 0.002;
/// Playing cards are 0.1 thick. They are let into the ground, so that their pictures lie as flat as a sheet.
const CARD: f32 = 0.014 - 0.1;

/// A place and how far the thing there is turned, in degrees to the left. Figures look north without a turn.
fn at(x: f32, y: f32, z: f32, turn: f32) -> Transform {
    Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(turn.to_radians()))
}

/// Puts a toy down the way it comes to rest.
fn put(b: &mut Builder, toy: Toy, place: Transform) {
    stand(
        b,
        toy.piece,
        place * Transform::from_xyz(0.0, toy.rest, 0.0),
    );
}

fn put_all(b: &mut Builder, group: &Group, place: Transform) {
    stand(b, group.frozen(), place);
}

/// The same thing with fewer triangles, for places that no car gets near. Level 1 has 40 %, level 2 has 15 %.
fn lighter(mut toy: Toy, level: usize) -> Toy {
    lighten(&mut toy.piece, level);
    toy
}

fn lighten(piece: &mut Piece, level: usize) {
    for part in &mut piece.parts {
        if let Some(mesh) = simplify::levels(&part.mesh, level + 1).pop() {
            part.mesh = mesh;
        }
    }
}

/// How high a piece reaches, from its solids, so that it is the same with and without meshes.
fn height(piece: &Piece) -> f32 {
    let top = |s: &Solid| {
        let up = |p: Vec3| s.transform.transform_point(p).y;
        match &s.shape {
            SolidShape::Box { half } => {
                let corner = |i: u32| {
                    let sign = |bit: u32| if i & bit == 0 { -1.0 } else { 1.0 };
                    up(*half * Vec3::new(sign(1), sign(2), sign(4)))
                };
                (0..8).map(corner).fold(f32::MIN, f32::max)
            }
            SolidShape::Cylinder { radius, height } => {
                up(Vec3::Y * *height / 2.0).max(s.transform.translation.y + radius.min(*height))
            }
            SolidShape::Sphere { radius } => s.transform.translation.y + radius,
            SolidShape::Hull { points }
            | SolidShape::Mesh {
                positions: points, ..
            } => points.iter().map(|p| up(*p)).fold(f32::MIN, f32::max),
        }
    };
    piece.solids.iter().map(top).fold(0.0, f32::max)
}

/// The compartment below the desk's height: a full shelf with a dinosaur on a pile of books.
fn lower_shelf(b: &mut Builder) {
    let d = b.kit.detail;
    let (y, front) = (SHELF_HEIGHTS[1], BOOKSHELF.max.z - 3.0);
    put_all(
        b,
        &books::book_row(37.0, 25.0, 5, d),
        at(-69.5, y, front, 0.0),
    );
    let robot = figures::robot(2, d);
    put(b, robot, at(-43.0, y, -188.0, 168.0));
    let pile = books::book_stack(3, Vec2::new(17.0, 22.0), 8, d);
    let lying = at(-22.0, y, -192.0, 97.0);
    let top = height(&pile.frozen());
    put_all(b, &pile, lying);
    put(b, figures::dinosaur(2, d), at(-21.0, y + top, -190.0, 74.0));
    put_all(
        b,
        &books::book_row(8.5, 23.0, 11, d),
        at(-4.4, y, front - 0.8, 0.0),
    );
}

/// Piles of books carry the yardstick where it climbs through the drive-through. They stand under it, against the
/// back wall, clear of the lane in front.
fn yardstick_books(b: &mut Builder) {
    let d = b.kit.detail;
    let y = SHELF_HEIGHTS[2];
    for (x, up_to, turn) in [(-45.0, 13.0, 86.0), (-19.0, 24.0, 94.0)] {
        // Of many piles the one that reaches it best.
        let size = Vec2::new(10.5, 16.0);
        let pile = |i: u32, d: Detail| books::book_stack(4 + i % 9, size, 70 + i, d);
        let best = (0..90)
            .map(|i| (i, up_to - height(&pile(i, Detail::SolidsOnly).frozen())))
            .filter(|(_, gap)| *gap > 0.0)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((i, _)) = best {
            put_all(b, &pile(i, d), at(x, y, -200.8, turn));
        }
    }
}

/// The highest compartment: books, a rocket, a crane that was too good to take apart.
fn upper_shelf(b: &mut Builder) {
    let d = b.kit.detail;
    let (y, front) = (SHELF_HEIGHTS[3], BOOKSHELF.max.z - 3.0);
    put_all(
        b,
        &books::book_row(29.0, 29.0, 31, d),
        at(-73.5, y, front, 0.0),
    );
    put(b, figures::rocket(1, d), at(-51.0, y, -189.5, 20.0));
    for (x, z, turn) in [(-40.5, -199.0, 6.0), (-39.0, -187.0, -14.0)] {
        stand(b, furniture::trophy(d), at(x, y, z, turn));
    }
    let pile = books::book_stack(4, Vec2::new(20.0, 26.0), 33, d);
    put_all(b, &pile, at(-24.0, y, -192.0, 86.0));
    let top = height(&books::book_stack(4, Vec2::new(20.0, 26.0), 33, Detail::SolidsOnly).frozen());
    put(b, spinning::yo_yo(1, d), at(-28.0, y + top, -188.0, 30.0));
    put(
        b,
        spinning::spinning_top(3.4, 0.72, 2, d),
        at(-17.0, y + top, -190.0, 200.0),
    );
    put_all(
        b,
        &books::book_row(7.0, 27.0, 37, d),
        at(-4.0, y, front - 0.6, 0.0),
    );
}

/// Things that nobody has reached for in a while.
fn on_the_bookshelf(b: &mut Builder) {
    let d = b.kit.detail;
    let y = BOOKSHELF.max.y;
    let size = Vec3::new(33.0, 12.0, 20.0);
    let place = at(-68.0, y, -192.5, 4.0);
    put(b, cardboard::shoebox(size, 1, false, d), place);
    let lid = place * Transform::from_xyz(0.0, size.y - 3.0, 0.0);
    put(b, cardboard::shoebox_lid(size, 1, d), lid);
    put(
        b,
        spinning::play_ball(7.0, 2, d),
        at(-40.0, y, -190.0, 15.0),
    );
    put(
        b,
        lighter(figures::dinosaur(1, d), 1),
        at(-15.0, y, -189.0, 214.0),
    );
}

/// Somebody was drawing. The sheets lie flat beside the lamp's light, where cars pass; everything thicker stands
/// out of their way.
fn desk_top(b: &mut Builder) {
    let d = b.kit.detail;
    let y = DESK.max.y;
    put(b, art::pencil_cup(1, d), at(134.6, y, -197.0, 118.0));
    put(b, stationery::crayon(4, d), at(134.4, y, -190.8, 83.0));
    put(b, stationery::sharpener(d), at(160.0, y, -193.0, 24.0));
    let sheet = Vec2::new(18.0, 13.0);
    // Side by side: one on top of another would stand up from the road.
    for (x, z, turn, seed) in [
        (81.0, -154.6, 9.0, 0),
        (60.5, -157.4, 14.0, 3),
        (39.5, -159.0, 164.0, 1),
    ] {
        show(
            b,
            art::drawing(sheet, seed, d).piece,
            at(x, y + OVER, z, turn),
        );
    }
}

/// Under the desk, beside its drawers: a fort of bricks, still growing.
fn castle(b: &mut Builder) {
    let d = b.kit.detail;
    let corner = at(DESK.min.x + 74.0, 0.0, -205.4, 0.0);
    stand(b, brick_models::brick_fort(0, d), corner);
    // Somebody has already moved in.
    let resident = corner * at(14.6, 0.0, 10.6, 90.0).with_scale(Vec3::splat(0.68));
    put(b, figures::dinosaur(1, d), resident);
    // The bricks it is made from.
    stand(
        b,
        heap::brick_heap(26, 8.5, 2, d),
        at(88.0, 0.0, -196.0, 0.0),
    );
}

/// The wooden train waits along the south wall, behind the race. Its track ends in the middle of nowhere.
fn parked_train(b: &mut Builder) {
    let d = b.kit.detail;
    let (z, piece) = (ROOM.max.z - 5.0, 14.0);
    for i in 0..4 {
        let from = at(50.0 - i as f32 * piece, 0.0, z, 90.0);
        stand(b, train::train_track(piece, 0.0, d), from);
    }
    put_all(b, &train::train(3, 1, d), at(10.0, 0.0, z, 90.0));
}

/// The south-east corner: a crane of building sticks at work, a robot in charge. The crane stands so far in the corner
/// that no car gets stuck behind it.
fn crane_corner(b: &mut Builder) {
    let d = b.kit.detail;
    put(b, sticks::stick_crane(1, d), at(231.1, 0.0, 201.1, 12.0));
    // Its frame is a cage, with a slit to the walls behind it. Whoever was thrown in there did not come out.
    let cage = span(226.5, 0.0, 196.5, ROOM.max.x, 15.4, ROOM.max.z);
    b.kit.blocker(cage, GroundSurface::Hardwood);
    put(b, figures::robot(0, d), at(232.6, 0.0, 172.0, 78.0));
    let tower = asset_gen::toys::blocks::letter_block;
    put(b, tower(8.0, 4, d), at(212.0, 0.0, 204.0, 12.0));
    put(b, tower(8.0, 17, d), at(221.0, 0.0, 205.0, -8.0));
    put(b, tower(8.0, 9, d), at(215.6, 8.0, 204.2, 31.0));
}

/// Two dinosaurs come out from behind the bed, side by side. A tank that falls off the bed fits between them.
fn dinosaurs(b: &mut Builder) {
    let d = b.kit.detail;
    put(b, figures::dinosaur(0, d), at(-222.0, 0.0, 141.0, -70.0));
    put(b, figures::dinosaur(2, d), at(-222.5, 0.0, 122.0, -96.0));
}

/// Lost and forgotten: what rolled under the bed, all the way to the wall.
fn under_the_bed(b: &mut Builder) {
    let d = b.kit.detail;
    let wall = BED.min.x + 4.0;
    let pile = books::book_stack(2, Vec2::new(12.0, 17.0), 41, d);
    put_all(b, &pile, at(wall + 6.0, 0.0, 44.0, 18.0));
    put(
        b,
        spinning::play_ball(6.0, 0, d),
        at(wall + 5.0, 0.0, -38.0, 70.0),
    );
    // The robot fell on its back and waits.
    let back = Transform::from_rotation(Quat::from_rotation_x(FRAC_PI_2));
    let fallen = at(wall + 9.0, 4.2, -62.0, 24.0) * back;
    stand(b, figures::robot(3, d).piece, fallen);
    for (i, (x, z)) in [(3.4, 16.0), (6.2, 21.0), (2.6, 25.4)]
        .into_iter()
        .enumerate()
    {
        let marble = games::marble(1.4 + 0.3 * i as f32, i as u32 + 3, d);
        put(b, marble, at(wall + x, 0.0, z, i as f32 * 70.0));
    }
    for (i, (x, z, turn)) in [(4.6, 68.0, 20.0), (3.4, 74.5, 75.0)]
        .into_iter()
        .enumerate()
    {
        // Flat on its back.
        let lying = at(wall + x, games::DOMINO.z / 2.0, z, turn)
            * Transform::from_rotation(Quat::from_rotation_x(-FRAC_PI_2))
            * Transform::from_xyz(0.0, -games::DOMINO.y / 2.0, 0.0);
        stand(b, games::domino(1, i as u32 + 5, d).piece, lying);
    }
    let card = games::playing_card(Vec2::new(6.3, 8.8), 0.0, 5, d);
    show(b, card.piece, at(-206.0, CARD, 34.0, 40.0));
}

/// Between the helix and the corner: a rocket ready for the start, and its library.
fn north_west(b: &mut Builder) {
    let d = b.kit.detail;
    put(b, figures::rocket(0, d), at(-229.0, 0.0, -199.5, 10.0));
    // The books close the slot beside the nightstand, where cars got stuck.
    put_all(
        b,
        &books::book_stack(5, Vec2::new(13.0, 18.0), 51, d),
        at(-230.5, 0.0, -161.9, 6.0),
    );
}

/// Small figures line up along the wall behind the kingdom and watch who holds it.
fn audience(b: &mut Builder) {
    let d = b.kit.detail;
    let (x, y) = (DRESSER.max.x - 2.7, DRESSER.max.y);
    let watchers = [
        (figures::robot(0, d), -50.0, 84.0, 0.50),
        (figures::dinosaur(0, d), -37.5, 71.0, 0.30),
        (figures::robot(3, d), -25.0, 97.0, 0.44),
        (figures::rocket(2, d), 14.0, 20.0, 0.40),
        (figures::robot(1, d), 24.5, 88.0, 0.52),
        (figures::dinosaur(2, d), 38.0, 102.0, 0.29),
        (figures::robot(2, d), 50.0, 79.0, 0.47),
    ];
    for (toy, z, turn, size) in watchers {
        let small = at(x, y, z, turn).with_scale(Vec3::splat(size));
        put(b, lighter(toy, 2), small);
    }
}

/// Bedtime reading beside the clock.
fn nightstand(b: &mut Builder) {
    let d = b.kit.detail;
    let pile = books::book_stack(2, Vec2::new(13.0, 18.0), 61, d);
    put_all(b, &pile, at(-207.0, NIGHTSTAND.max.y, -143.5, 98.0));
}

/// The game nobody finished, on the rug. Cars drive over the board.
fn board(b: &mut Builder) {
    let d = b.kit.detail;
    let place = at(40.0, RUG.max.y, 48.0, 11.0);
    stand(b, board_game::game_board(42.0, 1, d).piece, place);
    let pile = board_game::card_pile(14, 3, d);
    put_all(b, &pile, at(72.0, RUG.max.y, 62.0, 30.0));
}

/// A jigsaw that waits for its last pieces, on the floor in front of the bookshelf.
fn jigsaw(b: &mut Builder) {
    let d = b.kit.detail;
    let size = 6.0;
    let corner = at(8.0, 0.0, -112.0, 17.0);
    for column in 0..5 {
        for row in 0..4 {
            // Some are still missing.
            if [(4, 0), (3, 3), (4, 3), (4, 2)].contains(&(column, row)) {
                continue;
            }
            let place = Transform::from_xyz(column as f32 * size, 0.0, row as f32 * -size);
            stand(
                b,
                games::jigsaw_piece(size, column, row, d).piece,
                corner * place,
            );
        }
    }
    for (column, row, x, z, turn) in [
        (4, 0, 41.0, -104.0, 70.0),
        (3, 3, 46.0, -121.0, 200.0),
        (4, 3, 30.0, -146.0, -35.0),
    ] {
        stand(
            b,
            games::jigsaw_piece(size, column, row, d).piece,
            at(x, 0.0, z, turn),
        );
    }
}

/// Sheets and cards that blew off the desk. They are as flat as the floor: cars drive over them.
fn papers(b: &mut Builder) {
    let d = b.kit.detail;
    let sheet = Vec2::new(21.0, 15.0);
    for (x, z, turn, seed) in [
        (166.0, -122.0, 24.0, 2),
        (-132.0, -124.0, -52.0, 1),
        (44.0, 150.0, 118.0, 3),
    ] {
        show(b, art::drawing(sheet, seed, d).piece, at(x, OVER, z, turn));
    }
    for (i, (x, z, turn)) in [
        (20.0, 128.0, 15.0),
        (29.0, 134.5, -48.0),
        (13.5, 139.0, 77.0),
        (-101.0, 118.0, 31.0),
    ]
    .into_iter()
    .enumerate()
    {
        let card = games::playing_card(Vec2::new(6.3, 8.8), 0.0, i as u32 + 11, d);
        show(b, card.piece, at(x, CARD, z, turn));
    }
}

/// Stickers where a child can reach.
fn stickers(b: &mut Builder) {
    let d = b.kit.detail;
    let mut stick = |picture, radius: f32, color, place: Transform, lean: f32| {
        let turned = place * Transform::from_rotation(Quat::from_rotation_z(lean));
        show(b, art::sticker(picture, radius, color, d), turned);
    };
    let red = [206, 48, 46];
    let blue = [34, 104, 178];
    let gold = [222, 160, 30];
    // On the north side of the dresser, beside the road up its drawers.
    let north = |x: f32, y: f32| at(x, y, DRESSER.min.z - 0.03, 180.0);
    stick(Picture::Star, 4.2, gold, north(207.0, 38.0), 0.2);
    stick(Picture::Rocket, 4.8, red, north(217.0, 45.0), -0.15);
    stick(Picture::Moon, 3.6, blue, north(214.0, 32.5), 0.1);
}

/// Bricks in the storage bins, more or less full. One sees them through the milky walls, so a few triangles will do.
fn bins(b: &mut Builder) {
    let d = b.kit.detail;
    // The inside at the bottom, where it is narrowest.
    let inside = Vec2::new(BIN.x, BIN.z) / 2.0 - Vec2::splat(2.7);
    let (west, east) = (BINS.min.x + BIN.x / 2.0, BINS.max.x - BIN.x / 2.0);
    let z = (BINS.min.z + BINS.max.z) / 2.0;
    for (seed, x, y, up_to) in [
        (1, west, 0.0, 15.0),
        (2, west, BIN.y, 9.0),
        (3, east, 0.0, 12.0),
    ] {
        let mut fill = heap::bin_of_bricks(inside, up_to, seed, d);
        lighten(&mut fill, 2);
        show(b, fill, at(x, y + 0.4, z, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heights_come_from_the_solids() {
        let pile = books::book_stack(3, Vec2::new(17.0, 22.0), 8, Detail::SolidsOnly).frozen();
        let h = height(&pile);
        assert!((3.0..14.0).contains(&h), "{h}");
        let robot = height(&figures::robot(0, Detail::SolidsOnly).piece);
        assert!((14.0..19.0).contains(&robot), "{robot}");
    }
}
