//! The tune of the garage.

use super::players::{bass, brush, piano, ukulele};
use super::{Line, Score};
use crate::bank::kit::{WOOD, strike};
use crate::dsp::midi_hz;

pub fn tape() -> Vec<f32> {
    let mut score = Score::new("tune garage", 92.0, 0.34, 8);
    const WALK: Line = &[
        (34, 2),
        (38, 2),
        (41, 2),
        (43, 2),
        (43, 2),
        (41, 2),
        (38, 2),
        (36, 2),
        (39, 2),
        (43, 2),
        (46, 2),
        (43, 2),
        (41, 2),
        (45, 2),
        (48, 2),
        (45, 2),
        (34, 2),
        (38, 2),
        (41, 2),
        (43, 2),
        (43, 2),
        (46, 2),
        (43, 2),
        (38, 2),
        (36, 2),
        (39, 2),
        (43, 2),
        (39, 2),
        (41, 2),
        (39, 2),
        (36, 2),
        (33, 2),
    ];
    const TINKER: Line = &[
        (0, 2),
        (74, 1),
        (77, 1),
        (82, 3),
        (0, 1),
        (0, 2),
        (74, 1),
        (77, 1),
        (81, 1),
        (79, 2),
        (0, 1),
        (0, 2),
        (75, 1),
        (79, 1),
        (82, 2),
        (79, 2),
        (81, 1),
        (77, 1),
        (72, 2),
        (0, 4),
        (0, 2),
        (74, 1),
        (77, 1),
        (82, 3),
        (0, 1),
        (86, 1),
        (84, 1),
        (82, 2),
        (79, 2),
        (0, 2),
        (0, 2),
        (75, 1),
        (72, 1),
        (75, 1),
        (79, 1),
        (77, 2),
        (0, 8),
    ];
    score.line(0, WALK, 0, 0.60, -0.05, bass);
    score.line(0, TINKER, 0, 0.44, -0.3, piano);
    const CHORDS: [[u8; 3]; 8] = [
        [62, 65, 70],
        [62, 67, 70],
        [63, 67, 70],
        [60, 65, 69],
        [62, 65, 70],
        [62, 67, 70],
        [63, 67, 72],
        [63, 65, 69],
    ];
    for (bar, chord) in CHORDS.iter().enumerate() {
        let at = (bar * 8) as f32;
        for beat in [3.0, 6.0] {
            for (k, note) in chord.iter().enumerate() {
                let string = ukulele(&mut score.rng, midi_hz(f32::from(*note)), 0.14);
                score.put(at + beat + 0.06 * k as f32, &string, 0.22, 0.35);
            }
        }
        for step in 0..4 {
            let hit = brush(&mut score.rng, 4200.0, 0.5, 0.060);
            let accent = if step % 2 == 1 { 0.28 } else { 0.14 };
            score.put(at + 2.0 * step as f32, &hit, accent, 0.2);
        }
        // Somebody tightens a screw in time.
        for step in [1.0, 5.0, 7.0] {
            let block = strike(&mut score.rng, WOOD, 0.8, 0.9, 0.08);
            score.put(at + step, &block, 0.16, 0.55);
        }
        if bar == 7 {
            for (k, step) in [2.0, 3.0, 4.0, 5.0, 6.0, 7.0].into_iter().enumerate() {
                let block = strike(&mut score.rng, WOOD, 1.5 - 0.12 * k as f32, 0.9, 0.09);
                score.put(at + step, &block, 0.30, 0.4);
            }
        }
    }
    score.finish()
}
