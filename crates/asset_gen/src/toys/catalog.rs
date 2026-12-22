//! The toys the viewer can show by name.

use super::blocks::letter_block;
use super::toy::Toy;
use super::track::{self, Clamp, DECK, End, Side, Style, Walk};
use super::{
    art, board_game, books, brick_models, bricks, cardboard, desk, figures, games, heap, kitchen,
};
use super::{shatter, spinning, stationery, sticks, train};
use crate::catalog::{Entry, Mount};
use crate::piece::{Detail, Piece};
use bevy::prelude::*;

pub fn catalog() -> Vec<Entry> {
    let floor = |name, build| Entry {
        name,
        build,
        mount: Mount::Floor,
    };
    vec![
        floor("letter_block", |d| letter_block(8.0, 3, d).piece),
        floor("letter_blocks", letter_blocks),
        floor("bricks", |d| {
            let mut toys = Vec::new();
            for (i, (x, z)) in [(4, 2), (2, 2), (2, 1), (6, 2), (1, 1), (8, 2)]
                .into_iter()
                .enumerate()
            {
                toys.push(bricks::brick(UVec2::new(x, z), bricks::COLORS[i], d));
            }
            toys.push(bricks::plate(UVec2::new(8, 4), bricks::COLORS[3], d));
            side_by_side(toys, 2.5)
        }),
        floor("brick_wall", |d| bricks::brick_wall(24, 6, 4, d).frozen()),
        floor("brick_tower", |d| bricks::brick_tower(7, 2, d).frozen()),
        floor("books", |d| {
            let sizes = [
                (15.0, 2.0, 21.0),
                (17.0, 3.2, 24.0),
                (13.0, 1.4, 19.0),
                (20.0, 4.0, 27.0),
            ];
            let toys = sizes
                .iter()
                .zip(1..)
                .map(|((x, y, z), seed)| books::book(Vec3::new(*x, *y, *z), seed, d));
            side_by_side(toys.collect(), 3.0)
        }),
        floor("book_stack", |d| {
            books::book_stack(5, Vec2::new(20.0, 27.0), 8, d).frozen()
        }),
        floor("book_row", |d| books::book_row(40.0, 24.0, 5, d).frozen()),
        floor("open_book", |d| {
            books::open_book(22.0, 16.0, 5.0, 3, d).piece
        }),
        floor("notebook", |d| {
            books::notebook(Vec3::new(15.0, 1.0, 21.0), 3, d).piece
        }),
        floor("pencils", |d| {
            let mut toys: Vec<Toy> = (0..4).map(|i| stationery::pencil(19.0, i, d)).collect();
            toys.extend((0..3).map(|i| stationery::crayon(i, d)));
            toys.extend((0..3).map(|i| stationery::marker(i, d)));
            side_by_side(toys, 1.2)
        }),
        floor("rulers", |d| {
            let sizes = [(10.0, 1.2, 106.0), (10.0, 1.0, 34.0), (6.0, 1.0, 64.0)];
            let toys = sizes
                .iter()
                .map(|(x, y, z)| stationery::ruler(Vec3::new(*x, *y, *z), d));
            side_by_side(toys.collect(), 4.0)
        }),
        floor("desk_things", |d| {
            side_by_side(
                vec![
                    stationery::eraser(1, d),
                    stationery::eraser(2, d),
                    stationery::sharpener(d),
                    stationery::paper_clip(None, d),
                    stationery::paper_clip(Some([200, 40, 60]), d),
                    stationery::push_pin([30, 120, 200], d),
                    stationery::push_pin([220, 60, 40], d),
                    stationery::craft_stick(11.0, 1.0, 1, d),
                ],
                1.2,
            )
        }),
        floor("cardboard_sheet", |d| {
            cardboard::cardboard_sheet(Vec3::new(13.0, 1.0, 34.0), 1, d).piece
        }),
        floor("cardboard_tunnel", |d| {
            cardboard::cardboard_tunnel(&cardboard::TunnelSpec::default(), 1, d)
        }),
        floor("shoeboxes", shoeboxes),
        floor("cardboard_tube", |d| {
            cardboard::cardboard_tube(5.0, 0.5, 40.0, d)
        }),
        floor("tape_roll", |d| cardboard::tape_roll(4.5, 2.4, d).piece),
        floor("dominoes", |d| games::domino_row(9, 0.12, 1, d).frozen()),
        floor("small_games", |d| {
            let mut toys: Vec<Toy> = (0..3).map(|i| games::die(2.4, i, d)).collect();
            toys.extend((0..5).map(|i| games::marble(if i == 2 { 3.0 } else { 2.2 }, i, d)));
            toys.extend(
                (0..3).map(|i| {
                    games::coin(1.6 - i as f32 * 0.25, ["10", "5", "1"][i as usize], i, d)
                }),
            );
            toys.extend((0..2).map(|i| games::pawn(3.4, [[200, 40, 40], [40, 90, 180]][i], d)));
            side_by_side(toys, 1.0)
        }),
        floor("cards", |d| {
            let card = |bend, seed| games::playing_card(Vec2::new(12.0, 17.0), bend, seed, d);
            side_by_side(
                vec![card(0.0, 1), card(0.0, 5), card(2.5, 2), card(2.5, 3)],
                2.0,
            )
        }),
        floor("jigsaw", |d| {
            let mut out = Piece::default();
            for (column, row) in [(0, 0), (1, 0), (0, 1), (2, 1), (1, 2)] {
                let at = Vec3::new(column as f32, 0.0, -row as f32) * 6.0;
                out.place(
                    games::jigsaw_piece(6.0, column, row, d).piece,
                    Transform::from_translation(at),
                );
            }
            out
        }),
        floor("soda_spill", soda_spill),
        floor("snack_bowl", |d| kitchen::snack_bowl(8.0, true, 1, d).piece),
        floor("paper_cup", |d| kitchen::paper_cup(1, d).piece),
        floor("balls", |d| {
            side_by_side(
                vec![
                    spinning::play_ball(7.0, 0, d),
                    spinning::play_ball(7.0, 2, d),
                    spinning::bouncy_ball(2.4, 1, d),
                    spinning::bouncy_ball(2.4, 3, d),
                ],
                2.0,
            )
        }),
        floor("spinners", |d| {
            side_by_side(
                vec![
                    spinning::spinning_top(3.4, 0.0, 1, d),
                    spinning::spinning_top(3.4, 0.72, 2, d),
                    spinning::yo_yo(1, d),
                    spinning::yo_yo(3, d),
                ],
                3.0,
            )
        }),
        floor("train", toy_train),
        floor("train_oval", |d| {
            let mut out = train::train_oval(34.0, 20.0, d);
            let stock = train::train(3, 1, d);
            // Each carriage stands on the place of the oval that its middle has reached.
            for (toy, at) in &stock.places {
                let place = train::on_oval(34.0, 20.0, 30.0 - at.translation.z);
                out.place(stock.toys[*toy].piece.clone(), place);
            }
            out
        }),
        floor("robot", |d| figures::robot(0, d).piece),
        floor("robots", |d| {
            side_by_side((0..4).map(|i| figures::robot(i, d)).collect(), 4.0)
        }),
        floor("rocket", |d| figures::rocket(0, d).piece),
        floor("rockets", |d| {
            side_by_side((0..3).map(|i| figures::rocket(i, d)).collect(), 4.0)
        }),
        floor("dinosaur", |d| figures::dinosaur(0, d).piece),
        floor("dinosaurs", |d| {
            side_by_side((0..3).map(|i| figures::dinosaur(i, d)).collect(), 5.0)
        }),
        floor("stick_gate", |d| sticks::stick_gate(18.0, 13.0, d).piece),
        floor("stick_crane", |d| sticks::stick_crane(1, d).piece),
        floor("game_board", |d| {
            let mut out = board_game::game_board(44.0, 1, d).piece;
            let pile = board_game::card_pile(12, 3, d).frozen();
            out.place(pile, Transform::from_xyz(29.0, 0.0, 6.0));
            for (i, color) in [[214, 58, 52], [64, 140, 196], [246, 190, 52]]
                .into_iter()
                .enumerate()
            {
                let at = Vec3::new(-14.0 + i as f32 * 9.0, board_game::BOARD, 14.0);
                let pawn = games::pawn(4.2, color, d).piece;
                out.place(pawn, Transform::from_translation(at));
            }
            out
        }),
        floor("protractor", |d| {
            desk::protractor(9.0, [250, 150, 40], d).piece
        }),
        floor("scissors", |d| desk::scissors(0.55, [220, 50, 50], d).piece),
        floor("brick_fort", |d| brick_models::brick_fort(0, d)),
        floor("brick_heap", |d| heap::brick_heap(32, 11.0, 2, d)),
        floor("bin_of_bricks", |d| {
            heap::bin_of_bricks(Vec2::new(21.0, 27.0), 18.0, 1, d)
        }),
        floor("chunks", chunks),
        floor("drawings", |d| {
            let sheet = Vec2::new(21.0, 15.0);
            side_by_side((0..4).map(|i| art::drawing(sheet, i, d)).collect(), 2.0)
        }),
        floor("pencil_cup", |d| art::pencil_cup(1, d).piece),
        floor("track_tour", track_tour),
        floor("track_spiral", track_spiral),
        floor("track_loop", track_loop),
        floor("track_table", track_table),
    ]
}

/// Toys in one row along `X`, each standing on the floor.
fn side_by_side(toys: Vec<Toy>, gap: f32) -> Piece {
    let mut out = Piece::default();
    let mut x = 0.0;
    for toy in toys {
        let (lo, hi) = crate::furniture::bounds(&toy.piece).unwrap_or_default();
        out.place(toy.piece, Transform::from_xyz(x - lo.x, toy.rest, 0.0));
        x += hi.x - lo.x + gap;
    }
    out
}

/// An engine with three wagons on straight track.
fn toy_train(detail: Detail) -> Piece {
    let mut out = train::train(3, 0, detail).frozen();
    for i in 0..3 {
        let at = Transform::from_xyz(0.0, 0.0, 31.0 - i as f32 * 14.0);
        out.place(train::train_track(14.0, 0.0, detail), at);
    }
    let curve = Transform::from_xyz(0.0, 0.0, -11.0);
    out.place(train::train_track(16.0, 45.0, detail), curve);
    out
}

/// What is left of some props after a hit, spread out so that every chunk can be seen.
fn chunks(detail: Detail) -> Piece {
    let mut out = Piece::default();
    let toys = [
        letter_block(8.0, 3, detail),
        bricks::brick(UVec2::new(4, 2), bricks::COLORS[0], detail),
        stationery::pencil(19.0, 1, detail),
        books::book(Vec3::new(13.0, 1.8, 19.0), 2, detail),
        games::domino(0, 1, detail),
        kitchen::soda_can(2, detail),
    ];
    for (i, toy) in toys.iter().enumerate() {
        let row = i as f32 * 20.0 - 50.0;
        for chunk in shatter::shatter(toy, 5) {
            let at = Vec3::new(row, 1.0, 0.0) + chunk.at * 1.7;
            out.place(chunk.piece, Transform::from_translation(at));
        }
    }
    out
}

fn shoeboxes(detail: Detail) -> Piece {
    let size = Vec3::new(33.0, 12.0, 20.0);
    let mut out = cardboard::shoebox(size, 1, true, detail).piece;
    let closed = Transform::from_xyz(44.0, 0.0, 0.0);
    out.place(cardboard::shoebox(size, 2, false, detail).piece, closed);
    out.place(
        cardboard::shoebox_lid(size, 2, detail).piece,
        closed * Transform::from_xyz(0.0, size.y - 3.0, 0.0),
    );
    out.place(
        cardboard::shoebox_lid(size, 1, detail).piece,
        Transform::from_xyz(4.0, 0.0, 26.0).with_rotation(Quat::from_rotation_y(0.3)),
    );
    out
}

/// The can in its puddle.
fn soda_spill(detail: Detail) -> Piece {
    let mut out = kitchen::puddle(13.0, 3, detail);
    let can = kitchen::soda_can(2, detail);
    let turn = Quat::from_rotation_y(0.7);
    out.place(
        can.piece,
        Transform::from_xyz(-5.0, can.rest, 5.0).with_rotation(turn),
    );
    out
}

/// Six different blocks side by side.
fn letter_blocks(detail: Detail) -> Piece {
    let mut out = Piece::default();
    for i in 0..6 {
        let at = Vec3::new((i % 3) as f32 * 11.0 - 11.0, 0.0, (i / 3) as f32 * 11.0);
        let turn = Quat::from_rotation_y(0.35 - i as f32 * 0.9);
        let toy = letter_block(if i == 4 { 6.0 } else { 8.0 }, i * 7 + 1, detail);
        out.place(
            toy.piece,
            Transform::from_translation(at).with_rotation(turn),
        );
    }
    out
}

fn on_floor(route: &track::Route, detail: Detail) -> Piece {
    track::build(route, &Style::default(), &|_| Some(0.0), detail).piece
}

/// Booster, banked curves, a hill, a jump and a place where another lane joins.
fn track_tour(detail: Detail) -> Piece {
    let route = Walk::new(Vec3::new(20.0, DECK, 80.0), 0.0)
        .straight(20.0)
        .booster(110.0)
        .straight(12.0)
        .hump(5.0, 40.0)
        .left(32.0, 180.0)
        .rise(18.0, 60.0)
        .left(30.0, 90.0)
        .kicker(16.0, 45.0)
        .jump(28.0, 6.0, 16.0)
        .straight(8.0)
        .climb_at(0.0, 45.0)
        .straight(14.0)
        .finish()
        .with_ends(End::Apron, End::Open)
        .open_rail(0, Side::Right, 40.0, 52.0);
    on_floor(&route, detail)
}

fn track_spiral(detail: Detail) -> Piece {
    let route = Walk::new(Vec3::new(0.0, 62.0, 30.0), 0.0)
        .straight(16.0)
        .spiral_left(30.0, 720.0, -58.0)
        .straight(16.0)
        .finish()
        .with_ends(End::Plate { height: 4.0 }, End::Open);
    on_floor(&route, detail)
}

fn track_loop(detail: Detail) -> Piece {
    let route = Walk::new(Vec3::new(0.0, DECK, 60.0), 0.0)
        .straight(12.0)
        .booster(110.0)
        .straight(14.0)
        .loop_the_loop(14.0, 1.0)
        .straight(26.0)
        .finish()
        .with_ends(End::Apron, End::Apron);
    on_floor(&route, detail)
}

/// A lane that leaves a table top, clamped to its edge.
fn track_table(detail: Detail) -> Piece {
    let route = Walk::new(Vec3::new(0.0, 20.0 + DECK, 14.0), 0.0)
        .straight(20.0)
        .left(28.0, 60.0)
        .finish()
        .with_ends(End::Apron, End::Open);
    let style = Style {
        clamps: vec![Clamp {
            run: 0,
            s: 8.0,
            thickness: 4.0,
            table_ahead: false,
        }],
        ..default()
    };
    let ground = |p: Vec3| Some(if p.z > 6.0 { 20.0 } else { 0.0 });
    let mut piece = track::build(&route, &style, &ground, detail).piece;
    piece.add_board(
        detail,
        "table",
        Vec3::new(0.0, 18.0, 26.0),
        Vec3::new(24.0, 2.0, 20.0),
        crate::surface::SurfaceKind::OakVarnish,
        default(),
    );
    piece
}
