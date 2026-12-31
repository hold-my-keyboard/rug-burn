use super::*;
use crate::dsp::{loudness, peak, rms, secs};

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
        patch.build(&Controls::Engine(controls), &Records::of_tones(), 3),
        seconds,
    );
    mid[secs(0.3)..].to_vec()
}

#[test]
fn every_instrument_plays_its_recording_and_nothing_else() {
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
    let (records, nothing) = (Records::of_tones(), Records::default());
    for (patch, controls) in patches {
        let silence = play(patch.build(&controls, &nothing, 11), 0.1);
        assert!(
            silence.iter().all(|x| *x == 0.0),
            "{patch:?} makes something up"
        );
        let out = play(patch.build(&controls, &records, 11), 0.8);
        assert!(out.iter().all(|x| x.is_finite()), "{patch:?}");
        assert!(peak(&out) < 12.0, "{patch:?} peaks at {}", peak(&out));
        // Hits always push the same way; the mixer takes out what is left below 24 Hz.
        let mean = out.iter().sum::<f32>() / out.len() as f32;
        assert!(mean.abs() < 0.12, "{patch:?} has an offset of {mean}");
    }
}

#[test]
fn every_engine_gets_louder_with_the_revs_and_with_the_load() {
    for id in EngineId::ALL {
        let at = |rpm, load| {
            let c = EngineControls {
                rpm,
                load,
                ..Default::default()
            };
            loudness::steady(&engine(id, c, 1.0))
        };
        let (idle, coasting, pulling) = (at(0.0, 0.0), at(0.8, 0.0), at(0.8, 1.0));
        assert!(
            coasting > idle + 1.0,
            "{id:?}: idle {idle}, coasting {coasting}"
        );
        assert!(
            pulling > coasting + 3.0,
            "{id:?}: coasting {coasting}, pulling {pulling}"
        );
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
    let mut instrument = patch.build(&Controls::Engine(running), &Records::of_tones(), 3);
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
fn a_slide_is_louder_than_rolling_and_louder_on_wood_than_on_carpet() {
    let slide = |floor, slip| {
        let c = GroundControls {
            speed: 55.0,
            slip,
            floor,
            ..Default::default()
        };
        let patch = Patch::Ground(Tyre::Slick);
        play(
            patch.build(&Controls::Ground(c), &Records::of_tones(), 2),
            1.0,
        )[secs(0.3)..]
            .to_vec()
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

#[test]
fn an_engine_climbs_without_holes() {
    let rest = Controls::Engine(EngineControls::default());
    let mut motor = Patch::Engine(EngineId::MuscleV8).build(&rest, &Records::of_tones(), 5);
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
fn recorded_tracks_follow_the_speed_and_the_floor() {
    let records = Records::of_tones();
    let on = |floor, speed| {
        let c = GroundControls {
            speed,
            floor,
            ..Default::default()
        };
        let tracks = Patch::Ground(Tyre::Treads).build(&Controls::Ground(c), &records, 2);
        loudness::steady(&play(tracks, 1.2)[secs(0.4)..])
    };
    let (creep, fast) = (on(Floor::Hardwood, 5.0), on(Floor::Hardwood, 38.0));
    let rug = on(Floor::Carpet, 38.0);
    assert!(fast > creep + 9.0, "creeping {creep} dB, fast {fast} dB");
    assert!(fast > rug + 5.0, "wood {fast} dB, rug {rug} dB");
}
