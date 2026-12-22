//! A dozen book covers nobody has read.

use super::Sheet;
use crate::textures::canvas::shape::{circle, curve, ellipse, line, plate, polygon, rect};
use crate::textures::canvas::{Canvas, Type};
use crate::textures::motifs::{car, cat, cloud, moon, planet, sparkle, sprig};
use crate::textures::text::Font;

pub const COVER: [f32; 2] = [15.6, 20.8];
const W: f32 = COVER[0];
const H: f32 = COVER[1];
const MID: f32 = 0.5 * W;
const PAPER: u32 = 0xf4ead6;

/// Title in lines, writer, ground, ink, accent.
struct Cover {
    title: &'static [&'static str],
    by: &'static str,
    ground: u32,
    ink: u32,
    accent: u32,
    font: Font,
    /// Height of a capital of the title, and where its first line stands.
    size: f32,
    top: f32,
    picture: fn(&mut Canvas, &Cover),
}

const COVERS: [Cover; 12] = [
    Cover {
        title: &["Advanced", "Parking"],
        by: "for very small cars",
        ground: 0x2f6f73,
        ink: PAPER,
        accent: 0xf0b43c,
        font: Font::Black,
        size: 1.55,
        top: 3.4,
        picture: parking,
    },
    Cover {
        title: &["101 Uses", "for One", "Sock"],
        by: "the other one is not discussed",
        ground: 0xe9c46a,
        ink: 0x2b2d3a,
        accent: 0xc9422f,
        font: Font::Black,
        size: 1.45,
        top: 3.1,
        picture: sock,
    },
    Cover {
        title: &["MOON"],
        by: "an owner's manual",
        ground: 0x1c2544,
        ink: PAPER,
        accent: 0xe8d59a,
        font: Font::Serif,
        size: 2.5,
        top: 4.4,
        picture: big_moon,
    },
    Cover {
        title: &["Where Is the", "Screwdriver?"],
        by: "a mystery in nine drawers",
        ground: 0x23272f,
        ink: 0xf2d98d,
        accent: 0xb8372c,
        font: Font::Serif,
        size: 1.12,
        top: 3.0,
        picture: screwdriver,
    },
    Cover {
        title: &["A BRIEF", "HISTORY OF", "TUESDAY"],
        by: "volume one: the morning",
        ground: 0xb23a2e,
        ink: PAPER,
        accent: 0xf0c05a,
        font: Font::Black,
        size: 1.3,
        top: 3.0,
        picture: clock,
    },
    Cover {
        title: &["The Dinosaur", "Who Paid", "Taxes"],
        by: "with forms to fill in",
        ground: 0x8fb996,
        ink: 0x21392f,
        accent: 0xf4ead6,
        font: Font::Black,
        size: 1.12,
        top: 2.6,
        picture: dinosaur,
    },
    Cover {
        title: &["Knots", "I Regret"],
        by: "photographs by the rope",
        ground: 0xdfd3bd,
        ink: 0x2f4858,
        accent: 0xb4683b,
        font: Font::Serif,
        size: 1.55,
        top: 3.4,
        picture: knot,
    },
    Cover {
        title: &["QUIET", "TRAINS"],
        by: "shhh",
        ground: 0x3d5a80,
        ink: PAPER,
        accent: 0xee8959,
        font: Font::Black,
        size: 1.8,
        top: 3.6,
        picture: train,
    },
    Cover {
        title: &["Ten Small", "Puddles"],
        by: "nine if it stays dry",
        ground: 0xbfd7e2,
        ink: 0x274060,
        accent: 0x5d9bc0,
        font: Font::Black,
        size: 1.5,
        top: 3.3,
        picture: puddles,
    },
    Cover {
        title: &["How to Fold", "a Map"],
        by: "abridged",
        ground: 0xf0e2c0,
        ink: 0x3a3a3a,
        accent: 0x5a8f6b,
        font: Font::BlackItalic,
        size: 1.3,
        top: 3.0,
        picture: map,
    },
    Cover {
        title: &["The Cat", "Has Notes"],
        by: "a management guide",
        ground: 0x6b4c7a,
        ink: PAPER,
        accent: 0xf0b43c,
        font: Font::Black,
        size: 1.5,
        top: 3.3,
        picture: office_cat,
    },
    Cover {
        title: &["SPOONS", "OF THE", "NORTH"],
        by: "an atlas",
        ground: 0x4a5d4e,
        ink: 0xe9e1c9,
        accent: 0xc9a45c,
        font: Font::Serif,
        size: 1.45,
        top: 3.1,
        picture: spoons,
    },
];

pub const COUNT: usize = COVERS.len();

pub fn draw(s: &mut Sheet, index: usize) {
    let cover = &COVERS[index % COUNT];
    let c = &mut s.ink;
    c.fill(&rect(0.0, 0.0, W, H), cover.ground);
    (cover.picture)(c, cover);
    for (i, text) in cover.title.iter().enumerate() {
        let y = cover.top + 1.42 * cover.size * i as f32;
        c.text(text, Type::new(cover.font, cover.size), [MID, y], cover.ink);
    }
    c.text(
        cover.by,
        Type::new(Font::Bold, 0.44).spaced(0.05),
        [MID, H - 1.1],
        cover.ink,
    );
}

fn parking(c: &mut Canvas, k: &Cover) {
    c.fill(&rect(0.0, 7.4, W, 11.0), 0x234f54);
    for i in 0..6 {
        c.fill(&rect(1.1 + 2.62 * i as f32, 8.2, 0.2, 8.6), PAPER);
    }
    // Eight free places, and it stands across two of them.
    for (i, rgb) in [(0, 0xb8372c), (4, 0xd9d2c0)] {
        c.at([2.5 + 2.62 * i as f32, 12.5], 0.0, 1.0, |c| {
            from_above(c, rgb)
        });
    }
    c.at([8.0, 12.6], 24.0, 1.0, |c| from_above(c, k.accent));
}

fn from_above(c: &mut Canvas, rgb: u32) {
    for (x, y) in [(-0.95, -1.6), (0.95, -1.6), (-0.95, 1.6), (0.95, 1.6)] {
        c.fill(&plate(x, y, 0.42, 1.0, 0.12), 0x17191d);
    }
    c.fill(&plate(0.0, 0.0, 1.95, 5.0, 0.6), rgb);
    c.fill(&plate(0.0, 0.35, 1.6, 2.5, 0.4), 0x1d2c33);
    c.fill(&plate(0.0, 0.45, 1.36, 1.35, 0.25), rgb);
}

fn sock(c: &mut Canvas, k: &Cover) {
    let sock = curve(
        &[
            [5.6, 8.4],
            [9.2, 8.4],
            [9.2, 12.6],
            [12.4, 14.4],
            [12.6, 16.6],
            [10.8, 17.4],
            [7.0, 16.6],
            [5.6, 14.4],
        ],
        true,
    );
    c.fill(&sock, k.accent);
    c.inside(&sock, |c| {
        for i in 0..5 {
            c.fill(&rect(4.0, 9.6 + 1.5 * i as f32, 10.0, 0.62), PAPER);
        }
        c.fill(&circle(12.6, 16.2, 1.7), k.ink);
        c.fill(&circle(6.0, 16.0, 1.5), k.ink);
    });
    c.fill(&plate(7.4, 8.4, 4.0, 1.1, 0.3), PAPER);
}

fn big_moon(c: &mut Canvas, k: &Cover) {
    c.fill(&circle(MID, 12.0, 5.0), k.accent);
    for (x, y, r) in [
        (5.8, 10.6, 1.0),
        (9.6, 9.6, 0.6),
        (9.2, 13.4, 1.4),
        (6.0, 14.4, 0.7),
        (11.2, 11.6, 0.5),
    ] {
        c.fill(&circle(x, y, r), 0xcdb877);
    }
    // Every manual needs numbers with lines.
    for (from, to, n) in [
        ([5.8, 10.6], [1.9, 8.2], "1"),
        ([9.2, 13.4], [13.6, 16.6], "2"),
        ([11.2, 11.6], [13.8, 9.4], "3"),
    ] {
        c.stroke(&line(&[from, to]), 0.07, PAPER);
        c.fill(&circle(to[0], to[1], 0.62), PAPER);
        c.text(
            n,
            Type::new(Font::Black, 0.62),
            [to[0], to[1] + 0.31],
            k.ground,
        );
    }
}

fn screwdriver(c: &mut Canvas, k: &Cover) {
    // A beam of light that finds nothing.
    c.fill(
        &polygon(&[[1.2, 8.0], [13.8, 11.2], [13.8, 17.6]]),
        0xf2d98d,
    );
    c.fill(&rect(0.0, 17.2, W, 0.12), k.ink);
    // Its outline, as on the floor of any crime scene.
    c.at([9.2, 13.6], 14.0, 1.0, |c| {
        let shape = polygon(&[
            [-3.6, -0.14],
            [-3.3, -0.2],
            [0.2, -0.2],
            [0.35, -0.5],
            [0.8, -0.75],
            [3.6, -0.7],
            [4.0, -0.4],
            [4.0, 0.4],
            [3.6, 0.7],
            [0.8, 0.75],
            [0.35, 0.5],
            [0.2, 0.2],
            [-3.3, 0.2],
            [-3.6, 0.14],
        ]);
        c.dashes(&shape, 0.13, 0.36, 0.2, k.accent);
    });
    c.fill(&plate(1.5, 7.9, 1.6, 0.9, 0.2), 0x6d7178);
}

fn clock(c: &mut Canvas, k: &Cover) {
    c.fill(&circle(MID, 13.4, 4.3), k.accent);
    c.fill(&circle(MID, 13.4, 3.8), PAPER);
    for i in 0..12 {
        c.at([MID, 13.4], 30.0 * i as f32, 1.0, |c| {
            c.fill(&rect(-0.12, -3.5, 0.24, 0.7), 0x3b2320)
        });
    }
    c.at([MID, 13.4], -62.0, 1.0, |c| {
        c.fill(&plate(0.0, -0.9, 0.36, 2.2, 0.18), 0x3b2320)
    });
    c.at([MID, 13.4], 38.0, 1.0, |c| {
        c.fill(&plate(0.0, -1.35, 0.24, 3.2, 0.12), 0x3b2320)
    });
    c.fill(&circle(MID, 13.4, 0.32), k.ground);
}

fn dinosaur(c: &mut Canvas, k: &Cover) {
    // Long neck, short temper.
    let body = curve(
        &[
            [1.0, 16.9],
            [3.0, 14.6],
            [5.4, 12.6],
            [8.2, 12.2],
            [9.8, 11.2],
            [10.5, 8.8],
            [12.0, 7.8],
            [13.8, 8.5],
            [13.6, 9.5],
            [12.2, 9.7],
            [11.9, 12.0],
            [11.0, 14.2],
            [10.4, 17.2],
            [9.1, 17.2],
            [8.8, 15.4],
            [6.3, 15.5],
            [5.9, 17.2],
            [4.6, 17.2],
            [4.4, 15.4],
            [2.6, 16.6],
        ],
        true,
    );
    c.fill(&body, k.ink);
    c.fill(&circle(12.5, 8.6, 0.2), k.ground);
    // The form.
    c.at([13.0, 13.6], 9.0, 1.0, |c| {
        c.fill(&rect(-1.3, -1.8, 2.6, 3.5), k.accent);
        for i in 0..5 {
            c.fill(
                &rect(
                    -1.0,
                    -1.3 + 0.55 * i as f32,
                    if i == 4 { 0.9 } else { 2.0 },
                    0.13,
                ),
                0x7d8a80,
            );
        }
    });
    c.fill(&rect(0.0, 17.1, W, 0.16), k.ink);
}

fn knot(c: &mut Canvas, k: &Cover) {
    let rope = curve(
        &[
            [-1.0, 15.8],
            [3.4, 14.6],
            [6.0, 10.4],
            [10.0, 10.2],
            [10.8, 13.4],
            [7.4, 15.6],
            [4.6, 12.8],
            [7.6, 9.0],
            [11.8, 11.2],
            [12.2, 14.8],
            [17.0, 13.0],
        ],
        false,
    );
    c.stroke(&rope, 1.25, k.ink);
    c.stroke(&rope, 1.0, k.accent);
    c.dashes(&rope, 0.55, 0.05, 0.62, 0x7d431f);
}

fn train(c: &mut Canvas, k: &Cover) {
    c.at([11.6, 9.4], 0.0, 1.7, |c| moon(c, 0xf3e2ae, 0x3d5a80));
    for (x, y) in [(2.4, 9.2), (5.0, 8.4), (7.6, 10.0), (14.2, 12.6)] {
        c.at([x, y], 0.0, 0.3, |c| sparkle(c, PAPER));
    }
    c.fill(&rect(0.0, 16.6, W, 0.22), k.ink);
    for i in 0..12 {
        c.fill(&rect(0.3 + 1.35 * i as f32, 16.82, 0.7, 0.2), k.ink);
    }
    for (x, rgb) in [(1.2, 0x2a4263), (6.1, 0x2a4263), (11.0, k.accent)] {
        c.fill(&plate(x + 2.0, 14.9, 4.4, 2.2, 0.45), rgb);
        for w in 0..3 {
            c.fill(
                &plate(x + 0.75 + 1.22 * w as f32, 14.6, 0.8, 0.72, 0.12),
                0xf3e2ae,
            );
        }
        for w in [0.8, 3.1] {
            c.fill(&circle(x + w, 16.2, 0.45), 0x17202f);
        }
    }
}

fn puddles(c: &mut Canvas, k: &Cover) {
    for (i, (x, y, r)) in [
        (3.4, 9.2, 1.7),
        (8.6, 8.8, 1.2),
        (12.6, 9.8, 1.5),
        (5.8, 11.6, 1.0),
        (9.8, 12.0, 1.8),
        (2.6, 13.4, 1.3),
        (6.2, 14.9, 1.6),
        (13.2, 14.0, 1.1),
        (10.6, 16.2, 1.4),
        (3.2, 17.2, 0.9),
    ]
    .into_iter()
    .enumerate()
    {
        c.fill(&ellipse(x, y, r, 0.52 * r), k.accent);
        c.stroke(
            &ellipse(x + 0.1 * r, y - 0.03, 0.55 * r, 0.26 * r),
            0.09,
            PAPER,
        );
        if i == 4 {
            c.at([x, y - 0.6], 0.0, 0.8, |c| car(c, 0xc9422f, PAPER, k.ink));
        }
    }
}

fn map(c: &mut Canvas, k: &Cover) {
    // Folded wrong, as every map.
    for i in 0..4 {
        let x = 2.2 + 2.8 * i as f32;
        let lean = if i % 2 == 0 { 0.7 } else { -0.7 };
        let panel = polygon(&[
            [x, 8.6 + lean],
            [x + 2.8, 8.6 - lean],
            [x + 2.8, 15.8 - lean],
            [x, 15.8 + lean],
        ]);
        c.fill(&panel, if i % 2 == 0 { k.accent } else { 0x477456 });
        c.inside(&panel, |c| {
            c.stroke(
                &curve(
                    &[
                        [0.0, 11.0],
                        [4.0, 12.4],
                        [7.0, 10.0],
                        [10.0, 13.6],
                        [15.0, 12.0],
                    ],
                    false,
                ),
                0.36,
                0x7fb6cf,
            );
            c.stroke(
                &curve(
                    &[
                        [2.0, 15.0],
                        [5.0, 13.6],
                        [8.0, 14.4],
                        [11.0, 10.4],
                        [14.0, 9.4],
                    ],
                    false,
                ),
                0.16,
                0xf6e3a1,
            );
        });
    }
    c.at([12.4, 15.6], 26.0, 1.0, |c| {
        c.fill(
            &polygon(&[[-0.6, -1.6], [2.0, -1.2], [1.7, 1.8], [-0.8, 1.3]]),
            0x477456,
        );
    });
}

fn office_cat(c: &mut Canvas, k: &Cover) {
    c.at([MID, 12.0], 0.0, 3.4, |c| cat(c, 0x261c2d, k.accent));
    c.fill(&plate(MID, 16.6, 12.6, 1.5, 0.2), 0x3f2c49);
    c.at([3.6, 14.6], -8.0, 1.0, |c| {
        c.fill(&rect(-1.2, -1.5, 2.4, 3.0), PAPER);
        c.text("NO.", Type::new(Font::Black, 0.7), [0.0, 0.3], 0xb8372c);
    });
    c.fill(
        &polygon(&[
            [MID - 0.35, 12.2],
            [MID + 0.35, 12.2],
            [MID + 0.5, 14.6],
            [MID, 15.3],
            [MID - 0.5, 14.6],
        ]),
        k.accent,
    );
}

fn spoons(c: &mut Canvas, k: &Cover) {
    for (i, tall) in [6.2, 7.6, 9.0, 7.0, 5.6].into_iter().enumerate() {
        let x = 2.7 + 2.55 * i as f32;
        let foot = 18.2;
        c.fill(
            &plate(x, foot - 0.4 * tall, 0.34, 0.8 * tall, 0.17),
            k.accent,
        );
        c.fill(&ellipse(x, foot - 0.86 * tall, 0.78, 1.15), k.accent);
        c.fill(&ellipse(x + 0.08, foot - 0.87 * tall, 0.55, 0.88), 0x9a7a3c);
    }
    for x in [1.4, 13.9] {
        c.at([x, 10.2], 0.0, 0.8, |c| sprig(c, k.ink));
    }
    c.at([MID, 8.4], 0.0, 0.01, |c| planet(c, k.accent, k.ink, k.ink));
    c.at([3.4, 9.3], 0.0, 0.01, |c| cloud(c, k.ink));
}
