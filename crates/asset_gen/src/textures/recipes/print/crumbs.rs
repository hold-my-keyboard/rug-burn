//! "Crumbs of the bedroom floor", a field guide.

use super::posters::{POSTER, black, bold, plain, serif};
use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::{circle, curve, ellipse, line, plate, polygon, rect};

/// Twelve finds, drawn from life.
pub fn crumbs(c: &mut Canvas) {
    let [w, h] = POSTER;
    const INK: u32 = 0x2c4438;
    c.fill(&rect(0.0, 0.0, w, h), 0xeee3c8);
    c.stroke(&rect(0.7, 0.7, w - 1.4, h - 1.4), 0.08, INK);
    c.stroke(&rect(0.92, 0.92, w - 1.84, h - 1.84), 0.03, INK);
    c.text("CRUMBS", black(2.35).spaced(0.08), [11.2, 4.1], INK);
    c.text(
        "OF THE BEDROOM FLOOR. A FIELD GUIDE.",
        bold(0.48).spaced(0.1),
        [11.2, 5.2],
        0xb0502f,
    );
    let names = [
        ("Toast", "common"),
        ("Cracker", "square, shy"),
        ("Cereal", "ring, rolls away"),
        ("Pretzel", "half"),
        ("Gummy", "now part of the rug"),
        ("Raisin", "we hope"),
        ("Popcorn", "loud when stepped on"),
        ("Biscuit", "lesser spotted"),
        ("Crisp", "one piece, briefly"),
        ("Lint", "not a crumb"),
        ("Unknown", "do not lick"),
        ("Screw", "put it back"),
    ];
    for (i, (name, note)) in names.iter().enumerate() {
        let x = 4.7 + 6.5 * (i % 3) as f32;
        let y = 8.3 + 5.35 * (i / 3) as f32;
        c.fill_alpha(&ellipse(x, y + 1.28, 1.7, 0.28), INK, 0.14);
        c.at([x, y], 0.0, 1.0, |c| crumb(c, i));
        c.text(name, black(0.44), [x, y + 2.35], INK);
        c.text(note, plain(0.32), [x, y + 2.95], 0x5c6a5c);
    }
    c.text(
        "Each one was here before you. Be polite.",
        serif(0.46),
        [11.2, 30.0],
        INK,
    );
}

fn crumb(c: &mut Canvas, index: usize) {
    match index {
        0 => {
            let slice = curve(
                &[
                    [-1.2, 1.1],
                    [-1.25, -0.2],
                    [-1.5, -0.7],
                    [-0.8, -1.15],
                    [0.1, -0.85],
                    [0.5, -0.2],
                    [0.2, 0.3],
                    [0.7, 0.7],
                    [0.4, 1.15],
                ],
                true,
            );
            c.fill(&slice, 0xa8662e);
            c.at([0.0, 0.05], 0.0, 0.8, |c| c.fill(&slice, 0xe2b26a));
            for (x, y) in [(-0.6, 0.3), (-0.2, -0.4), (-0.7, -0.4), (0.1, 0.5)] {
                c.fill(&circle(x, y, 0.09), 0xc58a42);
            }
        }
        1 => c.at([0.0, 0.0], 9.0, 1.0, |c| {
            c.fill(&plate(0.0, 0.0, 2.3, 2.3, 0.16), 0xd99a4a);
            c.fill(&plate(0.0, -0.04, 2.1, 2.08, 0.12), 0xefc47c);
            for k in 0..9 {
                c.fill(
                    &circle(
                        -0.6 + 0.6 * (k % 3) as f32,
                        -0.6 + 0.6 * (k / 3) as f32,
                        0.08,
                    ),
                    0xb87a34,
                );
            }
        }),
        2 => {
            c.stroke(&circle(0.0, 0.1, 0.78), 0.62, 0xc97f35);
            c.stroke(&circle(-0.03, 0.05, 0.78), 0.4, 0xe3a653);
        }
        3 => {
            let knot = curve(
                &[
                    [-1.1, 1.0],
                    [-0.2, 0.0],
                    [0.9, -0.9],
                    [1.3, -0.1],
                    [0.5, 0.4],
                    [-0.6, -0.4],
                    [-1.2, -1.0],
                ],
                false,
            );
            c.stroke(&knot, 0.56, 0x6e3a1c);
            c.stroke(&knot, 0.36, 0x9a5426);
            for (x, y) in [
                (-0.7, 0.6),
                (0.4, -0.5),
                (1.1, -0.3),
                (-0.5, -0.4),
                (0.1, 0.1),
            ] {
                c.fill(&rect(x, y, 0.13, 0.13), 0xf6efe0);
            }
        }
        4 => {
            c.fill(
                &curve(
                    &[
                        [-0.8, 1.1],
                        [-0.95, 0.2],
                        [-0.5, -0.2],
                        [-0.75, -0.9],
                        [-0.35, -1.1],
                        [0.0, -0.8],
                        [0.35, -1.1],
                        [0.75, -0.9],
                        [0.5, -0.2],
                        [0.95, 0.2],
                        [0.8, 1.1],
                        [0.0, 0.8],
                    ],
                    true,
                ),
                0x3f9a5c,
            );
            c.fill_alpha(&ellipse(-0.25, -0.5, 0.16, 0.28), 0xffffff, 0.4);
            c.fill_alpha(&ellipse(-0.35, 0.35, 0.18, 0.34), 0xffffff, 0.3);
        }
        5 => {
            c.fill(
                &curve(
                    &[
                        [-0.9, 0.3],
                        [-0.5, -0.6],
                        [0.4, -0.7],
                        [0.95, 0.0],
                        [0.6, 0.8],
                        [-0.3, 0.9],
                    ],
                    true,
                ),
                0x3d2430,
            );
            for k in 0..4 {
                let x = -0.5 + 0.33 * k as f32;
                c.stroke(
                    &curve(&[[x, -0.45], [x + 0.12, 0.1], [x - 0.04, 0.6]], false),
                    0.07,
                    0x6b4453,
                );
            }
        }
        6 => {
            for (x, y, r) in [
                (-0.6, 0.2, 0.62),
                (0.1, -0.55, 0.68),
                (0.68, 0.15, 0.6),
                (0.0, 0.5, 0.62),
            ] {
                c.fill(&circle(x, y, r), 0xe8d9ae);
                c.fill(&circle(x - 0.08, y - 0.1, 0.78 * r), 0xfaf3dc);
            }
            c.fill(&ellipse(0.08, 0.25, 0.26, 0.18), 0xb9772c);
        }
        7 => {
            let bite = curve(
                &[
                    [-1.1, 0.4],
                    [-0.9, -0.8],
                    [0.0, -1.1],
                    [0.3, -0.7],
                    [0.6, -0.75],
                    [0.7, -0.3],
                    [1.1, -0.1],
                    [0.9, 0.8],
                    [0.0, 1.15],
                ],
                true,
            );
            c.fill(&bite, 0xb27637);
            c.at([-0.03, -0.05], 0.0, 0.88, |c| c.fill(&bite, 0xd39a55));
            for (x, y) in [
                (-0.5, -0.3),
                (-0.2, 0.5),
                (0.4, 0.2),
                (0.1, -0.5),
                (-0.7, 0.3),
            ] {
                c.fill(&circle(x, y, 0.15), 0x4a2a18);
            }
        }
        8 => {
            let chip = curve(
                &[
                    [-1.4, 0.2],
                    [-0.7, -0.8],
                    [0.6, -0.95],
                    [1.4, -0.2],
                    [0.8, 0.7],
                    [-0.5, 0.95],
                ],
                true,
            );
            c.fill(&chip, 0xe9b644);
            c.inside(&chip, |c| {
                for k in 0..7 {
                    let x = -1.5 + 0.5 * k as f32;
                    c.stroke(
                        &curve(&[[x, -1.2], [x + 0.25, 0.0], [x, 1.2]], false),
                        0.13,
                        0xd1932b,
                    );
                }
            });
        }
        9 => {
            for k in 0..9 {
                let a = k as f32 * 0.7;
                c.stroke(
                    &curve(
                        &[
                            [-a.cos(), -0.6 * a.sin()],
                            [0.3 * a.sin(), 0.5 * a.cos()],
                            [0.95 * (a + 1.0).cos(), 0.75 * (a + 1.0).sin()],
                        ],
                        false,
                    ),
                    0.07,
                    0x8b8f96,
                );
            }
        }
        10 => {
            c.fill(
                &curve(
                    &[
                        [-1.0, 0.7],
                        [-0.7, -0.4],
                        [0.1, -0.9],
                        [0.9, -0.3],
                        [1.0, 0.6],
                        [0.2, 0.95],
                    ],
                    true,
                ),
                0x5d5a63,
            );
            c.text("?", black(1.05), [0.02, 0.55], 0xeee3c8);
        }
        _ => c.at([0.0, 0.0], 38.0, 1.0, |c| {
            c.fill(
                &polygon(&[
                    [-0.2, -0.6],
                    [0.2, -0.6],
                    [0.14, 1.1],
                    [0.0, 1.4],
                    [-0.14, 1.1],
                ]),
                0x80868c,
            );
            for k in 0..6 {
                let y = -0.35 + 0.27 * k as f32;
                c.stroke(&line(&[[-0.28, y], [0.28, y + 0.14]]), 0.09, 0x565c63);
            }
            c.fill(&plate(0.0, -0.85, 1.3, 0.46, 0.2), 0x9ba1a7);
            c.stroke(&line(&[[-0.3, -1.05], [0.3, -1.05]]), 0.1, 0x565c63);
        }),
    }
}
