//! Sounds that tell the player something: pickups, match signals, menu and garage.
//!
//! They belong to one toy box: toy piano, wood blocks, a tin whistle, a cheap beeper.

use super::kit::*;
use crate::dsp::buf::{Buf, add, silence, white};
use crate::dsp::filter::{bandpass, highpass, lowpass, peak};
use crate::dsp::rng::Rng;
use crate::dsp::{SR, TAU, lerp, midi_hz, secs};

/// Toy piano notes one after the other: MIDI note, start, loudness.
fn melody(rng: &mut Rng, notes: &[(f32, f32, f32)], seconds: f32) -> Buf {
    let mut out = silence(secs(seconds));
    for (note, at, gain) in notes {
        let one = toy_note(rng, midi_hz(*note), seconds - at);
        add(&mut out, &one, secs(*at), *gain);
    }
    out
}

/// A tin whistle or kazoo: a buzzing tone with breath, sliding into the note.
pub fn kazoo(rng: &mut Rng, note: f32, seconds: f32) -> Buf {
    let n = secs(seconds);
    let hz = midi_hz(note);
    let mut phase = 0.0f32;
    let mut out: Buf = (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let slide = 1.0 - 0.06 * (-t / 0.025).exp();
            let vibrato = 1.0 + 0.008 * (TAU * 6.1 * t).sin() * (t / 0.15).min(1.0);
            phase += TAU * hz * slide * vibrato / SR;
            // Paper membrane: many harmonics, a little rattle.
            let s = phase.sin();
            let buzz = (3.2 * s).tanh() + 0.35 * (2.0 * phase).sin() + 0.06 * rng.signed();
            let ends = (t / 0.015).min(1.0) * ((seconds - t) / 0.045).clamp(0.0, 1.0);
            buzz * ends
        })
        .collect();
    peak(&mut out, 1150.0, 1.6, 7.0);
    lowpass(&mut out, 4200.0);
    out
}

fn fanfare(rng: &mut Rng, chords: &[(&[f32], f32, f32)], seconds: f32) -> Buf {
    let mut out = silence(secs(seconds));
    for (notes, at, length) in chords {
        for note in *notes {
            let voice = kazoo(rng, *note, *length);
            add(
                &mut out,
                &voice,
                secs(*at),
                0.5 / (notes.len() as f32).sqrt(),
            );
        }
        let drum = thump(170.0, 85.0, 0.02, 0.07, 0.25);
        add(&mut out, &drum, secs(*at), 0.7);
    }
    out
}

pub fn pickup_repair(rng: &mut Rng) -> Buf {
    let mut out = melody(
        rng,
        &[(76.0, 0.10, 0.8), (79.0, 0.18, 0.8), (84.0, 0.26, 1.0)],
        0.9,
    );
    for k in 0..4 {
        let click = strike(rng, DIE_CAST, 0.6, 0.8, 0.05);
        add(&mut out, &click, secs(0.030 * k as f32), 0.5);
    }
    out
}

pub fn pickup_ammo(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(0.45));
    for k in 0..5 {
        let size = rng.range(0.7, 0.9);
        let shell = strike(rng, DIE_CAST, size, 0.8, 0.1);
        add(&mut out, &shell, secs(0.045 * k as f32), 0.7);
    }
    let lock = strike(rng, STEEL, 0.5, 0.8, 0.2);
    add(&mut out, &lock, secs(0.24), 0.8);
    out
}

pub fn pickup_boost(rng: &mut Rng) -> Buf {
    let rise = whoosh(rng, 500.0, 5200.0, 1.3, 0.75, 0.42);
    let notes = melody(rng, &[(79.0, 0.0, 0.8), (86.0, 0.09, 1.0)], 0.7);
    layers(0.7, &[(0.0, 1.0, rise), (0.05, 0.8, notes)])
}

pub fn pickup_overcharge(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(1.0));
    let mut phase = 0.0f32;
    for (i, x) in out.iter_mut().take(secs(0.55)).enumerate() {
        let t = i as f32 / SR / 0.55;
        phase += TAU * lerp(110.0, 880.0, t.powi(2)) / SR;
        let ends = (t / 0.05).min(1.0) * ((1.0 - t) / 0.06).min(1.0);
        *x = 0.5 * (phase.sin() + 0.5 * (2.0 * phase).sin() + 0.35 * (3.0 * phase).sin()) * ends;
    }
    let sparks = crackle(rng, 4800.0, 0.8, 300.0, 0.4, 0.8);
    add(&mut out, &sparks, 0, 0.9);
    let bell = melody(rng, &[(81.0, 0.0, 0.8), (88.0, 0.0, 0.7)], 0.5);
    add(&mut out, &bell, secs(0.5), 0.8);
    out
}

pub fn pickup_shield(rng: &mut Rng) -> Buf {
    let n = secs(0.9);
    let mut out = silence(n);
    for (ratio, gain) in [(1.0, 1.0), (1.5, 0.7), (2.0, 0.6), (3.0, 0.3)] {
        let mut phase = 0.0f32;
        for (i, x) in out.iter_mut().enumerate() {
            let t = i as f32 / SR;
            phase += TAU * 349.2 * ratio * (1.0 + 0.004 * (TAU * 7.0 * t).sin()) / SR;
            *x += 0.4 * gain * phase.sin() * (t / 0.12).min(1.0) * (-t / 0.25).exp();
        }
    }
    let air = whoosh(rng, 900.0, 2600.0, 1.5, 0.3, 0.6);
    add(&mut out, &air, 0, 0.35);
    out
}

pub fn pad_ready(rng: &mut Rng) -> Buf {
    melody(rng, &[(83.0, 0.0, 0.7), (88.0, 0.07, 0.6)], 0.6)
}

pub fn booster(rng: &mut Rng) -> Buf {
    let zip = whoosh(rng, 420.0, 6200.0, 1.6, 0.45, 0.5);
    let spring = strike(rng, BLADE, 2.6, 0.7, 0.4);
    let push = thump(90.0, 160.0, 0.08, 0.10, 0.4);
    layers(
        0.6,
        &[(0.0, 1.3, zip), (0.0, 0.25, spring), (0.0, 0.8, push)],
    )
}

pub fn spawn(rng: &mut Rng) -> Buf {
    let drop = strike(rng, DIE_CAST, 1.3, 0.6, 0.2);
    let tyres = thump(160.0, 75.0, 0.02, 0.05, 0.2);
    let chime = melody(
        rng,
        &[(72.0, 0.0, 0.6), (79.0, 0.06, 0.6), (84.0, 0.12, 0.8)],
        0.7,
    );
    layers(
        0.85,
        &[(0.0, 0.7, drop), (0.0, 0.9, tyres), (0.08, 0.7, chime)],
    )
}

pub fn countdown(rng: &mut Rng) -> Buf {
    let block = strike(rng, WOOD, 0.95, 0.85, 0.15);
    let pip = beep(880.0, 0.13, 0.35);
    layers(0.2, &[(0.0, 1.0, block), (0.0, 0.55, pip)])
}

pub fn go(rng: &mut Rng) -> Buf {
    let horn = fanfare(rng, &[(&[69.0, 73.0, 76.0, 81.0], 0.0, 0.65)], 0.9);
    let pip = beep(1760.0, 0.42, 0.35);
    layers(0.9, &[(0.0, 1.0, horn), (0.0, 0.35, pip)])
}

pub fn streak(rng: &mut Rng) -> Buf {
    fanfare(
        rng,
        &[
            (&[69.0, 73.0], 0.0, 0.10),
            (&[73.0, 76.0], 0.12, 0.10),
            (&[76.0, 81.0, 85.0], 0.24, 0.42),
        ],
        0.85,
    )
}

pub fn lead_won(rng: &mut Rng) -> Buf {
    fanfare(
        rng,
        &[
            (&[74.0, 78.0], 0.0, 0.12),
            (&[78.0, 81.0, 86.0], 0.14, 0.38),
        ],
        0.7,
    )
}

pub fn lead_lost(rng: &mut Rng) -> Buf {
    fanfare(
        rng,
        &[(&[73.0, 76.0], 0.0, 0.14), (&[68.0, 72.0], 0.16, 0.38)],
        0.7,
    )
}

pub fn zone_move(rng: &mut Rng) -> Buf {
    let mut out = melody(
        rng,
        &[(76.0, 0.0, 0.8), (71.0, 0.16, 0.8), (76.0, 0.32, 0.8)],
        1.0,
    );
    let block = strike(rng, WOOD, 0.8, 0.8, 0.1);
    for k in 0..3 {
        add(&mut out, &block, secs(0.16 * k as f32), 0.5);
    }
    out
}

pub fn zone_take(rng: &mut Rng) -> Buf {
    melody(
        rng,
        &[
            (72.0, 0.0, 0.8),
            (76.0, 0.08, 0.8),
            (79.0, 0.16, 0.9),
            (84.0, 0.24, 1.0),
        ],
        1.1,
    )
}

pub fn lap(rng: &mut Rng) -> Buf {
    melody(rng, &[(88.0, 0.0, 1.0), (93.0, 0.10, 1.0)], 0.8)
}

pub fn final_lap(rng: &mut Rng) -> Buf {
    // A hand bell, rung three times.
    let mut out = silence(secs(1.5));
    for k in 0..3 {
        for (hz, tau, gain) in [
            (1244.0, 0.45, 1.0),
            (2489.0, 0.30, 0.5),
            (2950.0, 0.22, 0.6),
            (3710.0, 0.18, 0.45),
            (5230.0, 0.12, 0.35),
        ] {
            ring(
                &mut out,
                secs(0.17 * k as f32),
                hz * rng.range(0.998, 1.002),
                tau,
                gain,
            );
        }
    }
    out
}

pub fn one_minute(rng: &mut Rng) -> Buf {
    fanfare(
        rng,
        &[
            (&[76.0, 81.0], 0.0, 0.10),
            (&[76.0, 81.0], 0.14, 0.10),
            (&[76.0, 81.0, 85.0], 0.28, 0.30),
        ],
        0.75,
    )
}

pub fn victory(rng: &mut Rng) -> Buf {
    let brass = fanfare(
        rng,
        &[
            (&[69.0, 73.0, 76.0], 0.0, 0.16),
            (&[69.0, 73.0, 76.0], 0.20, 0.08),
            (&[69.0, 73.0, 76.0], 0.30, 0.08),
            (&[74.0, 78.0, 81.0], 0.40, 0.30),
            (&[76.0, 80.0, 83.0], 0.75, 0.30),
            (&[81.0, 85.0, 88.0], 1.10, 0.95),
        ],
        2.4,
    );
    let bells = melody(
        rng,
        &[(93.0, 1.10, 0.8), (97.0, 1.22, 0.7), (100.0, 1.34, 0.8)],
        2.4,
    );
    layers(2.4, &[(0.0, 1.0, brass), (0.0, 0.6, bells)])
}

pub fn defeat(rng: &mut Rng) -> Buf {
    fanfare(
        rng,
        &[
            (&[69.0, 72.0], 0.0, 0.30),
            (&[68.0, 71.0], 0.36, 0.30),
            (&[67.0, 70.0], 0.72, 0.30),
            (&[62.0, 66.0, 69.0], 1.08, 0.95),
        ],
        2.2,
    )
}

pub fn match_over(rng: &mut Rng) -> Buf {
    // A tin whistle: pea and all.
    let n = secs(1.3);
    let mut out = silence(n);
    let mut phase = 0.0f32;
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let blow = if t < 0.22 {
            (t / 0.02).min(1.0) * ((0.22 - t) / 0.03).min(1.0)
        } else if t > 0.30 {
            ((t - 0.30) / 0.02).min(1.0) * ((1.25 - t) / 0.12).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let pea = 1.0 + 0.045 * (TAU * 31.0 * t).sin();
        phase += TAU * 2350.0 * pea / SR;
        *x = blow
            * (phase.sin() + 0.25 * (2.0 * phase).sin() + 0.25 * rng.signed())
            * (0.75 + 0.25 * (TAU * 31.0 * t).sin());
    }
    out
}

pub fn low_health(rng: &mut Rng) -> Buf {
    let tick = strike(rng, WOOD, 1.4, 0.6, 0.12);
    let pip = beep(620.0, 0.11, 0.8);
    layers(0.16, &[(0.0, 0.6, tick), (0.0, 0.7, pip)])
}

pub fn ui_hover(rng: &mut Rng) -> Buf {
    let size = rng.range(0.42, 0.50);
    strike(rng, WOOD, size, 0.55, 0.04)
}

/// A good switch: finger down, contact, a touch of the case.
pub fn ui_click(rng: &mut Rng) -> Buf {
    let down = strike(rng, PLASTIC, 0.75, 0.9, 0.05);
    let contact = strike(rng, DIE_CAST, 0.45, 0.9, 0.03);
    let case = strike(rng, WOOD, 1.1, 0.4, 0.06);
    layers(
        0.08,
        &[(0.0, 0.7, down), (0.007, 0.5, contact), (0.0, 0.45, case)],
    )
}

pub fn ui_back(rng: &mut Rng) -> Buf {
    let down = strike(rng, PLASTIC, 1.25, 0.7, 0.06);
    let case = strike(rng, WOOD, 1.7, 0.4, 0.08);
    layers(0.1, &[(0.0, 0.8, down), (0.004, 0.7, case)])
}

pub fn ui_toggle_on(rng: &mut Rng) -> Buf {
    let a = strike(rng, PLASTIC, 1.0, 0.8, 0.04);
    let b = strike(rng, WOOD, 0.62, 0.8, 0.06);
    layers(0.12, &[(0.0, 0.6, a), (0.035, 1.0, b)])
}

pub fn ui_toggle_off(rng: &mut Rng) -> Buf {
    let a = strike(rng, WOOD, 0.62, 0.8, 0.06);
    let b = strike(rng, PLASTIC, 1.4, 0.7, 0.05);
    layers(0.12, &[(0.0, 0.7, a), (0.035, 0.9, b)])
}

pub fn ui_slide(rng: &mut Rng) -> Buf {
    let size = rng.range(0.5, 0.56);
    strike(rng, PLASTIC, size, 0.8, 0.03)
}

pub fn ui_error(rng: &mut Rng) -> Buf {
    let low = beep(196.0, 0.09, 1.0);
    let lower = beep(174.6, 0.14, 1.0);
    let knock = strike(rng, WOOD, 1.6, 0.6, 0.1);
    layers(
        0.3,
        &[(0.0, 0.7, low), (0.12, 0.8, lower), (0.0, 0.5, knock)],
    )
}

pub fn ui_confirm(rng: &mut Rng) -> Buf {
    let drawer = strike(rng, DIE_CAST, 0.9, 0.7, 0.15);
    let bell = melody(rng, &[(84.0, 0.0, 0.9), (91.0, 0.075, 1.0)], 0.8);
    layers(0.8, &[(0.0, 0.5, drawer), (0.02, 0.9, bell)])
}

pub fn ratchet(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(0.42));
    let mut t = 0.0;
    while t < 0.33 {
        let size = rng.range(0.56, 0.62);
        let tooth = strike(rng, DIE_CAST, size, 0.9, 0.04);
        add(&mut out, &tooth, secs(t), rng.range(0.7, 1.0));
        t += rng.range(0.026, 0.032);
    }
    out
}

pub fn part_on(rng: &mut Rng) -> Buf {
    let seat = strike(rng, DIE_CAST, 1.5, 0.75, 0.2);
    let thud = thump(190.0, 95.0, 0.012, 0.03, 0.15);
    let screw = ratchet(rng);
    layers(
        0.6,
        &[(0.0, 1.0, seat), (0.0, 0.8, thud), (0.10, 0.45, screw)],
    )
}

pub fn part_off(rng: &mut Rng) -> Buf {
    let screw = ratchet(rng);
    let pull = strike(rng, STEEL, 0.55, 0.7, 0.25);
    layers(0.6, &[(0.0, 0.5, screw), (0.33, 0.8, pull)])
}

/// Shake, shake, spray.
pub fn spray(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(1.0));
    for k in 0..4 {
        let size = rng.range(0.40, 0.46);
        let ball = strike(rng, TIN, size, 0.95, 0.07);
        add(&mut out, &ball, secs(0.075 * k as f32), rng.range(0.5, 0.8));
    }
    let mut mist = white(secs(0.62), rng);
    bandpass(&mut mist, 6200.0, 0.6);
    highpass(&mut mist, 2200.0);
    for (i, x) in mist.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= (t / 0.015).min(1.0)
            * ((0.62 - t) / 0.07).clamp(0.0, 1.0)
            * (1.0 + 0.15 * (TAU * 9.0 * t).sin());
    }
    add(&mut out, &mist, secs(0.36), 1.1);
    out
}

pub fn toast(rng: &mut Rng) -> Buf {
    melody(rng, &[(88.0, 0.0, 0.8)], 0.5)
}

/// Paper bands sliding in from the side.
pub fn whoosh_in(rng: &mut Rng) -> Buf {
    let mut slide = whoosh(rng, 900.0, 2600.0, 0.7, 0.6, 0.34);
    let stop = strike(rng, WOOD, 1.7, 0.4, 0.08);
    add(&mut slide, &stop, secs(0.26), 0.25);
    slide
}

/// And out again.
pub fn whoosh_out(rng: &mut Rng) -> Buf {
    whoosh(rng, 2400.0, 800.0, 0.7, 0.3, 0.36)
}
