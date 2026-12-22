//! The written pages: a maths test, an apology and a table of lap times.

use super::Sheet;
use super::papers::{PEN, PENCIL, RED, colour_in, hand, ruled, squared};
use crate::textures::canvas::shape::{circle, curve, ellipse, line, polygon, rect, star};
use crate::textures::motifs::car;
use crate::textures::scrawl::{write, write_centred};

/// Marked with mercy.
pub fn maths_test(s: &mut Sheet) {
    ruled(&mut s.ink);
    let c = &mut s.pencil;
    let own = hand(0.52, 0.065, PENCIL, 0.6);
    write(c, "NAME: ME", [3.2, 2.45], own);
    write(c, "MATHS TEST", [11.4, 2.45], own);
    let sums = [
        ("1.  3 + 4 = 7", true),
        ("2.  7 * 8 = 54 ALMOST", false),
        ("3.  12 - 5 =", false),
        ("4.  9 + 9 = 99", false),
        ("5.  64 / 8 = 8", true),
        ("6.  HALF OF 8 = 3 OR 0", false),
        ("7.  FIND X", false),
    ];
    for (i, (sum, right)) in sums.iter().enumerate() {
        let y = 5.45 + 2.25 * i as f32;
        write(c, sum, [3.2, y], own);
        let x = 17.6;
        if *right {
            s.marker.stroke(
                &line(&[[x, y - 0.4], [x + 0.35, y], [x + 1.1, y - 1.1]]),
                0.1,
                RED,
            );
        } else {
            s.marker
                .stroke(&line(&[[x, y - 0.8], [x + 0.8, y]]), 0.1, RED);
            s.marker
                .stroke(&line(&[[x + 0.8, y - 0.85], [x, y + 0.05]]), 0.1, RED);
        }
    }
    // Answer three is a car. It is a good car.
    s.pencil.at([11.7, 9.35], -4.0, 1.25, |c| {
        car(c, 0x77777c, 0xf2eee2, 0x3c3c40)
    });
    let c = &mut s.pencil;
    // X was easy to find.
    c.stroke(
        &polygon(&[[12.0, 18.9], [15.4, 18.9], [12.0, 17.0]]),
        0.06,
        PENCIL,
    );
    write(c, "X", [13.6, 18.0], hand(0.42, 0.055, PENCIL, 0.3));
    s.marker
        .stroke(&ellipse(13.8, 17.8, 0.62, 0.52), 0.08, 0x2f6fc0);
    write(
        &mut s.marker,
        "HERE IT IS",
        [6.2, 20.6],
        hand(0.5, 0.08, 0x2f6fc0, 0.6),
    );
    s.marker.stroke(
        &curve(&[[10.9, 20.2], [12.2, 19.6], [13.3, 18.5]], false),
        0.07,
        0x2f6fc0,
    );
    // The teacher.
    write(&mut s.marker, "C-", [15.6, 25.4], hand(2.1, 0.17, RED, 0.3));
    s.marker.stroke(&circle(16.9, 24.4, 1.95), 0.12, RED);
    write(
        &mut s.marker,
        "NICE CAR.",
        [4.2, 24.4],
        hand(0.72, 0.09, RED, 0.25),
    );
    write(
        &mut s.marker,
        "SEE ME.",
        [4.2, 25.9],
        hand(0.72, 0.09, RED, 0.25),
    );
    s.ink.fill(&star(9.6, 26.9, 0.85, 0.4, 5), 0xe2b13c);
}

/// It was like that when I got here.
pub fn apology(s: &mut Sheet) {
    ruled(&mut s.ink);
    let own = hand(0.5, 0.06, PEN, 0.6);
    let lines = [
        "DEAR MUM,",
        "",
        "THE LAMP WAS LIKE THAT",
        "WHEN I GOT HERE.",
        "",
        "ALSO THE WINDOW.",
        "",
        "THE CAR ONLY GOES FAST BY",
        "ITSELF. I DO NOT KNOW WHO",
        "BUILT THE RAMP.",
        "",
        "I AM VERY SORRY FOR THE",
        "THING YOU HAVE NOT FOUND",
        "YET.",
        "",
        "PLEASE DO NOT LOOK BEHIND",
        "THE DRESSER.",
    ];
    for (i, text) in lines.iter().enumerate() {
        write(
            &mut s.marker,
            text,
            [3.1, 4.75 + 0.75 * i as f32 * 1.0],
            own,
        );
    }
    write(&mut s.marker, "LOVE,", [3.1, 19.1], own);
    write(&mut s.marker, "ME (IT WAS NOT ME)", [3.1, 19.85], own);
    // The lamp, for the record.
    s.pencil.at([13.6, 24.0], 0.0, 1.0, |c| {
        c.stroke(&line(&[[-2.4, 1.6], [2.4, 1.6]]), 0.07, PENCIL);
        c.stroke(
            &line(&[[-1.0, 1.5], [-0.3, -0.5], [0.9, -0.2]]),
            0.09,
            PENCIL,
        );
        c.at([1.7, 0.6], 118.0, 1.0, |c| {
            c.stroke(
                &polygon(&[[-0.5, -0.7], [0.5, -0.7], [1.0, 0.7], [-1.0, 0.7]]),
                0.08,
                PENCIL,
            );
        });
        for (x, y) in [(-1.8, 1.2), (-0.4, 1.25), (0.5, 1.3), (2.6, 1.3)] {
            c.stroke(
                &polygon(&[[x, y], [x + 0.25, y - 0.2], [x + 0.3, y + 0.12]]),
                0.05,
                PENCIL,
            );
        }
        write_centred(c, "BEFORE I CAME", [0.0, 2.5], hand(0.4, 0.05, PENCIL, 0.6));
    });
    s.marker.stroke(
        &curve(
            &[
                [5.2, 23.0],
                [4.4, 22.0],
                [5.2, 21.4],
                [5.9, 22.2],
                [6.6, 21.4],
                [7.4, 22.0],
                [6.6, 23.2],
                [5.9, 24.0],
            ],
            true,
        ),
        0.09,
        RED,
    );
}

/// The league table that starts most arguments.
pub fn lap_times(s: &mut Sheet) {
    squared(&mut s.ink);
    let c = &mut s.marker;
    write(c, "LAP TIMES", [2.4, 3.0], hand(1.3, 0.16, RED, 0.6));
    write(
        c,
        "(OFFICIAL, DO NOT ERASE)",
        [2.4, 4.3],
        hand(0.42, 0.06, PEN, 0.5),
    );
    let rows = [
        ("RED ONE", "0:41", 9),
        ("BIG TRUCK", "0:58", 4),
        ("DADS CAR", "1:20", 1),
        ("THE CAT", "0:12", 0),
        ("SHOE", "NEVER", 0),
        ("LOST ONE", "?", 2),
    ];
    let own = hand(0.55, 0.075, PEN, 0.55);
    for i in 0..=rows.len() {
        let y = 6.1 + 2.0 * i as f32;
        c.stroke(&line(&[[2.0, y], [19.0, y + 0.05]]), 0.06, PENCIL);
    }
    for (i, (who, time, wins)) in rows.iter().enumerate() {
        let y = 7.45 + 2.0 * i as f32;
        write(c, who, [2.3, y], own);
        write(c, time, [9.1, y], own);
        for k in 0..*wins {
            let x = 13.2 + 0.36 * k as f32 + 0.3 * (k / 5) as f32;
            if k % 5 == 4 {
                c.stroke(
                    &line(&[[x - 1.6, y + 0.05], [x - 0.2, y - 0.75]]),
                    0.075,
                    PEN,
                );
            } else {
                c.stroke(&line(&[[x, y - 0.8], [x + 0.06, y + 0.08]]), 0.075, PEN);
            }
        }
    }
    write(
        c,
        "NOTE: THE CAT DID NOT USE",
        [2.3, 20.4],
        hand(0.46, 0.06, PEN, 0.5),
    );
    write(c, "THE TRACK.", [2.3, 21.4], hand(0.46, 0.06, PEN, 0.5));
    write(
        c,
        "PROTEST BY DAD: DENIED",
        [2.3, 23.0],
        hand(0.46, 0.06, RED, 0.5),
    );
    // A cup for the winner.
    s.crayon.at([15.6, 24.6], 6.0, 1.0, |c| {
        let cup = curve(
            &[
                [-1.5, -2.0],
                [1.5, -2.0],
                [1.2, -0.3],
                [0.3, 0.7],
                [-0.3, 0.7],
                [-1.2, -0.3],
            ],
            true,
        );
        colour_in(c, &cup, 0xe2a92e, 0.17);
        c.stroke(
            &curve(
                &[[-1.4, -1.6], [-2.4, -1.4], [-1.9, -0.2], [-1.0, -0.2]],
                false,
            ),
            0.17,
            0xe2a92e,
        );
        c.stroke(
            &curve(&[[1.4, -1.6], [2.4, -1.4], [1.9, -0.2], [1.0, -0.2]], false),
            0.17,
            0xe2a92e,
        );
        colour_in(c, &rect(-1.1, 1.5, 2.2, 0.5), 0x7a4a2c, 0.17);
        c.stroke(&line(&[[0.0, 0.7], [0.0, 1.5]]), 0.25, 0xe2a92e);
        write_centred(c, "1", [0.15, -0.6], hand(1.0, 0.17, 0x7a4a2c, 0.3));
    });
}
