//! A calendar, a sign, a postcard and a voucher.

use super::Sheet;
use super::posters::{black, bold, plain, serif};
use crate::textures::canvas::Canvas;
use crate::textures::canvas::shape::{
    all, circle, curve, ellipse, line, plate, polygon, rect, star,
};
use crate::textures::motifs::{car, moon};

pub const CALENDAR: [f32; 2] = [17.0, 24.0];
pub const SIGN: [f32; 2] = [17.0, 12.0];
pub const POSTCARD: [f32; 2] = [17.0, 11.6];
pub const VOUCHER: [f32; 2] = [17.0, 7.4];

pub fn draw(s: &mut Sheet, index: usize) {
    let c = &mut s.ink;
    match index {
        0 => calendar(c),
        1 => sign(c),
        2 => postcard(c),
        _ => voucher(c),
    }
}

/// The month in which nothing was handed in on time.
fn calendar(c: &mut Canvas) {
    let [w, h] = CALENDAR;
    c.fill(&rect(0.0, 0.0, w, h), 0xf6f1e4);
    // The picture: a road through dunes of duvet.
    c.at([0.0, 0.0], 0.0, 1.0, |c| {
        c.inside(&rect(0.7, 1.6, w - 1.4, 9.4), |c| {
            c.fill(&rect(0.0, 0.0, w, 12.0), 0xe9b97a);
            c.fill(&circle(12.4, 5.2, 1.7), 0xfbe9bf);
            c.fill(
                &curve(
                    &[
                        [-1.0, 8.0],
                        [3.0, 5.6],
                        [7.0, 7.2],
                        [12.0, 6.0],
                        [18.0, 7.6],
                        [18.0, 13.0],
                        [-1.0, 13.0],
                    ],
                    true,
                ),
                0x8fa7b8,
            );
            c.fill(
                &curve(
                    &[
                        [-1.0, 9.0],
                        [4.0, 7.6],
                        [9.0, 9.0],
                        [14.0, 7.8],
                        [18.0, 9.0],
                        [18.0, 13.0],
                        [-1.0, 13.0],
                    ],
                    true,
                ),
                0x64839a,
            );
            c.fill(
                &curve(
                    &[
                        [-1.0, 10.4],
                        [6.0, 9.2],
                        [12.0, 10.4],
                        [18.0, 9.6],
                        [18.0, 13.0],
                        [-1.0, 13.0],
                    ],
                    true,
                ),
                0x3f5f7a,
            );
            c.at([6.4, 8.95], -4.0, 1.25, |c| {
                car(c, 0xc9422f, 0xfbe9bf, 0x23252b)
            });
        });
    });
    for k in 0..12 {
        c.stroke(&circle(1.6 + 1.255 * k as f32, 0.55, 0.22), 0.07, 0x6e7276);
    }
    c.text("OCTOBER, PROBABLY", black(0.78), [w / 2.0, 12.6], 0x2c3444);
    let days = ["M", "T", "W", "T", "F", "S", "S"];
    let place = |i: usize| [1.9 + 2.2 * (i % 7) as f32, 14.9 + 1.62 * (i / 7) as f32];
    for (i, d) in days.iter().enumerate() {
        c.text(
            d,
            bold(0.4),
            [place(i)[0], 13.7],
            if i > 4 { 0xc9422f } else { 0x6b7280 },
        );
    }
    for day in 1..=31usize {
        let [x, y] = place(day + 1);
        c.text(
            &day.to_string(),
            bold(0.46),
            [x, y + 0.2],
            if (day + 1) % 7 > 4 {
                0xc9422f
            } else {
                0x2c3444
            },
        );
        c.stroke(
            &line(&[[x - 0.95, y + 0.95], [x + 0.95, y + 0.95]]),
            0.02,
            0xc3bcae,
        );
    }
    for (day, note, rgb) in [
        (4, "RACE", 0xc9422f),
        (11, "RACE", 0xc9422f),
        (14, "DENTIST", 0x2b4aa0),
        (15, "HIDE", 0x2b4aa0),
        (22, "TIDY UP", 0x8a8f98),
        (25, "RACE", 0xc9422f),
    ] {
        let [x, y] = place(day + 1);
        c.text(note, black(0.26), [x, y + 0.75], rgb);
        if note == "RACE" {
            c.stroke(&circle(x, y, 0.62), 0.07, rgb);
        }
        if note == "TIDY UP" {
            c.stroke(
                &line(&[[x - 0.8, y - 0.35], [x + 0.8, y + 0.8]]),
                0.08,
                0xc9422f,
            );
        }
    }
}

fn sign(c: &mut Canvas) {
    let [w, h] = SIGN;
    c.fill(&rect(0.0, 0.0, w, h), 0xf0b429);
    c.stroke(
        &plate(w / 2.0, h / 2.0, w - 0.9, h - 0.9, 0.5),
        0.22,
        0x1d1c1a,
    );
    c.fill(&plate(w / 2.0, 2.45, w - 1.8, 2.5, 0.3), 0x1d1c1a);
    c.text(
        "CAUTION",
        black(1.35).spaced(0.12),
        [w / 2.0, 3.12],
        0xf0b429,
    );
    c.text(
        "SMALL CARS",
        black(1.55).spaced(0.02),
        [w / 2.0, 6.55],
        0x1d1c1a,
    );
    c.text(
        "They do not stop. They have been asked.",
        bold(0.46),
        [w / 2.0, 7.9],
        0x1d1c1a,
    );
    for k in 0..3 {
        c.at([4.2 + 4.3 * k as f32, 9.75], 0.0, 1.35, |c| {
            car(c, 0x1d1c1a, 0xf0b429, 0x1d1c1a)
        });
    }
    for [x, y] in [
        [0.95, 0.95],
        [w - 0.95, 0.95],
        [0.95, h - 0.95],
        [w - 0.95, h - 0.95],
    ] {
        c.fill(&circle(x, y, 0.2), 0x6d5a2a);
    }
}

fn postcard(c: &mut Canvas) {
    let [w, h] = POSTCARD;
    c.fill(&rect(0.0, 0.0, w, h), 0xf7f0de);
    let picture = plate(w / 2.0, h / 2.0, w - 0.9, h - 0.9, 0.12);
    c.inside(&picture, |c| {
        c.fill(&rect(0.0, 0.0, w, h), 0x31405e);
        c.fill(&rect(0.0, 0.0, w, 3.1), 0x7a4a30);
        for k in 0..9 {
            c.fill(&rect(0.4 + 2.0 * k as f32, 3.1, 0.5, 0.5), 0x4a2c1e);
        }
        c.fill(
            &polygon(&[[0.0, 8.2], [w, 7.4], [w, h], [0.0, h]]),
            0x9c6a3e,
        );
        for k in 0..6 {
            c.stroke(
                &line(&[[0.0, 8.9 + 0.62 * k as f32], [w, 8.1 + 0.66 * k as f32]]),
                0.05,
                0x74492a,
            );
        }
        for (x, y, r) in [
            (3.0, 8.2, 0.9),
            (4.2, 8.5, 0.65),
            (14.2, 7.7, 1.0),
            (13.0, 8.1, 0.6),
        ] {
            c.fill(&circle(x, y, r), 0xa9a7ab);
            c.fill(&circle(x - 0.15, y - 0.2, 0.7 * r), 0xc6c4c6);
        }
        // Two eyes, no further comment.
        for x in [9.6, 10.6] {
            c.fill(&ellipse(x, 4.5, 0.32, 0.4), 0xf6e27a);
            c.fill(&ellipse(x, 4.5, 0.09, 0.33), 0x1a1c22);
        }
    });
    c.text(
        "greetings from",
        serif(0.72),
        [w / 2.0, 5.9 - 3.7],
        0xf7f0de,
    );
    let big = black(1.32).spaced(0.02);
    c.text("UNDER THE BED", big, [w / 2.0 + 0.1, 7.55], 0x1a1c22);
    c.text("UNDER THE BED", big, [w / 2.0, 7.43], 0xf0b43c);
    c.text(
        "dark, dusty, no signal. come soon.",
        bold(0.44),
        [w / 2.0, 10.35],
        0xf7f0de,
    );
}

fn voucher(c: &mut Canvas) {
    let [w, h] = VOUCHER;
    c.fill(&rect(0.0, 0.0, w, h), 0xbfd8cf);
    c.dashes(
        &rect(0.45, 0.45, w - 0.9, h - 0.9),
        0.07,
        0.34,
        0.24,
        0x2f5a50,
    );
    c.fill(&rect(12.6, 0.0, 0.05, h), 0x2f5a50);
    c.text(
        "VOUCHER",
        black(1.25).left().spaced(0.05),
        [1.2, 2.5],
        0x2f5a50,
    );
    c.text(
        "good for one (1) push",
        bold(0.62).left(),
        [1.2, 4.0],
        0x2f5a50,
    );
    c.text(
        "Not valid downhill, on Sundays,",
        plain(0.36).left(),
        [1.2, 5.2],
        0x2f5a50,
    );
    c.text(
        "or if you were already moving.",
        plain(0.36).left(),
        [1.2, 5.85],
        0x2f5a50,
    );
    c.at([14.8, 2.9], 0.0, 1.25, |c| {
        c.fill(&all(&[star(0.0, 0.0, 1.0, 0.78, 14)]), 0xc9422f)
    });
    c.text("64", black(0.95), [14.8, 3.38], 0xf7f0de);
    c.at([14.8, 5.7], 0.0, 0.5, |c| moon(c, 0x2f5a50, 0xbfd8cf));
}
