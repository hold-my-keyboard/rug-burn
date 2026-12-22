//! A board game, its cards, and a sheet of stickers.

use super::Sheet;
use crate::textures::canvas::shape::{circle, curve, line, plate, polygon, rect, star};
use crate::textures::canvas::{Canvas, Type};
use crate::textures::motifs::{car, cat, cloud, moon, planet, rocket, rounded_star, sparkle};
use crate::textures::text::Font;

pub const BOARD: [f32; 2] = [40.0, 40.0];
pub const CARD: [f32; 2] = [6.2, 9.2];
pub const STICKERS: [f32; 2] = [21.0, 27.0];
/// Event cards; one more is the back.
pub const CARDS: usize = 9;

const PAPER: u32 = 0xf5ecd9;
const INK: u32 = 0x262a38;
const COLORS: [u32; 5] = [0xc9422f, 0xf0b43c, 0x3d8f7f, 0x3f6fae, 0xe7e0cf];

/// What happens on a field, in very few words.
const FIELDS: [(usize, &str, &str); 12] = [
    (4, "RED LIGHT", "wait. longer."),
    (8, "SHORT CUT", "go back 3"),
    (12, "LOST SCREW", "look for it"),
    (16, "SNACK", "miss a turn"),
    (20, "RAMP", "forward 5"),
    (24, "THE CAT", "start again"),
    (28, "DETOUR", "why not"),
    (32, "NAP TIME", "all miss a turn"),
    (36, "LOUD HORN", "push someone"),
    (40, "FLAT TYRE", "hop"),
    (43, "RAIN", "blame the map"),
    (46, "NEARLY", "go back 9"),
];

/// "Detour": a road that takes its time to the middle.
pub fn board(s: &mut Sheet) {
    let c = &mut s.ink;
    let [w, h] = BOARD;
    c.fill(&rect(0.0, 0.0, w, h), 0x2f6f68);
    c.stroke(&plate(w / 2.0, h / 2.0, w - 1.0, h - 1.0, 1.0), 0.25, PAPER);
    for (x, y, k) in [
        (9.6, 9.4, 1.2),
        (30.2, 30.4, 1.3),
        (30.8, 10.2, 0.9),
        (9.2, 30.4, 1.0),
    ] {
        c.at([x, y], 0.0, k, |c| cloud(c, 0x3f8077));
    }
    // The road: a square spiral of fields, 3.4 cm each, two rounds and then the goal.
    let mut fields: Vec<[f32; 2]> = Vec::new();
    let step = 3.6;
    for ring in 0..2 {
        let inset = 3.2 + 7.0 * ring as f32;
        let count = ((w - 2.0 * inset) / step).round() as usize;
        let at = |k: usize| inset + (w - 2.0 * inset) * k as f32 / count as f32;
        for k in 0..count {
            fields.push([at(k), inset]);
        }
        for k in 0..count {
            fields.push([w - inset, at(k)]);
        }
        for k in 0..count {
            fields.push([w - at(k), h - inset]);
        }
        // The last side stops one field early and leads inward.
        for k in 0..count - 1 {
            fields.push([inset, h - at(k)]);
        }
    }
    let road: Vec<[f32; 2]> = fields.clone();
    c.stroke(&line(&road), 3.5, INK);
    c.stroke(&line(&road), 3.2, 0x20443f);
    for (i, [x, y]) in fields.iter().enumerate() {
        let rgb = COLORS[i % COLORS.len()];
        c.fill(&plate(*x, *y, 3.1, 3.1, 0.35), rgb);
        let dark = matches!(i % COLORS.len(), 1 | 4);
        let ink = if dark { INK } else { PAPER };
        c.text(
            &(i + 1).to_string(),
            Type::new(Font::Black, 0.42).left(),
            [x - 1.32, y - 0.82],
            ink,
        );
        if let Some((_, name, what)) = FIELDS.iter().find(|(n, ..)| *n == i + 1) {
            c.text(name, Type::new(Font::Black, 0.32), [*x, y + 0.28], ink);
            c.text(what, Type::new(Font::Bold, 0.23), [*x, y + 0.82], ink);
        } else if i % 7 == 3 {
            c.at([*x, y + 0.35], 0.0, 0.85, |c| rounded_star(c, ink));
        } else if i % 7 == 5 {
            c.at([*x, y + 0.45], 0.0, 1.0, |c| car(c, ink, rgb, ink));
        }
    }
    if let Some([x, y]) = fields.first() {
        c.fill(&plate(*x, *y, 3.1, 3.1, 0.35), PAPER);
        c.text("START", Type::new(Font::Black, 0.62), [*x, y + 0.05], INK);
        c.text("sorry", Type::new(Font::Bold, 0.3), [*x, y + 0.75], INK);
    }
    // The last field leads into the middle.
    if let Some([x, y]) = fields.last() {
        c.stroke(&line(&[[*x, *y], [14.0, *y]]), 3.2, 0x20443f);
        c.fill(&plate(*x, *y, 3.1, 3.1, 0.35), COLORS[3]);
        c.text(
            "SO CLOSE",
            Type::new(Font::Black, 0.36),
            [*x, y + 0.2],
            PAPER,
        );
    }
    // The middle.
    c.fill(&plate(20.0, 20.0, 15.6, 15.6, 1.2), INK);
    c.fill(&plate(20.0, 20.0, 15.0, 15.0, 1.0), PAPER);
    c.fill(&star(20.0, 21.0, 4.5, 3.5, 20), 0xf0b43c);
    c.at([20.0, 20.9], -4.0, 2.9, |c| car(c, 0xc9422f, PAPER, INK));
    c.text(
        "DETOUR",
        Type::new(Font::BlackItalic, 1.85).spaced(0.03),
        [20.12, 16.35],
        INK,
    );
    c.text(
        "DETOUR",
        Type::new(Font::BlackItalic, 1.85).spaced(0.03),
        [20.0, 16.2],
        0xc9422f,
    );
    c.text(
        "the long way home, for 2 to 6 drivers",
        Type::new(Font::Bold, 0.42),
        [20.0, 26.5],
        INK,
    );
}

const EVENTS: [(&str, [&str; 3]); CARDS - 1] = [
    ("HONK", ["Everybody moves", "one field away", "from you."]),
    ("GOOD NEWS", ["There is none.", "Draw again.", ""]),
    (
        "SHORT CUT",
        ["Go back three", "fields. It looked", "shorter."],
    ),
    ("FULL TANK", ["Forward five.", "Do not ask", "of what."]),
    ("THE CAT", ["It sits on the", "board. The game", "is over."]),
    ("TAILWIND", ["Somebody opened", "a door. Forward", "two."]),
    ("NEW RULE", ["Invent one.", "It counts until", "lunch."]),
    (
        "REVERSE",
        ["Play on in the", "other direction,", "looking calm."],
    ),
];

/// Event cards; index 0 is the back.
pub fn card(s: &mut Sheet, index: usize) {
    let c = &mut s.ink;
    let [w, h] = CARD;
    let mid = 0.5 * w;
    c.fill(&rect(-0.2, -0.2, w + 0.4, h + 0.4), PAPER);
    let field = plate(mid, 0.5 * h, w - 0.7, h - 0.7, 0.35);
    if index == 0 {
        c.fill(&field, 0x2f6f68);
        c.inside(&field, |c| {
            for j in 0..7 {
                for i in 0..5 {
                    let shift = if j % 2 == 0 { 0.0 } else { 0.65 };
                    c.at(
                        [0.5 + 1.3 * i as f32 + shift, 0.8 + 1.27 * j as f32],
                        0.0,
                        0.42,
                        |c| car(c, 0x4a8a82, 0x2f6f68, 0x4a8a82),
                    );
                }
            }
        });
        c.fill(&plate(mid, 0.5 * h, 4.4, 1.5, 0.3), PAPER);
        c.text(
            "DETOUR",
            Type::new(Font::BlackItalic, 0.72),
            [mid, 0.5 * h + 0.36],
            0xc9422f,
        );
        return;
    }
    let (name, lines) = EVENTS[(index - 1) % EVENTS.len()];
    let rgb = COLORS[(index - 1) % 4];
    c.fill(&field, rgb);
    c.fill(&plate(mid, 3.6, w - 1.3, 3.9, 0.25), PAPER);
    c.at([mid, 3.6], 0.0, 1.35, |c| match index {
        1 => c.stroke(
            &curve(&[[-1.2, 0.2], [-0.4, -0.7], [0.4, 0.7], [1.2, -0.2]], false),
            0.24,
            rgb,
        ),
        2 => cloud(c, rgb),
        3 => c.stroke(
            &curve(
                &[
                    [-1.2, 0.9],
                    [-1.0, -0.8],
                    [0.0, 0.6],
                    [1.0, -0.8],
                    [1.2, 0.9],
                ],
                false,
            ),
            0.2,
            rgb,
        ),
        4 | 8 => car(c, rgb, PAPER, INK),
        5 => cat(c, INK, 0xf0b43c),
        6 => {
            for (y, x) in [(-0.6, 1.2), (0.0, 0.8), (0.6, 1.2)] {
                c.stroke(
                    &curve(
                        &[[-1.2, y], [0.0, y - 0.1], [x, y - 0.05], [x + 0.1, y - 0.5]],
                        false,
                    ),
                    0.16,
                    rgb,
                );
            }
        }
        _ => rounded_star(c, rgb),
    });
    let dark = (index - 1) % 4 == 1;
    let ink = if dark { INK } else { PAPER };
    c.text(name, Type::new(Font::Black, 0.56), [mid, 6.55], ink);
    for (i, text) in lines.iter().enumerate() {
        c.text(
            text,
            Type::new(Font::Bold, 0.31),
            [mid, 7.2 + 0.52 * i as f32],
            ink,
        );
    }
}

/// A sticker sheet with some already gone.
pub fn stickers(s: &mut Sheet) {
    let c = &mut s.ink;
    let [w, h] = STICKERS;
    c.fill(&rect(0.0, 0.0, w, h), 0xdfe3e2);
    c.text(
        "STICKERS",
        Type::new(Font::BlackItalic, 1.2).left(),
        [1.0, 2.1],
        0xc9422f,
    );
    c.text(
        "not for the wall. or the cat.",
        Type::new(Font::Bold, 0.4).left(),
        [1.0, 2.95],
        INK,
    );
    let mut spot = |x: f32, y: f32, r: f32, gone: bool, art: &dyn Fn(&mut Canvas)| {
        if gone {
            // Only the backing paper is left, a little shinier.
            c.stroke(&circle(x, y, r), 0.05, 0xb9bfbe);
            c.fill(&circle(x, y, r), 0xcfd6d5);
            return;
        }
        c.fill(&circle(x, y, r), 0xffffff);
        c.at([x, y], 0.0, 0.82 * r, |c| art(c));
    };
    let car_red = |c: &mut Canvas| car(c, 0xc9422f, 0xcfe7ec, INK);
    let car_blue = |c: &mut Canvas| car(c, 0x3f6fae, 0xf5ecd9, INK);
    let ship = |c: &mut Canvas| rocket(c, 0xf5ecd9, 0xc9422f, 0x3f86a8);
    let world = |c: &mut Canvas| planet(c, 0xf0b43c, 0xc9422f, 0x3f6fae);
    let night = |c: &mut Canvas| moon(c, 0xe9c65a, INK);
    let kitty = |c: &mut Canvas| cat(c, INK, 0xf0b43c);
    let shine = |c: &mut Canvas| rounded_star(c, 0xf0b43c);
    let glint = |c: &mut Canvas| sparkle(c, 0x3d8f7f);
    let bolt = |c: &mut Canvas| {
        c.fill(
            &polygon(&[
                [0.25, -1.0],
                [-0.6, 0.15],
                [-0.05, 0.15],
                [-0.25, 1.0],
                [0.6, -0.2],
                [0.05, -0.2],
            ]),
            0xf0a020,
        )
    };
    let number = |c: &mut Canvas| c.text("64", Type::new(Font::Black, 0.95), [0.0, 0.48], INK);
    let nope = |c: &mut Canvas| c.text("NO", Type::new(Font::Black, 0.8), [0.0, 0.4], 0xc9422f);
    let fine = |c: &mut Canvas| {
        c.text(
            "FINE",
            Type::new(Font::BlackItalic, 0.55),
            [0.0, 0.28],
            0x3d8f7f,
        )
    };
    spot(3.4, 6.4, 2.3, false, &car_red);
    spot(8.6, 5.9, 1.9, false, &world);
    spot(13.0, 6.6, 2.0, true, &shine);
    spot(17.9, 6.2, 2.3, false, &ship);
    spot(2.9, 11.3, 1.8, false, &bolt);
    spot(7.6, 10.9, 2.4, false, &kitty);
    spot(12.8, 11.6, 2.2, false, &number);
    spot(17.9, 11.2, 1.9, true, &glint);
    spot(3.6, 16.3, 2.4, true, &night);
    spot(8.7, 16.0, 1.9, false, &shine);
    spot(13.3, 16.5, 2.0, false, &nope);
    spot(17.8, 16.1, 2.3, false, &car_blue);
    spot(3.0, 21.4, 1.9, false, &glint);
    spot(7.6, 21.1, 2.2, false, &night);
    spot(12.6, 21.6, 2.3, false, &fine);
    spot(17.7, 21.2, 2.0, true, &bolt);
    for i in 0..9 {
        spot(
            1.7 + 2.2 * i as f32,
            25.2,
            0.85,
            i % 4 == 2,
            if i % 2 == 0 { &shine } else { &bolt },
        );
    }
}
