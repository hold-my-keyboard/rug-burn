//! Hits, crashes, landings and everything that falls over.

use super::kit::*;
use crate::dsp::buf::{Buf, add, silence, white};
use crate::dsp::filter::{bandpass, lowpass};
use crate::dsp::rng::Rng;
use crate::dsp::{SR, TAU, secs};

pub fn metal_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.7, 1.1);
    let ring = strike(rng, DIE_CAST, size, 0.85, 0.22);
    let tap = strike(rng, DIE_CAST, size * 1.7, 0.5, 0.15);
    let edge = puff(rng, 5200.0, 0.7, 0.0004, 0.004, 0.05);
    layers(
        0.24,
        &[(0.0, 1.0, ring), (0.003, 0.5, tap), (0.0, 0.6, edge)],
    )
}

/// Two toy cars meet at full speed: a dull body blow, sheet metal, and bits.
pub fn metal_heavy(rng: &mut Rng) -> Buf {
    let size = rng.range(1.2, 1.7);
    let body = strike(rng, STEEL, size, 0.7, 0.8);
    let shell = strike(rng, DIE_CAST, size, 0.9, 0.35);
    let bits = crumble(rng, DIE_CAST, (0.6, 1.5), 90.0, 0.08, 0.5);
    let punch = thump(rng.range(150.0, 190.0), 58.0, 0.020, 0.07, 0.5);
    let edge = blast(rng, 6500.0, 500.0, 0.006, 0.014, 0.12);
    overload(
        layers(
            0.8,
            &[
                (0.0, 0.45, body),
                (0.0, 0.9, shell),
                (0.008, 0.7, bits),
                (0.0, 1.3, punch),
                (0.0, 1.0, edge),
            ],
        ),
        1.8,
    )
}

pub fn plastic_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.7, 1.15);
    let hit = strike(rng, PLASTIC, size, 0.7, 0.10);
    let skip = strike(rng, PLASTIC, size * 0.8, 0.6, 0.08);
    let gap = rng.range(0.018, 0.045);
    layers(0.16, &[(0.0, 1.0, hit), (gap, 0.4, skip)])
}

pub fn plastic_heavy(rng: &mut Rng) -> Buf {
    let size = rng.range(1.3, 1.8);
    let hit = strike(rng, PLASTIC, size, 0.75, 0.2);
    let clatter = crumble(rng, PLASTIC, (0.6, 1.3), 48.0, 0.14, 0.55);
    let punch = thump(200.0, 88.0, 0.015, 0.035, 0.25);
    layers(
        0.6,
        &[(0.0, 1.2, hit), (0.012, 0.8, clatter), (0.0, 1.0, punch)],
    )
}

pub fn wood_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.8, 1.25);
    let hit = strike(rng, WOOD, size, 0.65, 0.14);
    let floor = strike(rng, BOARD, 0.7, 0.4, 0.2);
    layers(0.2, &[(0.0, 1.0, hit), (0.001, 0.35, floor)])
}

pub fn wood_heavy(rng: &mut Rng) -> Buf {
    let size = rng.range(1.5, 2.1);
    let hit = strike(rng, WOOD, size, 0.6, 0.25);
    let floor = strike(rng, BOARD, 1.1, 0.5, 0.4);
    let second = strike(rng, WOOD, size * 0.85, 0.5, 0.2);
    let gap = rng.range(0.06, 0.11);
    layers(
        0.45,
        &[(0.0, 1.0, hit), (0.001, 0.9, floor), (gap, 0.35, second)],
    )
}

/// Glass marbles: a hard click with almost no body.
pub fn glass_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.85, 1.2);
    let hit = strike(rng, GLASS, size, 1.0, 0.25);
    let floor = strike(rng, WOOD, 0.9, 0.6, 0.06);
    layers(0.25, &[(0.0, 1.0, hit), (0.0, 0.25, floor)])
}

pub fn glass_heavy(rng: &mut Rng) -> Buf {
    let size = rng.range(1.1, 1.5);
    let hit = strike(rng, GLASS, size, 1.0, 0.35);
    let floor = strike(rng, BOARD, 0.8, 0.6, 0.25);
    let mut out = layers(0.7, &[(0.0, 1.0, hit), (0.0, 0.8, floor)]);
    let (mut t, mut gap, mut gain) = (0.09, 0.08, 0.5);
    while gap > 0.012 && t < 0.6 {
        let hop = strike(rng, GLASS, size, 0.9, 0.08);
        add(&mut out, &hop, secs(t), gain);
        t += gap;
        gap *= rng.range(0.68, 0.80);
        gain *= 0.72;
    }
    out
}

/// Cushions, quilts, plush: a push of air, no ring at all.
pub fn fabric_light(rng: &mut Rng) -> Buf {
    let mut out = white(secs(0.16), rng);
    lowpass(&mut out, rng.range(500.0, 800.0));
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= (t / 0.006).min(1.0) * (-t / 0.028).exp();
    }
    let body = thump(130.0, 75.0, 0.012, 0.030, 0.16);
    add(&mut out, &body, 0, 0.25);
    out
}

pub fn fabric_heavy(rng: &mut Rng) -> Buf {
    let mut out = white(secs(0.45), rng);
    lowpass(&mut out, rng.range(300.0, 480.0));
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= 2.0 * (t / 0.010).min(1.0) * (-t / 0.070).exp();
    }
    let body = thump(105.0, 48.0, 0.030, 0.085, 0.4);
    add(&mut out, &body, 0, 0.9);
    out
}

pub fn tin_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.85, 1.15);
    strike(rng, TIN, size, 0.8, 0.35)
}

/// A can gets run over: it rings, buckles and pops back.
pub fn tin_heavy(rng: &mut Rng) -> Buf {
    let hit = strike(rng, TIN, 1.2, 0.85, 0.45);
    let buckle = crumble(rng, TIN, (0.7, 1.6), 65.0, 0.10, 0.4);
    let dent = thump(310.0, 140.0, 0.02, 0.035, 0.2);
    layers(
        0.6,
        &[(0.0, 1.0, hit), (0.015, 0.7, buckle), (0.0, 0.8, dent)],
    )
}

pub fn cardboard_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.8, 1.2);
    let hit = strike(rng, BOX, size, 0.5, 0.16);
    let skin = puff(rng, 1100.0, 0.7, 0.001, 0.010, 0.1);
    layers(0.18, &[(0.0, 1.0, hit), (0.0, 0.5, skin)])
}

pub fn cardboard_heavy(rng: &mut Rng) -> Buf {
    let hit = strike(rng, BOX, 1.4, 0.5, 0.35);
    let crumple = crackle(rng, 1500.0, 0.6, 520.0, 0.09, 0.45);
    let push = thump(120.0, 62.0, 0.02, 0.05, 0.3);
    layers(
        0.5,
        &[(0.0, 1.2, hit), (0.01, 2.0, crumple), (0.0, 0.9, push)],
    )
}

/// A book falls flat or is knocked off its edge.
pub fn book_light(rng: &mut Rng) -> Buf {
    let slap = puff(rng, 900.0, 0.5, 0.001, 0.014, 0.15);
    let body = strike(rng, BOARD, 0.9, 0.35, 0.2);
    layers(0.2, &[(0.0, 1.0, slap), (0.0, 0.7, body)])
}

pub fn book_heavy(rng: &mut Rng) -> Buf {
    let slap = blast(rng, 3400.0, 350.0, 0.012, 0.028, 0.3);
    let body = strike(rng, BOARD, 1.4, 0.5, 0.5);
    let pages = crackle(rng, 3200.0, 0.5, 260.0, 0.12, 0.4);
    let push = thump(95.0, 46.0, 0.03, 0.08, 0.4);
    layers(
        0.55,
        &[
            (0.0, 1.2, slap),
            (0.0, 0.9, body),
            (0.03, 0.8, pages),
            (0.0, 1.0, push),
        ],
    )
}

/// Interlocking bricks: sharp little plastic clicks, many of them.
pub fn brick_light(rng: &mut Rng) -> Buf {
    let size = rng.range(0.55, 0.8);
    let hit = strike(rng, PLASTIC, size, 0.95, 0.08);
    let stud = strike(rng, PLASTIC, size * 0.7, 1.0, 0.05);
    let gap = rng.range(0.006, 0.02);
    layers(0.12, &[(0.0, 1.0, hit), (gap, 0.6, stud)])
}

pub fn brick_heavy(rng: &mut Rng) -> Buf {
    let fall = crumble(rng, PLASTIC, (0.45, 1.1), 95.0, 0.30, 1.1);
    let punch = thump(190.0, 85.0, 0.015, 0.035, 0.2);
    let hit = strike(rng, PLASTIC, 1.4, 0.8, 0.15);
    layers(1.1, &[(0.0, 1.0, fall), (0.0, 0.9, punch), (0.0, 0.9, hit)])
}

/// A nail glances off.
pub fn ricochet(rng: &mut Rng) -> Buf {
    let n = secs(0.5);
    let start = rng.range(3400.0, 5200.0);
    let mut phase = 0.0f32;
    let mut out: Buf = (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let hz = start * (0.42 + 0.58 * (-t / 0.16).exp());
            phase += TAU * hz / SR;
            let spin = 1.0 + 0.4 * (TAU * 55.0 * t).sin();
            0.4 * phase.sin() * spin * (t / 0.002).min(1.0) * (-t / 0.10).exp()
        })
        .collect();
    let tick = strike(rng, DIE_CAST, 0.6, 1.0, 0.1);
    add(&mut out, &tick, 0, 0.9);
    out
}

/// Tells the shooter that it landed: dry, short, not from the room.
pub fn hit_marker(rng: &mut Rng) -> Buf {
    let tick = strike(rng, WOOD, 0.55, 0.9, 0.05);
    let body = strike(rng, PLASTIC, 0.9, 0.9, 0.05);
    layers(0.05, &[(0.0, 1.0, tick), (0.0, 0.6, body)])
}

pub fn hit_kill(rng: &mut Rng) -> Buf {
    let one = strike(rng, WOOD, 0.62, 0.9, 0.08);
    let two = strike(rng, WOOD, 0.46, 0.95, 0.10);
    let bell = toy_note(rng, 1318.5, 0.35);
    layers(
        0.4,
        &[(0.0, 0.9, one), (0.07, 1.0, two), (0.07, 0.35, bell)],
    )
}

/// Everything at once: the car is gone.
pub fn wreck(rng: &mut Rng) -> Buf {
    let boom = super::blasts::explosion_large(rng);
    let metal = crumble(rng, STEEL, (0.6, 1.8), 34.0, 0.35, 1.6);
    let parts = crumble(rng, DIE_CAST, (0.5, 1.4), 60.0, 0.55, 2.2);
    let glass = crackle(rng, 6400.0, 0.7, 260.0, 0.3, 1.2);
    overload(
        layers(
            2.6,
            &[
                (0.0, 1.0, boom),
                (0.02, 0.30, metal),
                (0.12, 0.32, parts),
                (0.05, 0.5, glass),
            ],
        ),
        1.5,
    )
}

/// Slow, heavy, and it does not stop: sheet metal folding under a tank.
pub fn crush(rng: &mut Rng) -> Buf {
    let fold = crumble(rng, STEEL, (0.45, 1.3), 55.0, 0.40, 1.2);
    let crackling = crumble(rng, DIE_CAST, (0.5, 1.6), 80.0, 0.35, 1.1);
    let mut groan = silence(secs(1.0));
    // Sheet metal gives way in jerks: stick and slip, slower and slower.
    let mut t = 0.0;
    while t < 0.8 {
        let hz = rng.range(280.0, 420.0) * (1.0 - 0.3 * t);
        ring(&mut groan, secs(t), hz, 0.012, 0.6);
        ring(&mut groan, secs(t), hz * 2.7, 0.008, 0.4);
        t += rng.range(0.008, 0.02) * (1.0 + 2.0 * t);
    }
    let punch = thump(130.0, 44.0, 0.04, 0.16, 0.8);
    overload(
        layers(
            1.25,
            &[
                (0.0, 0.5, fold),
                (0.03, 0.6, crackling),
                (0.02, 0.7, groan),
                (0.0, 1.3, punch),
            ],
        ),
        1.8,
    )
}

pub fn part_tear(rng: &mut Rng) -> Buf {
    let snap = blast(rng, 9000.0, 900.0, 0.005, 0.012, 0.15);
    let sheet = strike(rng, STEEL, 0.7, 0.9, 0.5);
    let bits = crumble(rng, DIE_CAST, (0.5, 1.1), 70.0, 0.10, 0.4);
    layers(
        0.55,
        &[(0.0, 1.2, snap), (0.004, 0.6, sheet), (0.02, 0.7, bits)],
    )
}

/// A door or bumper bounces across the floor.
pub fn part_bounce(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(1.0));
    let (mut t, mut gap, mut gain) = (0.0, rng.range(0.16, 0.24), 1.0);
    while t < 0.8 && gain > 0.06 {
        let size = rng.range(0.7, 1.2);
        let clank = strike(rng, DIE_CAST, size, 0.75, 0.2);
        add(&mut out, &clank, secs(t), gain);
        let floor = strike(rng, BOARD, 0.8, 0.5, 0.15);
        add(&mut out, &floor, secs(t), gain * 0.4);
        t += gap;
        gap *= rng.range(0.55, 0.8);
        gain *= 0.62;
    }
    out
}

pub fn land_light(rng: &mut Rng) -> Buf {
    let tyres = thump(150.0, 82.0, 0.015, 0.035, 0.2);
    let rattle = crumble(rng, DIE_CAST, (0.9, 1.4), 45.0, 0.05, 0.2);
    let rubber = puff(rng, 700.0, 0.7, 0.002, 0.022, 0.15);
    layers(
        0.25,
        &[(0.0, 1.0, tyres), (0.004, 0.18, rattle), (0.0, 0.6, rubber)],
    )
}

pub fn land_heavy(rng: &mut Rng) -> Buf {
    let floor = strike(rng, BOARD, 1.5, 0.5, 0.7);
    let body = thump(120.0, 42.0, 0.030, 0.12, 0.6);
    let frame = strike(rng, STEEL, 1.2, 0.6, 0.5);
    let rattle = crumble(rng, DIE_CAST, (0.8, 1.6), 60.0, 0.12, 0.5);
    overload(
        layers(
            0.75,
            &[
                (0.0, 0.8, floor),
                (0.0, 1.5, body),
                (0.0, 0.25, frame),
                (0.02, 0.35, rattle),
            ],
        ),
        1.5,
    )
}

/// Dry suspension: a short stick-slip chirp.
pub fn squeak(rng: &mut Rng) -> Buf {
    let n = secs(0.16);
    let base = rng.range(780.0, 1150.0);
    let mut phase = 0.0f32;
    let mut out: Buf = (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let hz = base * (1.0 + 0.28 * (t * std::f32::consts::PI).sin());
            phase += TAU * hz * (1.0 + 0.03 * rng.signed()) / SR;
            let tone = phase.sin() + 0.5 * (2.0 * phase).sin() + 0.3 * (3.0 * phase).sin();
            tone * (t * std::f32::consts::PI).sin().powi(2)
        })
        .collect();
    bandpass(&mut out, base * 1.8, 0.8);
    out
}

/// Nail through a tin wall, seen from inside the car that was hit.
pub fn armor_dull(rng: &mut Rng) -> Buf {
    let hit = strike(rng, DIE_CAST, 1.6, 0.6, 0.2);
    let punch = thump(180.0, 90.0, 0.012, 0.030, 0.15);
    layers(0.22, &[(0.0, 1.0, hit), (0.0, 0.7, punch)])
}
