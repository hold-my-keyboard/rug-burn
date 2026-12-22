use super::*;
use crate::dsp::buf::{peak, rms};
use crate::dsp::{SR, loudness, secs};
use crate::mix::Sample;
use std::sync::Arc;

fn play(mut instrument: Box<dyn Instrument>, seconds: f32) -> Vec<f32> {
    let mut mid = vec![0.0; secs(seconds)];
    let mut side = [0.0; 64];
    for chunk in mid.chunks_mut(64) {
        let n = chunk.len();
        instrument.render(chunk, &mut side[..n]);
    }
    mid
}

fn engine(id: EngineId, controls: EngineControls, seconds: f32) -> Vec<f32> {
    let patch = Patch::Engine(id);
    let mid = play(
        patch.build(&Controls::Engine(controls), &Kit::bare(), 3),
        seconds,
    );
    mid[secs(0.3)..].to_vec()
}

/// Energy of `buf` at one frequency.
fn power(buf: &[f32], hz: f32) -> f32 {
    let (mut re, mut im) = (0.0f64, 0.0f64);
    for (i, x) in buf.iter().enumerate() {
        let phase = std::f64::consts::TAU * f64::from(hz) * i as f64 / f64::from(SR);
        re += f64::from(*x) * phase.cos();
        im += f64::from(*x) * phase.sin();
    }
    ((re * re + im * im) / (buf.len() as f64).powi(2)) as f32
}

#[test]
fn every_instrument_plays_without_blowing_up() {
    let mut patches: Vec<(Patch, Controls)> = Vec::new();
    for id in EngineId::ALL {
        for (rpm, load, spark) in [
            (0.0, 0.0, 1.0),
            (0.5, 1.0, 1.0),
            (1.0, 0.0, 1.0),
            (0.7, 0.5, 0.0),
        ] {
            let c = EngineControls {
                rpm,
                load,
                spark,
                boost: load,
                damage: rpm,
                speed: rpm * 90.0,
                ..Default::default()
            };
            patches.push((Patch::Engine(id), Controls::Engine(c)));
        }
    }
    for tyre in [Tyre::Slick, Tyre::Knobby, Tyre::Rollers, Tyre::Treads] {
        for floor in Floor::ALL {
            let c = GroundControls {
                speed: 60.0,
                slip: 0.8,
                floor,
                flat: 0.25,
                turn: 30.0,
                ..Default::default()
            };
            patches.push((Patch::Ground(tyre), Controls::Ground(c)));
        }
    }
    for id in TextureId::ALL {
        let c = TextureControls {
            intensity: 1.0,
            pitch: 1.3,
        };
        patches.push((Patch::Texture(id), Controls::Texture(c)));
    }
    for (patch, controls) in patches {
        let out = play(patch.build(&controls, &Kit::bare(), 11), 0.8);
        assert!(out.iter().all(|x| x.is_finite()), "{patch:?}");
        assert!(peak(&out) < 12.0, "{patch:?} peaks at {}", peak(&out));
        // Hits always push the same way; the mixer takes out what is left below 24 Hz.
        let mean = out.iter().sum::<f32>() / out.len() as f32;
        assert!(mean.abs() < 0.12, "{patch:?} has an offset of {mean}");
    }
}

#[test]
fn a_straight_six_sounds_its_firing_note_and_a_v8_also_the_notes_between() {
    // 2300 rpm redline, six cylinders: 115 puffs a second.
    let c = EngineControls {
        rpm: 1.0,
        load: 1.0,
        ..Default::default()
    };
    let six = engine(EngineId::HaulerSix, c, 2.3);
    assert!(power(&six, 115.0) > 3.0 * power(&six, 100.0));
    // The V8's banks fire unevenly: strong half orders below the firing note (5900 rpm: 393 Hz).
    let eight = engine(EngineId::MuscleV8, c, 2.3);
    let order = 5900.0 / 120.0;
    let burble: f32 = [2.0, 3.0, 5.0, 6.0]
        .map(|k| power(&eight, k * order))
        .iter()
        .sum();
    let between: f32 = [2.5, 3.5, 5.5, 6.5]
        .map(|k| power(&eight, k * order))
        .iter()
        .sum();
    assert!(burble > 2.0 * between, "{burble} against {between}");
}

#[test]
fn revving_up_makes_every_wheeled_engine_brighter() {
    for id in EngineId::ALL {
        let at = |rpm| {
            let c = EngineControls {
                rpm,
                load: 0.8,
                ..Default::default()
            };
            loudness::brightness(&engine(id, c, 0.8))
        };
        assert!(
            at(0.95) > 1.1 * at(0.25),
            "{id:?}: {} {}",
            at(0.25),
            at(0.95)
        );
    }
}

#[test]
fn levels_bring_engines_to_the_same_curve() {
    for id in [
        EngineId::RcBrushless,
        EngineId::MuscleV8,
        EngineId::TankTwelve,
    ] {
        let kit = Kit {
            levels: Levels::from_grids(
                EngineId::ALL
                    .map(|e| {
                        if e == id {
                            Levels::tune(e)
                        } else {
                            LevelGrid::FLAT
                        }
                    })
                    .to_vec(),
            ),
            ..Kit::bare()
        };
        let c = EngineControls {
            rpm: 0.75,
            load: 0.7,
            speed: 45.0,
            ..Default::default()
        };
        let out = play(Patch::Engine(id).build(&Controls::Engine(c), &kit, 5), 1.5);
        let level = loudness::steady(&out[secs(0.5)..]) - id.trim();
        // -31 + 7 * 0.75^0.8 + 5.5 * 0.7
        assert!((level + 21.6).abs() < 2.0, "{id:?} at {level}");
    }
}

#[test]
fn an_engine_without_spark_dies_away() {
    let patch = Patch::Engine(EngineId::MuscleV8);
    let running = EngineControls {
        rpm: 0.4,
        load: 0.6,
        ..Default::default()
    };
    let mut instrument = patch.build(&Controls::Engine(running), &Kit::bare(), 3);
    let mut out = vec![0.0; secs(2.0)];
    let mut side = [0.0; 64];
    for (i, chunk) in out.chunks_mut(64).enumerate() {
        if i == secs(0.5) / 64 {
            instrument.control(&Controls::Engine(EngineControls {
                spark: 0.0,
                load: 0.0,
                ..running
            }));
        }
        let n = chunk.len();
        instrument.render(chunk, &mut side[..n]);
    }
    let before = rms(&out[secs(0.2)..secs(0.5)]);
    let after = rms(&out[secs(1.7)..]);
    assert!(after < 0.05 * before, "{after} against {before}");
}

#[test]
fn sliding_on_wood_squeals_and_on_carpet_only_rustles() {
    let slide = |floor, slip| {
        let c = GroundControls {
            speed: 55.0,
            slip,
            floor,
            ..Default::default()
        };
        let patch = Patch::Ground(Tyre::Slick);
        play(patch.build(&Controls::Ground(c), &Kit::bare(), 2), 1.0)[secs(0.3)..].to_vec()
    };
    let wood = loudness::steady(&slide(Floor::Hardwood, 1.0));
    let rolling = loudness::steady(&slide(Floor::Hardwood, 0.0));
    let rug = loudness::steady(&slide(Floor::Carpet, 1.0));
    assert!(
        wood > rolling + 6.0,
        "sliding {wood} dB, rolling {rolling} dB"
    );
    assert!(wood > rug + 2.0, "wood {wood} dB, rug {rug} dB");
}

/// A second of a tone with a few harmonics, at 0 dB like every loop from the library.
fn hum(hz: f32) -> Record {
    let buf: Vec<f32> = (0..48_000)
        .map(|i| {
            let phase = std::f32::consts::TAU * hz * i as f32 / SR;
            0.3 * (phase.sin() + 0.5 * (2.0 * phase).sin() + 0.25 * (3.0 * phase).sin())
        })
        .collect();
    let sample = Sample::pack(&buf, false, SR).at_loudness(loudness::steady(&buf));
    Record {
        sample: Arc::new(sample),
        hz: Some(hz),
    }
}

fn recorded_v8() -> Kit {
    let mut kit = Kit::bare();
    for (speed, hz) in [
        ("idle", 50.0),
        ("low", 90.0),
        ("mid", 160.0),
        ("high", 280.0),
    ] {
        kit.records
            .add(&format!("engine/brickhouse/{speed}"), hum(hz));
    }
    kit
}

#[test]
fn a_recorded_engine_plays_the_pitch_between_its_loops() {
    let kit = recorded_v8();
    let c = EngineControls {
        rpm: 0.5,
        load: 0.6,
        ..Default::default()
    };
    let mut motor = Patch::Engine(EngineId::MuscleV8).build(&Controls::Engine(c), &kit, 5);
    let (mut mid, mut side) = (vec![0.0; secs(2.0)], vec![0.0; secs(2.0)]);
    motor.render(&mut mid, &mut side);
    // Idle 50 Hz, top 280 x 1.18 Hz: half way is 190 Hz, give or take the hunting of the motor.
    let near = |hz: f32| {
        (-6..=6)
            .map(|k| power(&mid[secs(0.5)..], hz * (1.0 + 0.002 * k as f32)))
            .fold(0.0, f32::max)
    };
    assert!(near(190.2) > 8.0 * near(160.0).max(near(280.0)).max(near(225.0)));
}

#[test]
fn a_recorded_engine_climbs_without_holes() {
    let kit = recorded_v8();
    let mut motor =
        Patch::Engine(EngineId::MuscleV8).build(&Controls::Engine(Default::default()), &kit, 5);
    let mut mid = Vec::new();
    for frame in 0..180 {
        motor.control(&Controls::Engine(EngineControls {
            rpm: frame as f32 / 179.0,
            load: 1.0,
            ..Default::default()
        }));
        let (mut m, mut s) = ([0.0; 800], [0.0; 800]);
        motor.render(&mut m, &mut s);
        mid.extend(m);
    }
    let levels: Vec<f32> = mid[secs(0.3)..]
        .chunks(secs(0.1))
        .map(loudness::steady)
        .collect();
    for pair in levels.windows(2) {
        assert!((pair[1] - pair[0]).abs() < 3.5, "{levels:?}");
    }
    assert!(levels[levels.len() - 1] > levels[0] + 3.0);
}

#[test]
fn a_recorded_floor_replaces_the_synthetic_one_and_only_there() {
    let mut kit = Kit::bare();
    kit.records.add("roll/metal", hum(700.0));
    let on = |floor| {
        let c = GroundControls {
            speed: 60.0,
            floor,
            ..Default::default()
        };
        play(
            Patch::Ground(Tyre::Slick).build(&Controls::Ground(c), &kit, 2),
            1.0,
        )
    };
    // The hum of the recording is pure, the synthetic floor is noise: compare the strongest tone
    // around it with everything.
    let purity = |buf: &[f32]| {
        let buf = &buf[secs(0.3)..];
        let tone = (0..160)
            .map(|k| power(buf, 640.0 + 2.0 * k as f32))
            .fold(0.0, f32::max);
        tone / rms(buf).powi(2)
    };
    let (metal, wood) = (purity(&on(Floor::Metal)), purity(&on(Floor::Hardwood)));
    assert!(metal > 10.0 * wood, "{metal} and {wood}");
}

#[test]
fn recorded_tracks_follow_the_speed_and_the_floor() {
    let mut kit = Kit::bare();
    kit.records.add("track/clatter", hum(900.0));
    kit.records.add("track/clatter_fast", hum(1200.0));
    let on = |floor, speed| {
        let c = GroundControls {
            speed,
            floor,
            ..Default::default()
        };
        let tracks = Patch::Ground(Tyre::Treads).build(&Controls::Ground(c), &kit, 2);
        loudness::steady(&play(tracks, 1.2)[secs(0.4)..])
    };
    let (creep, fast) = (on(Floor::Hardwood, 5.0), on(Floor::Hardwood, 38.0));
    let rug = on(Floor::Carpet, 38.0);
    assert!(fast > creep + 9.0, "creeping {creep} dB, fast {fast} dB");
    assert!(fast > rug + 5.0, "wood {fast} dB, rug {rug} dB");
}

#[test]
fn a_wind_up_motor_ticks_faster_when_it_runs_faster() {
    let ticks = |rpm: f32| {
        let buf = engine(
            EngineId::Clockwork,
            EngineControls {
                rpm,
                load: 0.5,
                ..Default::default()
            },
            1.5,
        );
        let top = peak(&buf);
        let mut count = 0;
        let mut quiet = 0;
        for x in &buf {
            quiet += 1;
            if x.abs() > 0.45 * top && quiet > secs(0.012) {
                count += 1;
                quiet = 0;
            }
        }
        count
    };
    let (slow, fast) = (ticks(0.05), ticks(0.4));
    assert!(fast > 2 * slow && slow > 3, "{slow} and {fast}");
}
