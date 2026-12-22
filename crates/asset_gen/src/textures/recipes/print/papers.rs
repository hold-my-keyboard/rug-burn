//! Six pages from a school bag: drawings, plans, a test and an apology.

use super::Sheet;
use super::homework::{apology, lap_times, maths_test};
use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::{all, circle, curve, line, plate, polygon, rect, star};
use crate::textures::motifs::car;
use crate::textures::scrawl::{Hand, write, write_centred};

pub const SIZE: [f32; 2] = [21.0, 29.7];

pub const PEN: u32 = 0x2b4aa0;
pub const RED: u32 = 0xc23a34;
pub const PENCIL: u32 = 0x4a4a4e;

pub const fn hand(height: f32, pen: f32, rgb: u32, wobble: f32) -> Hand {
    Hand {
        height,
        pen,
        rgb,
        wobble,
    }
}

pub fn ruled(c: &mut Canvas) {
    for i in 0..36 {
        c.fill(&rect(0.0, 2.6 + 0.75 * i as f32, SIZE[0], 0.026), 0x9db4d2);
    }
    c.fill(&rect(2.6, 0.0, 0.03, SIZE[1]), 0xd98a86);
    // Holes for the binder.
    for y in [7.0, 22.7] {
        c.fill(&circle(1.0, y, 0.3), 0x6d675e);
    }
}

pub fn squared(c: &mut Canvas) {
    for i in 0..60 {
        let at = 0.35 + 0.5 * i as f32;
        c.fill(&rect(0.0, at, SIZE[0], 0.018), 0xa9bdd6);
        c.fill(&rect(at, 0.0, 0.018, SIZE[1]), 0xa9bdd6);
    }
}

pub fn draw(s: &mut Sheet, index: usize) {
    match index {
        0 => family(s),
        1 => secret_plan(s),
        2 => maths_test(s),
        3 => apology(s),
        4 => lap_times(s),
        _ => map_of_the_room(s),
    }
}

/// Fills a shape the way crayons do: strokes to and fro inside the outline.
pub fn colour_in(c: &mut Canvas, shape: &tiny_skia::Path, rgb: u32, pen: f32) {
    let b = shape.bounds();
    c.inside(shape, |c| {
        let mut points = Vec::new();
        let reach = b.width() + b.height();
        let step = 1.15 * pen;
        let mut at = 0.0;
        let mut side = false;
        while at < reach {
            let (a, d) = (
                [b.left() + at, b.top() - 0.2],
                [b.left() + at - b.height() - 0.2, b.bottom() + 0.2],
            );
            let wobble = 0.12 * (at * 5.3).sin();
            if side {
                points.extend([[a[0] + wobble, a[1]], d]);
            } else {
                points.extend([d, [a[0] - wobble, a[1]]]);
            }
            side = !side;
            at += step;
        }
        c.stroke(&line(&points), pen, rgb);
    });
    c.stroke(shape, 0.8 * pen, rgb);
}

/// Everybody is here, including the car.
fn family(s: &mut Sheet) {
    let c = &mut s.crayon;
    const SKIN: u32 = 0xe7a77c;
    colour_in(
        c,
        &curve(
            &[
                [-1.0, 21.0],
                [5.0, 20.2],
                [12.0, 21.2],
                [22.0, 20.4],
                [22.0, 31.0],
                [-1.0, 31.0],
            ],
            true,
        ),
        0x57a447,
        0.3,
    );
    // A sun belongs into a corner.
    colour_in(c, &circle(19.3, 1.7, 2.3), 0xf2bd2a, 0.24);
    for k in 0..7 {
        let a = (100.0 + 14.0 * k as f32).to_radians();
        let (x, y) = (a.cos(), a.sin());
        c.stroke(
            &line(&[
                [19.3 + 2.9 * x, 1.7 + 2.9 * y],
                [19.3 + 4.2 * x, 1.7 + 4.2 * y],
            ]),
            0.24,
            0xf2bd2a,
        );
    }
    // The house, with smoke.
    colour_in(
        c,
        &polygon(&[[2.0, 13.2], [8.6, 13.0], [8.8, 20.9], [2.1, 21.0]]),
        0xd9604a,
        0.26,
    );
    colour_in(
        c,
        &polygon(&[[1.3, 13.2], [5.2, 9.2], [9.5, 13.0]]),
        0x7a4a2c,
        0.24,
    );
    colour_in(c, &rect(4.5, 17.2, 1.7, 3.7), 0x3f66b5, 0.2);
    c.stroke(
        &all(&[
            rect(2.7, 14.5, 1.5, 1.6),
            line(&[[3.45, 14.5], [3.45, 16.1]]),
            line(&[[2.7, 15.3], [4.2, 15.3]]),
        ]),
        0.17,
        0xf5e06a,
    );
    c.stroke(
        &curve(
            &[[7.4, 10.4], [8.0, 9.2], [7.2, 8.0], [8.4, 6.6], [7.6, 5.4]],
            false,
        ),
        0.22,
        0x8d8d92,
    );
    // Mum, dad, me and the cat. Me is the tall one.
    for (x, tall, shirt, name) in [
        (11.0, 4.6, 0xc84a8a, "MUM"),
        (13.6, 5.0, 0x3f66b5, "DAD"),
        (16.6, 7.4, 0xe07a2a, "ME"),
    ] {
        let foot = 21.6;
        let head = 0.17 * tall;
        let top = foot - tall;
        c.stroke(
            &line(&[[x, foot - 0.42 * tall], [x - 0.5, foot]]),
            0.2,
            PENCIL,
        );
        c.stroke(
            &line(&[[x, foot - 0.42 * tall], [x + 0.5, foot]]),
            0.2,
            PENCIL,
        );
        colour_in(
            c,
            &polygon(&[
                [x - 0.16 * tall, foot - 0.36 * tall],
                [x, top + 1.6 * head],
                [x + 0.16 * tall, foot - 0.36 * tall],
            ]),
            shirt,
            0.2,
        );
        c.stroke(
            &line(&[
                [x - 0.24 * tall, foot - 0.52 * tall],
                [x, foot - 0.62 * tall],
                [x + 0.24 * tall, foot - 0.7 * tall],
            ]),
            0.2,
            SKIN,
        );
        colour_in(c, &circle(x, top + head, head), SKIN, 0.2);
        for e in [-0.35, 0.35] {
            c.fill(&circle(x + e * head, top + 0.9 * head, 0.1), PENCIL);
        }
        c.stroke(
            &curve(
                &[
                    [x - 0.45 * head, top + 1.3 * head],
                    [x, top + 1.55 * head],
                    [x + 0.45 * head, top + 1.3 * head],
                ],
                false,
            ),
            0.12,
            RED,
        );
        write_centred(c, name, [x, 23.2], hand(0.8, 0.17, PENCIL, 0.8));
    }
    // The fast car, on fire on purpose.
    c.at([6.4, 25.4], -3.0, 3.1, |c| {
        car(c, 0xd23a30, 0xbfe0ee, 0x2c2c30)
    });
    c.at([2.9, 25.6], 0.0, 1.0, |c| {
        colour_in(
            c,
            &curve(
                &[
                    [0.4, -0.7],
                    [-1.0, -0.9],
                    [-0.4, -0.1],
                    [-1.8, 0.2],
                    [-0.3, 0.5],
                    [-0.9, 1.1],
                    [0.5, 0.8],
                ],
                true,
            ),
            0xf08a24,
            0.18,
        );
    });
    write(c, "ZOOM", [10.6, 26.6], hand(1.5, 0.28, RED, 1.0));
    write(
        c,
        "MY FAMLY AND THE CAR",
        [1.4, 3.6],
        hand(0.72, 0.17, 0x6a3fa0, 1.0),
    );
}

/// A vehicle that should not be built.
fn secret_plan(s: &mut Sheet) {
    squared(&mut s.ink);
    let c = &mut s.pencil;
    write(c, "SECRET PLAN", [2.0, 3.0], hand(1.25, 0.13, PENCIL, 0.6));
    write(
        c,
        "(IF YOU CAN READ THIS YOU ARE TOO CLOSE)",
        [2.0, 4.3],
        hand(0.38, 0.05, PENCIL, 0.5),
    );
    c.stroke(&line(&[[2.0, 3.35], [13.2, 3.2]]), 0.1, PENCIL);
    // Side view of the car.
    c.stroke(
        &curve(
            &[
                [3.0, 15.0],
                [3.1, 13.4],
                [5.6, 12.9],
                [7.4, 11.0],
                [11.4, 11.0],
                [13.0, 12.9],
                [17.2, 13.5],
                [17.7, 15.0],
            ],
            false,
        ),
        0.09,
        PENCIL,
    );
    c.stroke(&line(&[[3.0, 15.0], [4.4, 15.0]]), 0.09, PENCIL);
    c.stroke(&line(&[[7.0, 15.0], [13.4, 15.0]]), 0.09, PENCIL);
    c.stroke(&line(&[[16.0, 15.0], [17.7, 15.0]]), 0.09, PENCIL);
    for x in [5.7, 14.7] {
        for r in [1.3, 0.75, 0.2] {
            c.stroke(&circle(x, 15.0, r), 0.08, PENCIL);
        }
    }
    c.stroke(
        &polygon(&[[7.2, 12.7], [8.3, 11.4], [9.2, 11.4], [9.2, 12.7]]),
        0.07,
        PENCIL,
    );
    c.stroke(
        &polygon(&[[9.7, 12.7], [9.7, 11.4], [10.9, 11.4], [12.1, 12.7]]),
        0.07,
        PENCIL,
    );
    // The rocket on top is longer than the car.
    let rocket = curve(
        &[
            [2.0, 8.4],
            [2.2, 9.8],
            [12.0, 9.9],
            [16.4, 9.1],
            [12.0, 8.3],
        ],
        true,
    );
    c.stroke(&rocket, 0.1, RED);
    c.stroke(&line(&[[6.0, 9.9], [6.6, 11.3]]), 0.1, RED);
    c.stroke(&line(&[[11.0, 9.9], [10.8, 11.0]]), 0.1, RED);
    for k in 0..4 {
        let y = 8.55 + 0.38 * k as f32;
        c.stroke(
            &curve(&[[1.9, y], [1.2, y + 0.12], [0.5, y - 0.05]], false),
            0.09,
            0xe08a24,
        );
    }
    let arrow = |c: &mut Canvas, from: [f32; 2], to: [f32; 2]| {
        c.stroke(&line(&[from, to]), 0.05, PENCIL);
        let (dx, dy) = (to[0] - from[0], to[1] - from[1]);
        let l = (dx * dx + dy * dy).sqrt();
        let (dx, dy) = (0.38 * dx / l, 0.38 * dy / l);
        c.stroke(
            &line(&[
                [to[0] - dx + 0.5 * dy, to[1] - dy - 0.5 * dx],
                to,
                [to[0] - dx - 0.5 * dy, to[1] - dy + 0.5 * dx],
            ]),
            0.05,
            PENCIL,
        );
    };
    let note = hand(0.46, 0.06, PENCIL, 0.55);
    write(c, "BOOST", [5.2, 6.4], note);
    arrow(c, [6.6, 6.7], [7.4, 8.2]);
    write(c, "MORE BOOST", [11.6, 6.9], note);
    arrow(c, [14.0, 7.2], [13.4, 8.4]);
    write(c, "SNACKS", [13.6, 11.2], note);
    arrow(c, [13.5, 11.1], [11.2, 12.0]);
    write(c, "BRAKES (LATER)", [6.9, 18.0], note);
    arrow(c, [6.8, 17.7], [5.9, 16.4]);
    // The calculation.
    write(c, "WEIGHT: 2 APPLES", [2.4, 20.6], note);
    write(c, "SPEED: ALL OF IT", [2.4, 21.6], note);
    write(c, "RISK: LOW (I ASKED ME)", [2.4, 22.6], note);
    write(c, "NEED: 1 ROCKET, 4 SCREWS,", [2.4, 24.1], note);
    write(c, "GLUE, MORE GLUE", [2.4, 25.1], note);
    c.stroke(&plate(10.0, 22.9, 17.0, 6.0, 0.3), 0.07, PENCIL);
    c.stroke(&circle(16.4, 21.6, 0.95), 0.08, RED);
    write(c, "OK", [15.75, 21.95], hand(0.75, 0.1, RED, 0.6));
    // Something with sauce stood here.
    s.ink.fill_alpha(&circle(15.3, 26.6, 1.9), 0xb98a4a, 0.10);
    s.ink
        .stroke_alpha(&circle(15.3, 26.6, 1.9), 0.14, 0x9a6a32, 0.28);
}

/// Here be socks.
fn map_of_the_room(s: &mut Sheet) {
    // Tea makes everything look old.
    s.ink.fill(&rect(0.0, 0.0, SIZE[0], SIZE[1]), 0xe9d9b2);
    s.ink
        .stroke_alpha(&plate(10.5, 14.85, 20.4, 29.1, 0.5), 0.9, 0xb98f52, 0.35);
    let land = curve(
        &[
            [2.2, 3.6],
            [8.0, 2.6],
            [14.0, 3.4],
            [18.6, 3.0],
            [19.2, 10.0],
            [18.4, 17.0],
            [19.0, 24.6],
            [12.0, 25.8],
            [6.4, 25.0],
            [2.0, 25.6],
            [2.6, 16.0],
            [1.8, 9.0],
        ],
        true,
    );
    s.ink.fill(&land, 0xf3e8c8);
    s.marker.stroke(&land, 0.1, 0x6a4a2a);
    let ink = 0x4a3520;
    let c = &mut s.marker;
    let big = hand(0.55, 0.07, ink, 0.45);
    let small = hand(0.36, 0.05, ink, 0.45);
    // Mount Bed.
    for (x, h) in [(4.4, 1.9), (6.0, 2.9), (7.7, 2.1)] {
        c.stroke(
            &line(&[[x - 1.1, 8.2], [x, 8.2 - h], [x + 1.1, 8.2]]),
            0.08,
            ink,
        );
        c.stroke(
            &line(&[
                [x - 0.35, 8.55 - 0.86 * h],
                [x, 8.8 - 0.86 * h],
                [x + 0.35, 8.55 - 0.86 * h],
            ]),
            0.06,
            ink,
        );
    }
    write_centred(c, "MOUNT BED", [6.0, 9.3], big);
    // The rug.
    for j in 0..5 {
        for i in 0..7 {
            let (x, y) = (
                7.2 + 1.05 * i as f32 + 0.4 * (j % 2) as f32,
                12.4 + 0.85 * j as f32,
            );
            c.stroke(
                &curve(
                    &[
                        [x - 0.2, y],
                        [x - 0.1, y - 0.32],
                        [x, y],
                        [x + 0.12, y - 0.36],
                        [x + 0.24, y],
                    ],
                    false,
                ),
                0.05,
                0x7a6a40,
            );
        }
    }
    write_centred(c, "THE GREAT SHAG", [10.7, 17.4], big);
    write_centred(c, "(EATS SCREWS)", [10.7, 18.1], small);
    // The dresser is a cliff.
    c.stroke(
        &all(&[
            rect(14.6, 4.6, 3.2, 3.8),
            line(&[[14.6, 5.9], [17.8, 5.9]]),
            line(&[[14.6, 7.2], [17.8, 7.2]]),
        ]),
        0.08,
        ink,
    );
    for y in [5.25, 6.55, 7.8] {
        c.stroke(&circle(16.2, y, 0.13), 0.06, ink);
    }
    write_centred(c, "CLIFFS OF", [16.1, 9.3], small);
    write_centred(c, "DRESSER", [16.1, 9.95], small);
    write(c, "HERE BE SOCKS", [3.2, 21.6], big);
    c.stroke(
        &curve(
            &[
                [4.0, 22.4],
                [4.9, 22.4],
                [4.9, 23.2],
                [5.9, 23.4],
                [5.7, 24.0],
                [4.1, 23.9],
            ],
            true,
        ),
        0.08,
        ink,
    );
    // The desk, where the light comes from.
    c.stroke(&circle(16.3, 21.2, 0.7), 0.08, ink);
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::FRAC_PI_4;
        c.stroke(
            &line(&[
                [16.3 + 0.95 * a.cos(), 21.2 + 0.95 * a.sin()],
                [16.3 + 1.4 * a.cos(), 21.2 + 1.4 * a.sin()],
            ]),
            0.07,
            ink,
        );
    }
    write_centred(c, "LAMP (BROKEN)", [15.9, 23.6], small);
    // The way.
    c.dashes(
        &curve(
            &[
                [4.0, 19.6],
                [6.0, 15.4],
                [5.4, 11.6],
                [9.6, 10.6],
                [13.0, 11.6],
                [14.6, 15.0],
                [13.6, 20.0],
                [10.6, 22.6],
            ],
            false,
        ),
        0.1,
        0.42,
        0.32,
        RED,
    );
    c.stroke(&line(&[[10.0, 22.2], [11.0, 23.2]]), 0.17, RED);
    c.stroke(&line(&[[11.0, 22.2], [10.0, 23.2]]), 0.17, RED);
    write(c, "LAST SCREW", [8.7, 24.3], hand(0.42, 0.06, RED, 0.45));
    // Compass: up is lunch.
    c.stroke(&star(4.0, 13.4, 1.1, 0.25, 4), 0.06, ink);
    write_centred(c, "LUNCH", [4.0, 12.0], small);
    write_centred(c, "BED", [4.0, 15.3], small);
    write_centred(c, "THE ROOM", [10.5, 27.6], hand(1.0, 0.13, ink, 0.4));
    write_centred(c, "NOT TO SCALE. NOTHING IS.", [10.5, 28.6], small);
}
