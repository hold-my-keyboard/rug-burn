//! Weapons: shots, launches, charges and explosions.

use super::kit::*;
use crate::dsp::buf::{Buf, add, brown, silence, white};
use crate::dsp::env::{apply, decay};
use crate::dsp::filter::{bandpass, bandpass_sweep, highpass, lowpass, lowpass_sweep};
use crate::dsp::rng::Rng;
use crate::dsp::{SR, TAU, lerp, secs};

/// An explosion. `size` 0 = a firecracker, 1 = the whole room shakes.
fn explosion(rng: &mut Rng, size: f32) -> Buf {
    let seconds = lerp(0.9, 2.6, size);
    let n = secs(seconds);
    let mut out = silence(n);
    // The shock front: a hard edge up, then under pressure.
    let front = secs(lerp(0.0012, 0.004, size));
    for (i, x) in out.iter_mut().take(front * 3).enumerate() {
        let t = i as f32 / front as f32;
        *x += 1.6 * (1.0 - t) * (-0.7 * t).exp();
    }
    let fire = blast(
        rng,
        lerp(9000.0, 6500.0, size),
        lerp(320.0, 130.0, size),
        lerp(0.05, 0.13, size),
        lerp(0.10, 0.34, size),
        seconds,
    );
    add(&mut out, &fire, 0, 2.4);
    let body = thump(
        lerp(170.0, 105.0, size),
        lerp(58.0, 33.0, size),
        lerp(0.030, 0.075, size),
        lerp(0.12, 0.42, size),
        seconds,
    );
    add(&mut out, &body, 0, lerp(1.0, 1.9, size));
    // The rumble rolls: its loudness wanders.
    let mut roll = brown(n, rng);
    lowpass(&mut roll, lerp(420.0, 210.0, size));
    let mut swell = 1.0f32;
    let mut goal = 1.0f32;
    for (i, x) in roll.iter_mut().enumerate() {
        if i % 1500 == 0 {
            goal = rng.range(0.35, 1.3);
        }
        swell += (goal - swell) * 0.0008;
        let t = i as f32 / SR;
        *x *= swell * (-t / lerp(0.22, 0.75, size)).exp() * (t / 0.02).min(1.0);
    }
    add(&mut out, &roll, 0, lerp(5.0, 9.0, size));
    let bits = crackle(
        rng,
        2600.0,
        0.6,
        lerp(260.0, 420.0, size),
        lerp(0.15, 0.5, size),
        seconds,
    );
    add(&mut out, &bits, secs(0.03), 1.3);
    overload(above(out, 28.0), lerp(1.8, 2.8, size))
}

pub fn explosion_small(rng: &mut Rng) -> Buf {
    explosion(rng, 0.12)
}

pub fn explosion_medium(rng: &mut Rng) -> Buf {
    explosion(rng, 0.5)
}

pub fn explosion_large(rng: &mut Rng) -> Buf {
    explosion(rng, 1.0)
}

/// A nail driven by compressed air: the pop of the valve and the piston on its stop.
pub fn gatling_shot(rng: &mut Rng) -> Buf {
    let pop = blast(rng, 8200.0, 900.0, 0.006, 0.013, 0.12);
    let punch = thump(rng.range(210.0, 250.0), 95.0, 0.010, 0.022, 0.12);
    let size = rng.range(0.9, 1.15);
    let piston = strike(rng, DIE_CAST, size, 0.8, 0.12);
    let air = puff(rng, 5200.0, 0.6, 0.002, 0.022, 0.12);
    let out = layers(
        0.13,
        &[
            (0.0, 1.5, pop),
            (0.0, 1.0, punch),
            (0.004, 0.42, piston),
            (0.006, 0.35, air),
        ],
    );
    overload(out, 1.8)
}

pub fn casing(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(0.32));
    let mut t = 0.0;
    let mut gap = rng.range(0.055, 0.09);
    let mut gain = 1.0;
    for _ in 0..5 {
        let size = rng.range(0.42, 0.55);
        let tick = strike(rng, DIE_CAST, size, 0.9, 0.08);
        add(&mut out, &tick, secs(t), gain);
        t += gap;
        gap *= 0.62;
        gain *= 0.55;
    }
    out
}

pub fn cannon_shot(rng: &mut Rng) -> Buf {
    let mut out = explosion(rng, 0.62);
    // The tube rings like a blown pipe, and the breech slams.
    let barrel = thump(140.0, 78.0, 0.02, 0.12, 0.8);
    add(&mut out, &barrel, 0, 0.7);
    let breech = strike(rng, STEEL, 0.8, 0.8, 0.4);
    add(&mut out, &breech, secs(0.045), 0.10);
    overload(out, 1.6)
}

pub fn cannon_reload(rng: &mut Rng) -> Buf {
    let slide = whoosh(rng, 900.0, 1600.0, 1.4, 0.6, 0.18);
    let first = strike(rng, STEEL, 0.55, 0.7, 0.25);
    let lock = strike(rng, DIE_CAST, 1.4, 0.85, 0.2);
    let thud = thump(180.0, 90.0, 0.01, 0.03, 0.15);
    layers(
        0.55,
        &[
            (0.0, 0.8, first),
            (0.05, 0.5, slide),
            (0.24, 1.0, lock),
            (0.24, 0.8, thud),
        ],
    )
}

/// Everything the capacitor held, at once.
pub fn rail_shot(rng: &mut Rng) -> Buf {
    let n = secs(1.1);
    let mut out = silence(n);
    let crack = blast(rng, 16_000.0, 1200.0, 0.004, 0.012, 0.2);
    add(&mut out, &crack, 0, 2.2);
    let body = thump(320.0, 48.0, 0.028, 0.16, 0.9);
    add(&mut out, &body, 0, 1.4);
    // The bolt: a tone that tears down through the whole range, rough with the mains.
    let mut phase = 0.0f32;
    for (i, x) in out.iter_mut().take(secs(0.35)).enumerate() {
        let t = i as f32 / SR;
        let hz = 180.0 + 5600.0 * (-t / 0.030).exp();
        phase += TAU * hz / SR;
        let rough = 1.0 + 0.8 * (TAU * 120.0 * t).sin();
        *x += 0.75 * (phase + 1.8 * (phase * 1.51).sin()).sin() * rough * (-t / 0.055).exp();
    }
    let rails = strike(rng, BLADE, 1.7, 0.9, 0.9);
    add(&mut out, &rails, 0, 0.16);
    let sizzle = crackle(rng, 5200.0, 0.7, 900.0, 0.22, 1.0);
    add(&mut out, &sizzle, secs(0.02), 1.1);
    overload(above(out, 30.0), 2.2)
}

pub fn rail_arc(rng: &mut Rng) -> Buf {
    let mut out = crackle(rng, 4200.0, 0.8, 1400.0, 0.09, 0.35);
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let hum = (TAU * 120.0 * t).sin() + 0.6 * (TAU * 360.0 * t).sin();
        *x = *x * 1.4 + 0.18 * hum * (-t / 0.10).exp();
    }
    out
}

/// Gas catches fire.
pub fn torch_start(rng: &mut Rng) -> Buf {
    let click = strike(rng, DIE_CAST, 0.7, 0.9, 0.08);
    let mut woof = white(secs(0.6), rng);
    lowpass_sweep(&mut woof, 0.9, |i| {
        let t = i as f32 / SR;
        180.0 + 2400.0 * (-((t - 0.10) / 0.09).powi(2)).exp()
    });
    for (i, x) in woof.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= (t / 0.05).min(1.0) * (-(t - 0.05).max(0.0) / 0.16).exp();
    }
    let push = thump(120.0, 62.0, 0.05, 0.12, 0.5);
    layers(
        0.65,
        &[(0.0, 0.35, click), (0.03, 1.6, woof), (0.05, 0.8, push)],
    )
}

pub fn torch_end(rng: &mut Rng) -> Buf {
    let puffed = blast(rng, 2600.0, 160.0, 0.07, 0.10, 0.45);
    let ticks = crackle(rng, 2400.0, 1.0, 45.0, 0.3, 0.45);
    layers(0.45, &[(0.0, 1.0, puffed), (0.12, 0.7, ticks)])
}

/// A spring lets go and the blade sings away.
pub fn saw_shot(rng: &mut Rng) -> Buf {
    let clack = strike(rng, STEEL, 0.6, 0.85, 0.25);
    let size = rng.range(0.95, 1.05);
    let mut sing = strike(rng, BLADE, size, 1.0, 0.9);
    let air = whoosh(rng, 700.0, 3200.0, 1.2, 0.25, 0.4);
    let kick = thump(190.0, 80.0, 0.015, 0.045, 0.3);
    for (i, x) in sing.iter_mut().enumerate() {
        // Spinning: the ring beats.
        *x *= 1.0 + 0.5 * (TAU * 38.0 * i as f32 / SR).sin();
    }
    overload(
        layers(
            0.95,
            &[
                (0.0, 0.8, clack),
                (0.004, 0.55, sing),
                (0.0, 0.6, air),
                (0.0, 1.0, kick),
            ],
        ),
        1.4,
    )
}

pub fn saw_bounce(rng: &mut Rng) -> Buf {
    let size = rng.range(0.85, 1.2);
    let blade = strike(rng, BLADE, size, 1.0, 0.7);
    let knock = strike(rng, BOARD, 0.6, 0.6, 0.2);
    let spark = crackle(rng, 6200.0, 0.8, 900.0, 0.05, 0.25);
    layers(
        0.7,
        &[(0.0, 0.9, blade), (0.0, 0.5, knock), (0.0, 0.7, spark)],
    )
}

/// Teeth through sheet metal.
pub fn saw_bite(rng: &mut Rng) -> Buf {
    let n = secs(0.5);
    let mut out = white(n, rng);
    let mut low = out.clone();
    bandpass(&mut out, 3300.0, 1.4);
    bandpass(&mut low, 1150.0, 1.8);
    let teeth = rng.range(165.0, 205.0);
    for (i, (x, l)) in out.iter_mut().zip(&low).enumerate() {
        let t = i as f32 / SR;
        // The blade slows down in the cut.
        let phase = teeth * (t - 0.35 * t * t);
        let tooth = (1.0 - phase.fract()).powi(3);
        *x = (*x * 2.2 + l * 1.6) * tooth * (t / 0.008).min(1.0) * (-t / 0.17).exp();
    }
    let clang = strike(rng, DIE_CAST, 1.1, 0.9, 0.3);
    add(&mut out, &clang, 0, 0.35);
    overload(out, 2.0)
}

pub fn missile_lock(_: &mut Rng) -> Buf {
    let one = beep(1480.0, 0.055, 0.5);
    let two = beep(1976.0, 0.085, 0.5);
    layers(0.26, &[(0.0, 0.8, one), (0.085, 1.0, two)])
}

pub fn missile_launch(rng: &mut Rng) -> Buf {
    let pop = blast(rng, 7000.0, 500.0, 0.02, 0.04, 0.3);
    let kick = thump(150.0, 55.0, 0.03, 0.10, 0.6);
    let mut burn = white(secs(1.1), rng);
    lowpass_sweep(&mut burn, 0.8, |i| {
        let t = i as f32 / SR;
        900.0 + 5200.0 * (-t / 0.30).exp()
    });
    for (i, x) in burn.iter_mut().enumerate() {
        let t = i as f32 / SR;
        let flap = 1.0 + 0.35 * (TAU * 43.0 * t + 2.0 * (TAU * 17.0 * t).sin()).sin();
        *x *= flap * (t / 0.035).min(1.0) * (-t / 0.30).exp();
    }
    overload(
        layers(1.1, &[(0.0, 1.4, pop), (0.0, 1.2, kick), (0.01, 1.2, burn)]),
        1.9,
    )
}

pub fn mine_drop(rng: &mut Rng) -> Buf {
    let cap = strike(rng, PLASTIC, 1.3, 0.6, 0.15);
    let pop = thump(420.0, 210.0, 0.012, 0.02, 0.1);
    let rattle = crumble(rng, PLASTIC, (0.8, 1.2), 38.0, 0.11, 0.35);
    layers(
        0.4,
        &[(0.0, 0.9, pop), (0.0, 0.8, cap), (0.05, 0.6, rattle)],
    )
}

pub fn mine_arm(rng: &mut Rng) -> Buf {
    let click = strike(rng, PLASTIC, 0.8, 0.8, 0.06);
    let up = beep(1250.0, 0.06, 0.6);
    let set = beep(1870.0, 0.10, 0.6);
    layers(
        0.28,
        &[(0.0, 1.2, click), (0.04, 0.6, up), (0.12, 0.7, set)],
    )
}

pub fn mine_beep(_: &mut Rng) -> Buf {
    beep(2090.0, 0.075, 0.7)
}

/// Thick stuff through a nozzle: a sucking, bubbling throat.
pub fn glue_shot(rng: &mut Rng) -> Buf {
    let n = secs(0.42);
    let mut out = white(n, rng);
    let wobble = rng.range(14.0, 21.0);
    bandpass_sweep(&mut out, 4.0, |i| {
        let t = i as f32 / SR;
        420.0 + 900.0 * t + 260.0 * (TAU * wobble * t).sin()
    });
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= (t / 0.012).min(1.0) * (-t / 0.12).exp() * 3.0;
    }
    for k in 0..6 {
        let at = 0.02 + 0.05 * k as f32 * rng.range(0.7, 1.2);
        let hz = rng.range(260.0, 620.0);
        bubble(&mut out, at, hz, 0.8, 0.016, 0.8);
    }
    let push = thump(130.0, 70.0, 0.03, 0.05, 0.3);
    add(&mut out, &push, 0, 0.8);
    out
}

pub fn glue_splat(rng: &mut Rng) -> Buf {
    let mut out = blast(rng, 3600.0, 260.0, 0.022, 0.045, 0.5);
    for k in 0..9 {
        let at = 0.012 * k as f32 + rng.range(0.0, 0.05);
        let hz = rng.range(240.0, 900.0);
        bubble(&mut out, at, hz, -0.35, 0.014, 0.55);
    }
    let slap = thump(170.0, 60.0, 0.018, 0.045, 0.3);
    add(&mut out, &slap, 0, 1.1);
    overload(out, 1.4)
}

/// A bottle that glugs.
pub fn oil_shot(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(0.7));
    let mut t = 0.0;
    let mut hz = rng.range(210.0, 260.0);
    while t < 0.5 {
        bubble(&mut out, t, hz, 0.9, 0.030, 1.0);
        let low = rng.range(110.0, 135.0);
        bubble(&mut out, t, low, 0.3, 0.035, 0.7);
        t += rng.range(0.075, 0.12);
        hz *= rng.range(1.02, 1.10);
    }
    let spill = puff(rng, 2600.0, 0.5, 0.08, 0.16, 0.7);
    add(&mut out, &spill, 0, 0.5);
    out
}

pub fn oil_splat(rng: &mut Rng) -> Buf {
    let mut out = puff(rng, 1900.0, 0.4, 0.004, 0.09, 0.5);
    for _ in 0..14 {
        let at = rng.f32().powi(2) * 0.3;
        let hz = rng.range(500.0, 1700.0);
        bubble(&mut out, at, hz, 0.7, 0.007, 0.35);
    }
    let slap = thump(150.0, 75.0, 0.02, 0.03, 0.2);
    add(&mut out, &slap, 0, 0.7);
    out
}

pub fn oil_ignite(rng: &mut Rng) -> Buf {
    let mut woof = white(secs(1.1), rng);
    lowpass_sweep(&mut woof, 0.8, |i| {
        let t = i as f32 / SR;
        160.0 + 1900.0 * (-((t - 0.16) / 0.15).powi(2)).exp()
    });
    for (i, x) in woof.iter_mut().enumerate() {
        let t = i as f32 / SR;
        *x *= (t / 0.10).min(1.0).powi(2) * (-(t - 0.10).max(0.0) / 0.28).exp();
    }
    let push = thump(105.0, 45.0, 0.09, 0.20, 0.9);
    let bits = crackle(rng, 2300.0, 0.8, 90.0, 0.5, 1.0);
    layers(
        1.1,
        &[(0.0, 2.2, woof), (0.04, 0.9, push), (0.1, 0.8, bits)],
    )
}

/// The coil dumps: a dull boom that sags, a shimmer, and every circuit nearby crackling.
pub fn emp_pulse(rng: &mut Rng) -> Buf {
    let n = secs(1.8);
    let mut out = silence(n);
    let boom = thump(260.0, 36.0, 0.10, 0.45, 1.7);
    add(&mut out, &boom, 0, 1.6);
    let (mut a, mut b) = (0.0f32, 0.0f32);
    for (i, x) in out.iter_mut().enumerate() {
        let t = i as f32 / SR;
        // Two tones drifting apart and down: a transformer losing its mind.
        a += TAU * (90.0 + 1400.0 * (-t / 0.22).exp()) / SR;
        b += TAU * (127.0 + 2150.0 * (-t / 0.26).exp()) / SR;
        *x += 0.8 * a.sin() * b.sin() * (t / 0.004).min(1.0) * (-t / 0.35).exp();
    }
    let edge = blast(rng, 12_000.0, 700.0, 0.012, 0.03, 0.3);
    add(&mut out, &edge, 0, 1.0);
    let sparks = crackle(rng, 4700.0, 0.7, 420.0, 0.45, 1.6);
    add(&mut out, &sparks, secs(0.05), 1.0);
    overload(above(out, 28.0), 1.9)
}

pub fn emp_charge(_: &mut Rng) -> Buf {
    let n = secs(0.6);
    let mut phase = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            phase += TAU * lerp(140.0, 1100.0, t * t) / SR;
            let shape = phase.sin() + 0.5 * (2.0 * phase).sin() + 0.3 * (3.01 * phase).sin();
            shape * t.powi(2) * ((1.0 - t) / 0.04).min(1.0)
        })
        .collect()
}

/// A steel plough at full speed.
pub fn plow_slam(rng: &mut Rng) -> Buf {
    let plate = strike(rng, STEEL, 1.35, 0.8, 1.1);
    let bits = crumble(rng, DIE_CAST, (0.8, 1.6), 70.0, 0.09, 0.5);
    let body = thump(170.0, 52.0, 0.025, 0.10, 0.6);
    let edge = blast(rng, 5000.0, 400.0, 0.008, 0.018, 0.15);
    overload(
        layers(
            1.1,
            &[
                (0.0, 0.8, plate),
                (0.006, 0.5, bits),
                (0.0, 1.5, body),
                (0.0, 1.0, edge),
            ],
        ),
        1.9,
    )
}

/// The trailer drops its legs, turns its gun out and locks it.
pub fn sentry_unfold(rng: &mut Rng) -> Buf {
    let mut out = silence(secs(1.0));
    let servo_top = rng.range(560.0, 640.0);
    let mut phase = 0.0f32;
    for (i, x) in out.iter_mut().enumerate().skip(secs(0.12)).take(secs(0.55)) {
        let t = (i as f32 / SR - 0.12) / 0.55;
        let hz = servo_top * (0.6 + 0.4 * (t * std::f32::consts::PI).sin());
        phase += TAU * hz / SR;
        let ends = (t / 0.08).min(1.0) * ((1.0 - t) / 0.08).min(1.0);
        *x += 0.16 * (phase.sin() + 0.6 * (2.0 * phase).sin() + 0.4 * (3.0 * phase).sin()) * ends;
    }
    for k in 0..9 {
        let size = rng.range(0.55, 0.65);
        let tick = strike(rng, DIE_CAST, size, 0.8, 0.05);
        add(&mut out, &tick, secs(0.13 + 0.058 * k as f32), 0.45);
    }
    let foot = strike(rng, STEEL, 0.8, 0.7, 0.3);
    add(&mut out, &foot, 0, 0.9);
    let lock = strike(rng, DIE_CAST, 1.3, 0.9, 0.25);
    add(&mut out, &lock, secs(0.70), 1.1);
    let thud = thump(160.0, 80.0, 0.012, 0.04, 0.2);
    add(&mut out, &thud, secs(0.70), 0.8);
    out
}

pub fn sentry_shot(rng: &mut Rng) -> Buf {
    let pop = blast(rng, 6800.0, 1100.0, 0.004, 0.010, 0.09);
    let tick = strike(rng, DIE_CAST, 0.8, 0.8, 0.08);
    let punch = thump(290.0, 150.0, 0.007, 0.014, 0.08);
    overload(
        layers(
            0.1,
            &[(0.0, 1.4, pop), (0.002, 0.4, tick), (0.0, 0.8, punch)],
        ),
        1.6,
    )
}

/// A tyre lets go.
pub fn tire_pop(rng: &mut Rng) -> Buf {
    let bang = blast(rng, 11_000.0, 900.0, 0.005, 0.014, 0.2);
    let body = thump(240.0, 85.0, 0.015, 0.05, 0.3);
    let mut air = white(secs(0.9), rng);
    highpass(&mut air, 1800.0);
    let env = decay(air.len(), 0.20);
    apply(&mut air, &env);
    let flaps = crumble(rng, BOX, (0.5, 0.8), 28.0, 0.25, 0.8);
    overload(
        layers(
            0.95,
            &[
                (0.0, 1.8, bang),
                (0.0, 1.2, body),
                (0.01, 0.35, air),
                (0.05, 0.4, flaps),
            ],
        ),
        1.7,
    )
}
