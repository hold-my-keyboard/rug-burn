//! The tune of a match, in three moods that fit on top of each other.

use super::players::{bass, brass, brush, clap, piano, shaker, snare, ukulele};
use super::{Line, Score};
use crate::bank::kit::{WOOD, beep, strike, thump};
use crate::dsp::midi_hz;

/// The match tune. `heat` 0 = sneaking, 1 = fighting, 2 = the last minute.
pub fn tape(heat: u32) -> Vec<f32> {
    const BARS: usize = 8;
    let mut score = Score::new("tune chase", 132.0, 0.0, BARS);
    const SNEAK: Line = &[
        (38, 3),
        (38, 2),
        (41, 1),
        (0, 1),
        (40, 1),
        (38, 3),
        (38, 1),
        (44, 1),
        (43, 1),
        (41, 1),
        (40, 1),
    ];
    const LIFT: Line = &[
        (43, 3),
        (43, 2),
        (46, 1),
        (0, 1),
        (45, 1),
        (45, 2),
        (45, 1),
        (43, 1),
        (41, 1),
        (40, 1),
        (38, 1),
        (37, 1),
    ];
    for (bar, line) in [(0, SNEAK), (2, SNEAK), (4, LIFT), (6, SNEAK)] {
        score.line(bar, line, 0, 0.75, 0.0, bass);
        if heat > 0 {
            score.line(bar, line, 12, 0.30, 0.25, ukulele);
        }
    }
    const HINT: Line = &[(0, 4), (86, 1), (85, 1), (86, 2)];
    for bar in [3, 7] {
        score.line(bar, HINT, 0, 0.34, -0.35, piano);
    }
    for bar in 0..BARS {
        let at = (bar * 8) as f32;
        for step in 0..8 {
            let beans = shaker(&mut score.rng);
            let accent = if step % 2 == 0 { 0.20 } else { 0.10 };
            score.put(at + step as f32, &beans, accent, -0.4);
        }
        let block = strike(&mut score.rng, WOOD, 1.2, 0.9, 0.1);
        for step in [2.0, 5.0] {
            score.put(at + step, &block, 0.22, 0.5);
        }
        if heat == 0 {
            let hit = brush(&mut score.rng, 3000.0, 0.5, 0.05);
            score.put(at + 6.0, &hit, 0.22, 0.1);
            continue;
        }
        let kick = thump(140.0, 52.0, 0.02, 0.08, 0.3);
        for (step, gain) in [(0.0, 0.85), (3.0, 0.55), (4.0, 0.7), (7.0, 0.35)] {
            score.put(at + step, &kick, gain, 0.0);
        }
        for (step, gain) in [(2.0, 0.60), (6.0, 0.62), (3.5, 0.14), (7.5, 0.18)] {
            let drum = snare(&mut score.rng);
            score.put(at + step, &drum, gain, 0.1);
        }
        if bar == 3 || bar == 7 {
            for (k, step) in [4.5, 5.0, 5.5, 6.5, 7.0].into_iter().enumerate() {
                let drum = snare(&mut score.rng);
                score.put(at + step, &drum, 0.28 + 0.06 * k as f32, 0.1);
            }
        }
        if heat == 2 {
            for step in [1.0, 3.0, 5.0, 7.0] {
                let hands = clap(&mut score.rng);
                score.put(at + step, &hands, 0.34, -0.3);
            }
            // A toy alarm nags on every beat, a little higher every second bar.
            let hz = midi_hz(86.0 + (bar / 2) as f32);
            for step in [0.0, 2.0, 4.0, 6.0] {
                let ping = beep(hz, 0.05, 0.4);
                score.put(at + step, &ping, 0.10, 0.6);
            }
        }
    }
    if heat > 0 {
        const RUN: Line = &[
            (74, 1),
            (81, 1),
            (86, 1),
            (81, 1),
            (77, 1),
            (81, 1),
            (76, 1),
            (81, 1),
        ];
        const RUN_UP: Line = &[
            (79, 1),
            (82, 1),
            (86, 1),
            (82, 1),
            (81, 1),
            (85, 1),
            (88, 1),
            (85, 1),
        ];
        for bar in 0..BARS {
            let line = if bar / 2 == 2 { RUN_UP } else { RUN };
            score.line(bar, line, 0, 0.20, -0.35, piano);
        }
        const STAB: Line = &[(0, 3), (62, 1), (0, 2), (62, 1), (0, 1)];
        for (bar, up) in [(1, 0), (3, 0), (4, 5), (5, 7), (7, 0)] {
            for third in [0, 3, 7] {
                score.line(bar, STAB, up + third, 0.10, 0.15, brass);
            }
        }
    }
    if heat == 2 {
        const CLIMB: Line = &[
            (74, 6),
            (0, 2),
            (75, 6),
            (0, 2),
            (76, 6),
            (0, 2),
            (77, 6),
            (0, 2),
            (79, 6),
            (0, 2),
            (81, 6),
            (0, 2),
            (82, 4),
            (81, 4),
            (85, 6),
            (0, 2),
        ];
        score.line(0, CLIMB, 0, 0.13, -0.1, brass);
    }
    score.finish()
}
