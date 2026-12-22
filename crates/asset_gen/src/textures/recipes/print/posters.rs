//! The posters, and the type they and the small prints share.

use super::Sheet;
use super::crumbs::crumbs;
use crate::textures::canvas::shape::{circle, curve, ellipse, line, plate, polygon, rect};
use crate::textures::canvas::{Canvas, Type};
use crate::textures::motifs::{car, cloud, planet, rocket, rounded_star, sparkle};
use crate::textures::text::Font;

/// Posters are drawn at this size and hung at 50 x 70 or whatever the wall has room for.
pub const POSTER: [f32; 2] = [22.4, 31.36];

pub const CREAM: u32 = 0xf1e4c8;

pub const fn black(capital: f32) -> Type {
    Type::new(Font::Black, capital)
}

pub const fn bold(capital: f32) -> Type {
    Type::new(Font::Bold, capital)
}

pub const fn plain(capital: f32) -> Type {
    Type::new(Font::Regular, capital)
}

pub const fn italic(capital: f32) -> Type {
    Type::new(Font::BlackItalic, capital)
}

pub const fn serif(capital: f32) -> Type {
    Type::new(Font::Serif, capital)
}

pub fn draw(s: &mut Sheet, index: usize) {
    let c = &mut s.ink;
    match index {
        0 => dresser(c),
        1 => crumbs(c),
        2 => grand_prix(c),
        _ => not_tired(c),
    }
}

/// A travel poster for the highest point in the room.
fn dresser(c: &mut Canvas) {
    let [w, h] = POSTER;
    let bands = [
        (0.0, 0x24465e),
        (5.5, 0x35657a),
        (9.5, 0x6a9a92),
        (12.8, 0xd9b36c),
        (15.8, 0xe08a4c),
        (18.6, 0xc9623c),
    ];
    for (y, rgb) in bands {
        c.fill(&rect(0.0, y, w, h - y), rgb);
    }
    c.fill(&circle(11.2, 13.4, 5.2), 0xf3d99a);
    c.fill(&circle(11.2, 13.4, 4.3), 0xf8e8bd);
    for (x, y, k) in [(3.2, 7.0, 1.0), (19.4, 8.6, 0.8), (2.0, 10.6, 0.5)] {
        c.at([x, y], 0.0, 1.6 * k, |c| cloud(c, 0xe9dcc0));
    }
    // Far away: the bed, blue with distance.
    c.fill(
        &polygon(&[
            [0.0, 21.5],
            [0.0, 17.6],
            [1.4, 17.2],
            [1.6, 19.4],
            [7.4, 19.0],
            [7.6, 21.5],
        ]),
        0x8a5a55,
    );
    c.fill(
        &polygon(&[
            [w, 21.8],
            [w, 16.6],
            [20.4, 16.4],
            [20.2, 19.8],
            [15.6, 20.2],
            [15.4, 21.8],
        ]),
        0x7c4e4d,
    );
    c.fill(&rect(0.0, 21.2, w, h), 0x4d2f22);
    // The mountain itself, seen from the carpet.
    let front = polygon(&[[6.6, 10.6], [15.8, 10.6], [17.6, 26.6], [4.8, 26.6]]);
    c.fill(
        &polygon(&[[15.8, 10.6], [17.0, 11.3], [19.2, 26.0], [17.6, 26.6]]),
        0x3a2119,
    );
    c.fill(&front, 0x7a472c);
    c.fill(
        &polygon(&[[6.1, 10.0], [16.3, 10.0], [17.3, 10.7], [6.0, 10.8]]),
        0x93603d,
    );
    // Drawers, pulled out like stairs.
    for (i, pull) in [0.25, 0.9, 0.45, 1.25].into_iter().enumerate() {
        let y = 11.5 + 3.75 * i as f32;
        let half = 4.05 + 0.39 * i as f32 + 0.22 * pull;
        let top = y + 0.35 * pull;
        c.fill(&rect(11.2 - half, y - 0.1, 2.0 * half, 1.4), 0x2a1712);
        c.fill(
            &polygon(&[
                [11.2 - half + 0.3, y + 0.05],
                [11.2 + half - 0.3, y + 0.05],
                [11.2 + half + 0.05, top + 0.3],
                [11.2 - half - 0.05, top + 0.3],
            ]),
            0x5a3423,
        );
        c.fill(
            &plate(11.2, top + 1.72, 2.0 * half + 0.1, 2.85, 0.14),
            0x99623c,
        );
        c.fill(
            &plate(11.2, top + 0.42, 2.0 * half + 0.1, 0.26, 0.1),
            0xb57c4e,
        );
        for side in [-1.0, 1.0] {
            c.fill(
                &circle(11.2 + 0.52 * half * side, top + 1.9, 0.34),
                0x3b2218,
            );
            c.fill(
                &circle(11.2 + 0.52 * half * side, top + 1.8, 0.31),
                0xe0b25a,
            );
        }
    }
    // A sock hangs out: base camp.
    c.fill(
        &curve(
            &[
                [13.0, 15.9],
                [14.3, 15.9],
                [14.4, 17.7],
                [15.5, 18.3],
                [15.3, 19.0],
                [13.8, 18.9],
                [13.1, 18.0],
            ],
            true,
        ),
        0xd8503f,
    );
    c.fill(&rect(13.02, 16.3, 1.3, 0.32), CREAM);
    // The summit party.
    c.at([10.4, 9.35], 0.0, 1.5, |c| {
        car(c, 0xc63a2e, 0xf3d99a, 0x241a18)
    });
    c.stroke(&line(&[[13.6, 10.0], [13.6, 7.6]]), 0.1, 0x241a18);
    c.fill(
        &polygon(&[[13.65, 7.6], [15.2, 8.05], [13.65, 8.5]]),
        0xc63a2e,
    );
    // Dust clouds below the tree line.
    for (x, y, k) in [
        (5.2, 19.6, 1.5),
        (17.6, 22.0, 1.3),
        (9.0, 26.4, 1.9),
        (15.0, 26.7, 1.7),
        (2.4, 25.2, 1.3),
    ] {
        c.at([x, y], 0.0, 1.25 * k, |c| cloud(c, 0xe3d2b2));
    }
    c.fill(&rect(0.0, 27.2, w, h), 0x24465e);
    c.text("VISIT THE", bold(0.75).spaced(0.32), [11.2, 2.35], CREAM);
    c.text("DRESSER", black(2.45).spaced(0.05), [11.2, 5.5], CREAM);
    c.text(
        "HIGHEST POINT IN THE ROOM",
        bold(0.72).spaced(0.08),
        [11.2, 29.0],
        CREAM,
    );
    c.text(
        "four drawers, one summit, no toilets",
        plain(0.5).spaced(0.04),
        [11.2, 30.2],
        0xd9b36c,
    );
}

/// Sunday, after breakfast.
fn grand_prix(c: &mut Canvas) {
    let [w, h] = POSTER;
    c.fill(&rect(0.0, 0.0, w, h), 0xc4402c);
    for k in 0..14 {
        let a = |k: f32| (-168.0 + 12.4 * k).to_radians();
        let reach = 40.0;
        let from = [3.0, 24.5];
        let (p, q) = (a(k as f32), a(k as f32 + 0.5));
        c.fill(
            &polygon(&[
                from,
                [from[0] + reach * p.cos(), from[1] + reach * p.sin()],
                [from[0] + reach * q.cos(), from[1] + reach * q.sin()],
            ]),
            0xd4583a,
        );
    }
    // The track is a rug with fringe.
    c.fill(
        &polygon(&[[0.0, 22.6], [w, 19.4], [w, 26.0], [0.0, 26.0]]),
        0x2e2a3a,
    );
    c.fill(
        &polygon(&[[0.0, 22.0], [w, 18.8], [w, 19.4], [0.0, 22.6]]),
        CREAM,
    );
    for k in 0..23 {
        let x = k as f32;
        let y = 22.0 - 3.2 * x / w;
        if k % 2 == 0 {
            c.fill(
                &polygon(&[
                    [x, y],
                    [x + 1.0, y - 0.143],
                    [x + 1.0, y + 0.457],
                    [x, y + 0.6],
                ]),
                0x2e2a3a,
            );
        }
    }
    // The racer leans into its own speed.
    c.at([11.4, 18.6], -8.1, 1.0, |c| {
        for (y, x0, x1, t) in [
            (-2.6, -13.0, -6.2, 0.16),
            (-1.7, -14.0, -7.4, 0.24),
            (-0.6, -13.0, -8.1, 0.16),
            (0.6, -14.0, -7.9, 0.3),
            (1.5, -12.0, -7.4, 0.14),
        ] {
            c.stroke(&line(&[[x0, y], [x1, y]]), t, CREAM);
        }
        c.fill_alpha(&ellipse(0.4, 2.9, 8.4, 0.42), 0x000000, 0.3);
        let body = curve(
            &[
                [-7.4, 0.2],
                [-6.0, -1.9],
                [-2.4, -2.35],
                [-0.4, -2.0],
                [4.4, -1.75],
                [7.4, -0.5],
                [7.9, 0.7],
                [6.8, 1.6],
                [-6.0, 1.75],
            ],
            true,
        );
        c.fill(&body, CREAM);
        c.inside(&body, |c| {
            c.fill(&rect(-9.0, 0.75, 18.0, 2.0), 0xdcc9a4);
            c.fill(
                &polygon(&[[4.2, -3.0], [5.3, -3.0], [6.1, 3.0], [5.0, 3.0]]),
                0x2e2a3a,
            );
            c.fill(
                &polygon(&[[5.9, -3.0], [6.4, -3.0], [7.2, 3.0], [6.7, 3.0]]),
                0x2e2a3a,
            );
        });
        // Fin, cockpit and somebody with goggles.
        c.fill(
            &curve(
                &[[-7.2, -0.6], [-7.7, -3.5], [-6.6, -3.4], [-3.6, -2.0]],
                true,
            ),
            CREAM,
        );
        c.fill(
            &curve(
                &[[-2.6, -2.1], [-1.4, -1.35], [0.7, -1.4], [1.4, -1.9]],
                true,
            ),
            0x2e2a3a,
        );
        c.fill(&circle(-0.8, -2.75, 0.92), 0xe5a53a);
        c.fill(&plate(-0.45, -2.72, 1.2, 0.5, 0.25), 0x2e2a3a);
        c.fill(&plate(-0.2, -2.72, 0.55, 0.3, 0.15), 0x9fd0d8);
        c.stroke(
            &curve(
                &[[-1.6, -2.5], [-3.2, -2.9], [-4.6, -2.5], [-6.2, -3.1]],
                false,
            ),
            0.42,
            0x3d6f9c,
        );
        c.fill(
            &polygon(&[[0.6, -1.9], [1.7, -2.9], [1.9, -2.85], [1.5, -1.8]]),
            0x9fd0d8,
        );
        c.fill(&circle(1.9, 0.05, 1.42), 0x2e2a3a);
        c.text("64", black(1.35), [1.86, 0.7], CREAM);
        // Wheels blur forward, the way painters did it.
        for x in [-4.7, 5.0] {
            c.at([x, 1.4], 14.0, 1.0, |c| {
                c.fill(&ellipse(0.0, 0.0, 1.55, 1.78), 0x201d28);
                c.fill(&ellipse(0.0, 0.0, 0.95, 1.12), 0x8a8692);
                c.fill(&ellipse(0.0, 0.0, 0.62, 0.76), 0x201d28);
                c.fill(&circle(0.0, 0.0, 0.25), 0xe5a53a);
            });
        }
    });
    c.at([1.3, 7.6], -8.1, 1.0, |c| {
        c.text("RUG", italic(4.9).left(), [0.18, 0.2], 0x2e2a3a);
        c.text("RUG", italic(4.9).left(), [0.0, 0.0], CREAM);
        c.text("GRAND PRIX", italic(2.25).left(), [0.12, 3.23], 0x2e2a3a);
        c.text("GRAND PRIX", italic(2.25).left(), [0.0, 3.1], 0xf0b43c);
    });
    c.fill(&rect(0.0, 26.0, w, h), 0x2e2a3a);
    c.text(
        "64 LAPS. MILD CARPET BURNS.",
        black(0.92).spaced(0.02),
        [11.2, 28.1],
        CREAM,
    );
    c.text(
        "Sunday, after breakfast. Bring your own wheels.",
        bold(0.5),
        [11.2, 29.6],
        0xf0b43c,
    );
}

/// The space programme starts at bedtime.
fn not_tired(c: &mut Canvas) {
    let [w, h] = POSTER;
    c.fill(&rect(0.0, 0.0, w, h), 0x1b2546);
    c.fill(&circle(16.4, 9.8, 9.0), 0x222f56);
    c.fill(&circle(16.4, 9.8, 6.6), 0x2b3a68);
    c.fill(&circle(16.4, 9.8, 4.3), 0xf0dda6);
    for (x, y, r) in [
        (15.0, 8.6, 0.8),
        (17.9, 8.0, 0.45),
        (17.4, 11.4, 1.0),
        (14.8, 11.9, 0.45),
        (19.2, 10.3, 0.4),
    ] {
        c.fill(&circle(x, y, r), 0xdcc386);
    }
    for (x, y, k, rgb) in [
        (2.4, 9.6, 0.42, CREAM),
        (6.2, 7.8, 0.3, 0xe5a53a),
        (4.2, 14.4, 0.34, CREAM),
        (9.6, 9.4, 0.24, CREAM),
        (1.6, 18.6, 0.28, 0xe5a53a),
        (20.6, 17.4, 0.36, CREAM),
        (12.6, 7.2, 0.26, CREAM),
        (19.4, 20.3, 0.26, 0xe5a53a),
        (2.6, 22.4, 0.24, CREAM),
        (11.0, 5.7, 0.2, 0xe5a53a),
    ] {
        c.at([x, y], 20.0 * x, k, |c| rounded_star(c, rgb));
    }
    for (x, y) in [
        (3.4, 12.0),
        (7.9, 10.9),
        (13.0, 14.8),
        (18.2, 15.4),
        (5.6, 17.8),
        (20.0, 5.6),
        (17.2, 18.6),
    ] {
        c.at([x, y], 0.0, 0.3, |c| sparkle(c, 0x9fb2d8));
    }
    c.at([4.6, 11.1], 0.0, 0.95, |c| {
        planet(c, 0xc9624e, 0xf0b43c, 0x9fb2d8)
    });
    // Lift-off.
    c.fill_alpha(
        &polygon(&[[8.5, 20.0], [10.5, 20.0], [13.6, 27.0], [5.4, 27.0]]),
        0xf0b43c,
        0.35,
    );
    c.at([9.7, 15.6], 6.0, 4.3, |c| {
        rocket(c, CREAM, 0xc9422f, 0x3f86a8)
    });
    for (x, y, r) in [
        (9.2, 23.2, 1.5),
        (7.2, 24.2, 1.7),
        (11.6, 24.0, 1.8),
        (13.9, 24.9, 1.6),
        (5.2, 25.2, 1.5),
        (9.6, 25.0, 1.9),
    ] {
        c.fill(&circle(x, y, r), 0xd9cfe0);
        c.fill(&circle(x - 0.2, y - 0.25, 0.86 * r), 0xf4eee8);
    }
    // The launch pad has a pillow.
    c.fill(&plate(1.9, 24.6, 0.9, 7.2, 0.4), 0x8a5433);
    c.fill(&plate(20.6, 25.8, 0.9, 4.8, 0.4), 0x8a5433);
    c.fill(&plate(11.2, 27.1, 18.4, 1.5, 0.3), 0x9c6340);
    c.fill(&plate(4.5, 25.3, 4.0, 1.6, 0.75), 0xf4eee8);
    c.fill(
        &curve(
            &[
                [5.6, 26.4],
                [6.4, 25.2],
                [10.0, 25.7],
                [15.0, 25.2],
                [20.0, 25.4],
                [20.3, 26.9],
                [5.4, 26.9],
            ],
            true,
        ),
        0xc9422f,
    );
    for k in 0..6 {
        let x = 7.6 + 2.2 * k as f32;
        c.fill(&circle(x, 26.2, 0.27), 0xf0b43c);
    }
    c.fill(&rect(0.0, 28.0, w, h), 0x101830);
    c.text("NOT TIRED", black(2.05).spaced(0.03), [11.2, 4.0], CREAM);
    c.text(
        "BEDTIME SPACE PROGRAMME",
        black(0.72).spaced(0.05),
        [11.2, 29.5],
        0xf0b43c,
    );
    c.text(
        "est. 19:30, one glass of water, then launch",
        plain(0.42),
        [11.2, 30.5],
        CREAM,
    );
}
