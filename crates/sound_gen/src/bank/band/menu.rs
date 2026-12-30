//! The tune of the main menu, for a game without its title song (`assets/songs`).

use super::players::{brass, brush, clap, piano, shaker};
use super::{Line, Score, oompah};
use crate::bank::kit::{WOOD, strike, thump};

pub fn tape() -> Vec<f32> {
    let mut score = Score::new("tune menu", 112.0, 0.30, 16);
    const F: (u8, [u8; 3]) = (41, [65, 69, 72]);
    const D_MINOR: (u8, [u8; 3]) = (38, [65, 69, 74]);
    const G_MINOR: (u8, [u8; 3]) = (43, [67, 70, 74]);
    const G7: (u8, [u8; 3]) = (43, [65, 71, 74]);
    const C7: (u8, [u8; 3]) = (36, [64, 70, 72]);
    const B_FLAT: (u8, [u8; 3]) = (46, [65, 70, 74]);
    oompah(
        &mut score,
        &[
            F, D_MINOR, G_MINOR, C7, F, B_FLAT, C7, F, B_FLAT, F, B_FLAT, F, G7, C7, F, C7,
        ],
        0.62,
    );
    const FIRST: Line = &[
        (72, 1),
        (77, 1),
        (81, 1),
        (77, 1),
        (84, 2),
        (81, 2),
        (81, 1),
        (77, 1),
        (74, 2),
        (77, 3),
        (0, 1),
        (74, 1),
        (79, 1),
        (82, 1),
        (79, 1),
        (86, 2),
        (82, 2),
        (84, 1),
        (82, 1),
        (79, 1),
        (76, 1),
        (72, 2),
        (0, 2),
        (72, 1),
        (77, 1),
        (81, 1),
        (77, 1),
        (84, 2),
        (81, 2),
        (82, 1),
        (84, 1),
        (86, 2),
        (89, 2),
        (86, 2),
        (84, 1),
        (81, 1),
        (77, 1),
        (81, 1),
        (79, 2),
        (76, 2),
        (77, 2),
        (0, 1),
        (72, 1),
        (77, 2),
        (0, 2),
    ];
    const SECOND: Line = &[
        (74, 2),
        (70, 1),
        (74, 1),
        (77, 3),
        (74, 1),
        (72, 2),
        (69, 1),
        (72, 1),
        (77, 3),
        (0, 1),
        (74, 2),
        (70, 1),
        (74, 1),
        (77, 2),
        (74, 2),
        (72, 4),
        (69, 2),
        (0, 2),
        (71, 1),
        (74, 1),
        (79, 2),
        (77, 1),
        (74, 1),
        (71, 2),
        (72, 1),
        (76, 1),
        (79, 2),
        (76, 1),
        (72, 1),
        (70, 2),
        (69, 1),
        (72, 1),
        (69, 1),
        (65, 1),
        (62, 1),
        (67, 1),
        (64, 1),
        (60, 1),
        (65, 2),
        (60, 2),
        (53, 2),
        (0, 2),
    ];
    score.line(0, FIRST, 0, 0.50, -0.25, piano);
    score.line(8, SECOND, 0, 0.17, 0.10, brass);
    // The piano answers in the gaps of the second half.
    const ANSWER: Line = &[(0, 6), (89, 1), (91, 1)];
    for bar in [9, 11] {
        score.line(bar, ANSWER, 0, 0.36, -0.35, piano);
    }
    for bar in 0..16usize {
        let at = (bar * 8) as f32;
        let kick = thump(120.0, 55.0, 0.02, 0.07, 0.3);
        score.put(at, &kick, 0.55, 0.0);
        score.put(at + 4.0, &kick, 0.40, 0.0);
        for beat in [2.0, 6.0] {
            let hit = brush(&mut score.rng, 3600.0, 0.5, 0.045);
            score.put(at + beat, &hit, 0.34, 0.15);
        }
        for step in 0..8 {
            let beans = shaker(&mut score.rng);
            let accent = if step % 2 == 0 { 0.10 } else { 0.17 };
            score.put(at + step as f32, &beans, accent, -0.45);
        }
        if bar % 4 == 3 {
            // A clip-clop closes every fourth bar.
            for (step, size) in [(4.0, 1.0), (5.0, 1.3), (6.0, 1.0), (7.0, 1.3)] {
                let block = strike(&mut score.rng, WOOD, size, 0.8, 0.1);
                score.put(at + step, &block, 0.32, 0.5);
            }
        }
        if bar >= 8 {
            for beat in [2.0, 6.0] {
                let hands = clap(&mut score.rng);
                score.put(at + beat, &hands, 0.26, -0.3);
            }
        }
    }
    score.finish()
}
