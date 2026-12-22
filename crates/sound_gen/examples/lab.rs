//! Renders the sounds of the game into WAV files and prints what can be measured about them.
//!
//! ```text
//! cargo run -p sound_gen --example lab -- engines [name]   rpm sweeps as in the game, one file per engine
//! cargo run -p sound_gen --example lab -- synth [name]     the same without the recordings
//! cargo run -p sound_gen --example lab -- drive FILE [name]  the drive of a match: revs, load and slip 60 times a second
//! cargo run -p sound_gen --example lab -- floors           rolling and sliding on every floor
//! cargo run -p sound_gen --example lab -- textures         every continuous sound
//! cargo run -p sound_gen --example lab -- bank [name]      every short sound, one file per group
//! cargo run -p sound_gen --example lab -- cost             processor time per instrument
//! ```
//!
//! Files go to `captures/lab/`. Pictures: `ffmpeg -i x.wav -lavfi showspectrumpic=s=1600x700 x.png`.

use rayon::prelude::*;
use sound_files::{Library, Sound};
use sound_gen::bank::Sfx;
use sound_gen::dsp::buf::{peak, rms};
use sound_gen::dsp::{SR, inverse_lerp, lerp, loudness, secs, smoothstep, to_db};
use sound_gen::live::*;
use sound_gen::mix::Sample;
use sound_gen::wav::Wav;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

/// Samples between two changes of the knobs: one frame of the game.
const FRAME: usize = 800;

fn save(name: &str, mid: &[f32], side: &[f32], gain: f32) {
    let path = PathBuf::from("captures/lab").join(format!("{name}.wav"));
    let frames: Vec<[f32; 2]> = mid
        .iter()
        .zip(side.iter().chain(std::iter::repeat(&0.0)))
        .map(|(m, s)| [(m + s) * gain, (m - s) * gain])
        .collect();
    let written = Wav::create(&path, SR as u32).and_then(|mut wav| wav.write(&frames));
    if let Err(error) = written {
        eprintln!("{}: {error}", path.display());
    }
}

/// Plays an instrument while `knobs` says what it should do at a time.
fn perform(
    patch: Patch,
    kit: &Kit,
    seconds: f32,
    knobs: impl Fn(f32) -> Controls,
) -> (Vec<f32>, Vec<f32>) {
    let mut instrument = patch.build(&knobs(0.0), kit, 7);
    let mut mid = vec![0.0; secs(seconds)];
    let mut side = vec![0.0; secs(seconds)];
    for (i, (m, s)) in mid
        .chunks_mut(FRAME)
        .zip(side.chunks_mut(FRAME))
        .enumerate()
    {
        instrument.control(&knobs((i * FRAME) as f32 / SR));
        for (m, s) in m.chunks_mut(64).zip(s.chunks_mut(64)) {
            instrument.render(m, s);
        }
    }
    (mid, side)
}

/// Sixteen seconds of driving: idle, two blips, a pull through the revs, lifting off, cruising,
/// boost, damage, and the electronics going out.
fn drive(t: f32) -> EngineControls {
    let ramp = |a: f32, b: f32| smoothstep(a, b, t);
    let blip = |at: f32| ramp(at, at + 0.12) * (1.0 - ramp(at + 0.2, at + 0.7));
    let mut c = EngineControls {
        rpm: 0.55 * blip(1.5) + 0.7 * blip(2.4),
        load: 0.8 * (blip(1.5) + blip(2.4)).min(1.0),
        ..Default::default()
    };
    if t > 3.5 {
        let pull = ((t - 3.5) / 4.0).min(1.0);
        c.rpm = pull.powf(0.8) * (1.0 - ramp(7.7, 10.0) * 0.6);
        c.load = 1.0 - ramp(7.6, 7.75);
        c.speed = 70.0 * pull * (1.0 - 0.5 * ramp(7.7, 10.0));
    }
    if t > 10.0 {
        c.rpm = 0.45 + 0.25 * ramp(11.5, 12.5);
        c.load = 0.4 + 0.6 * ramp(11.4, 11.6);
        c.boost = ramp(11.5, 11.6) * (1.0 - ramp(12.8, 12.9));
        c.damage = ramp(13.0, 13.2);
        c.heat = ramp(13.0, 14.0);
        c.speed = 45.0;
    }
    if t > 14.6 {
        c.spark = 0.0;
        c.load = 0.0;
    }
    c
}

/// The same lap as in the listening tests: idle, a blip, three gears with a lift at the end, back on the
/// throttle, two seconds at a steady speed, and down to idle again.
fn lap(t: f32) -> EngineControls {
    const KEYS: [(f32, f32, f32); 26] = [
        (0.0, 0.02, 0.0),
        (1.2, 0.02, 0.0),
        (1.22, 0.03, 1.0),
        (1.42, 0.36, 1.0),
        (1.45, 0.36, 0.0),
        (1.95, 0.05, 0.0),
        (2.3, 0.04, 0.0),
        (2.32, 0.05, 1.0),
        (3.0, 0.55, 1.0),
        (3.9, 1.0, 1.0),
        (3.92, 1.0, 0.0),
        (4.02, 0.55, 0.0),
        (4.04, 0.55, 1.0),
        (6.0, 1.0, 1.0),
        (6.02, 1.0, 0.0),
        (6.12, 0.62, 0.0),
        (6.14, 0.62, 1.0),
        (8.5, 0.97, 1.0),
        (8.52, 0.97, 0.0),
        (10.3, 0.33, 0.0),
        (10.32, 0.33, 1.0),
        (11.5, 0.74, 1.0),
        (12.2, 0.76, 0.8),
        (14.0, 0.75, 0.8),
        (14.02, 0.75, 0.0),
        (15.4, 0.05, 0.0),
    ];
    let i = KEYS.iter().rposition(|k| k.0 <= t).unwrap_or(0);
    let (a, b) = (KEYS[i], KEYS[(i + 1).min(KEYS.len() - 1)]);
    let f = inverse_lerp(a.0, b.0, t);
    EngineControls {
        rpm: lerp(a.1, b.1, f),
        load: lerp(a.2, b.2, f),
        speed: 60.0 * lerp(a.1, b.1, f),
        ..Default::default()
    }
}

/// The recorded loops, at the loudness the game plays them.
fn recorded() -> Records {
    let mut records = Records::default();
    let files = Library::open("assets").unwrap_or_default();
    let lasts = |s: &&Sound| s.looped || s.name == "engine/pops" || !s.takes[0].notes.is_empty();
    for sound in files.iter().filter(lasts) {
        for take in &sound.takes {
            let Ok(wave) = files.decode(take) else {
                continue;
            };
            let loud = if sound.looped {
                loudness::steady(&wave.mono())
            } else {
                loudness::loudest(&wave.mono(), loudness::FAST)
            };
            let sample = Sample::pack(&wave.samples, wave.channels == 2, wave.rate as f32);
            let sample = Arc::new(sample.at_loudness(loud));
            if !take.notes.is_empty() {
                records.add_climb(&sound.name, sample, &take.notes);
                continue;
            }
            records.add(
                &sound.name,
                Record {
                    sample,
                    hz: take.hz,
                },
            );
        }
    }
    records
}

/// What the game builds its instruments from, except that the engines are not balanced.
fn kit() -> Kit {
    Kit {
        records: recorded(),
        ..Kit::bare()
    }
}

fn engines(only: Option<&str>, records: Records) {
    let started = Instant::now();
    let grids: Vec<LevelGrid> = EngineId::ALL
        .par_iter()
        .map(|id| Levels::tune(*id))
        .collect();
    println!(
        "levels of all engines measured in {:.1} s",
        started.elapsed().as_secs_f32()
    );
    let kit = Kit {
        levels: Levels::from_grids(grids),
        records,
    };
    println!(
        "{:<12} {:>7} {:>7} {:>7} {:>7}   {:>6} {:>6} {:>6}  {:>6}",
        "engine", "idle", "pull", "coast", "crest", "Hz id", "Hz mid", "Hz top", "jump"
    );
    EngineId::ALL.par_iter().for_each(|id| {
        let name = format!("{id:?}").to_lowercase();
        if only.is_some_and(|o| !name.contains(o)) {
            return;
        }
        let (mid, side) = perform(Patch::Engine(*id), &kit, 16.0, |t| {
            Controls::Engine(drive(t))
        });
        let part = |a: f32, b: f32| &mid[secs(a)..secs(b)];
        let pull = part(6.0, 7.5);
        println!(
            "{name:<12} {:>7.1} {:>7.1} {:>7.1} {:>7.1}   {:>6.0} {:>6.0} {:>6.0}  {:>6.2}",
            loudness::steady(part(0.4, 1.4)),
            loudness::steady(pull),
            loudness::steady(part(8.5, 9.8)),
            to_db(peak(pull) / rms(pull)),
            loudness::brightness(part(0.4, 1.4)),
            loudness::brightness(part(5.0, 5.5)),
            loudness::brightness(part(7.0, 7.5)),
            jump(&mid),
        );
        save(&format!("engine_{name}"), &mid, &side, 4.0);
        let (mid, side) = perform(Patch::Engine(*id), &kit, 16.4, |t| Controls::Engine(lap(t)));
        save(&format!("lap_{name}"), &mid, &side, 4.0);
    });
}

/// Every engine and three floors on the drive in a file: revs (0..1), load and slip on every line, 60 lines a
/// second. `RUST_LOG=rug_burn::audio=trace` makes the game write them ("own motor").
fn driven(file: &str, only: Option<&str>) {
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let keys: Vec<[f32; 3]> = text
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace().filter_map(|w| w.parse().ok());
            Some([words.next()?, words.next()?, words.next()?])
        })
        .collect();
    let Some(last) = keys.last().copied() else {
        return eprintln!("{file}: no drive in it");
    };
    let at = |t: f32| *keys.get((t * 60.0).round() as usize).unwrap_or(&last);
    let seconds = keys.len() as f32 / 60.0;
    let grids: Vec<LevelGrid> = EngineId::ALL
        .par_iter()
        .map(|id| Levels::tune(*id))
        .collect();
    let kit = Kit {
        levels: Levels::from_grids(grids),
        records: recorded(),
    };
    let wanted = |name: &str| only.is_none_or(|o| name.contains(o));
    EngineId::ALL.par_iter().for_each(|id| {
        let name = format!("{id:?}").to_lowercase();
        if wanted(&name) {
            let (mid, side) = perform(Patch::Engine(*id), &kit, seconds, |t| {
                let [rev, load, _] = at(t);
                let rpm = 0.18 + 0.82 * rev;
                Controls::Engine(EngineControls {
                    rpm,
                    load,
                    speed: 60.0 * rev,
                    ..Default::default()
                })
            });
            save(&format!("drive_{name}"), &mid, &side, 4.0);
        }
    });
    for floor in [Floor::Hardwood, Floor::Carpet, Floor::PlasticTrack] {
        let name = format!("tyres_{floor:?}").to_lowercase();
        if wanted(&name) {
            let (mid, side) = perform(Patch::Ground(Tyre::Slick), &kit, seconds, |t| {
                let [rev, _, slip] = at(t);
                Controls::Ground(GroundControls {
                    speed: 12.0 + 50.0 * rev,
                    slip,
                    floor,
                    ..Default::default()
                })
            });
            save(&format!("drive_{name}"), &mid, &side, 4.0);
        }
    }
}

/// The largest step between two samples compared with how large steps usually are: clicks stand out.
fn jump(buf: &[f32]) -> f32 {
    let mut worst = 0.0f32;
    for part in buf.windows(4800).step_by(2400) {
        let bend = |w: &[f32]| (w[0] - 2.0 * w[1] + w[2]).abs();
        let mean = part.windows(3).map(bend).sum::<f32>() / part.len() as f32;
        let most = part.windows(3).map(bend).fold(0.0, f32::max);
        if mean > 1e-6 {
            worst = worst.max(most / mean / 100.0);
        }
    }
    worst
}

fn floors() {
    let kit = kit();
    println!(
        "{:<14} {:<8} {:>7} {:>7} {:>7}   {:>6} {:>6}",
        "floor", "tyre", "slow", "fast", "slide", "Hz", "Hz sl"
    );
    for tyre in [Tyre::Slick, Tyre::Knobby, Tyre::Rollers, Tyre::Treads] {
        let mut all = Vec::new();
        let mut sides = Vec::new();
        for floor in Floor::ALL {
            let knobs = |t: f32| {
                Controls::Ground(GroundControls {
                    speed: lerp(4.0, 70.0, smoothstep(0.2, 2.2, t)),
                    slip: smoothstep(3.0, 3.2, t) * (1.0 - smoothstep(4.2, 4.5, t)),
                    press: if (4.8..5.1).contains(&t) { 0.0 } else { 1.0 },
                    floor,
                    turn: 40.0 * smoothstep(3.0, 3.2, t) * (1.0 - smoothstep(4.2, 4.5, t)),
                    ..Default::default()
                })
            };
            let (mid, side) = perform(Patch::Ground(tyre), &kit, 5.6, knobs);
            let part = |a: f32, b: f32| &mid[secs(a)..secs(b)];
            println!(
                "{:<14} {:<8} {:>7.1} {:>7.1} {:>7.1}   {:>6.0} {:>6.0}",
                format!("{floor:?}"),
                format!("{tyre:?}"),
                loudness::steady(part(0.6, 1.0)),
                loudness::steady(part(2.3, 3.0)),
                loudness::steady(part(3.3, 4.2)),
                loudness::brightness(part(2.3, 3.0)),
                loudness::brightness(part(3.3, 4.2)),
            );
            all.extend(mid);
            sides.extend(side);
        }
        save(
            &format!("floors_{tyre:?}").to_lowercase(),
            &all,
            &sides,
            3.0,
        );
    }
}

fn textures() {
    let kit = kit();
    println!(
        "{:<14} {:>7} {:>7} {:>7}   {:>6}",
        "texture", "full", "half", "crest", "Hz"
    );
    let mut all = Vec::new();
    let mut sides = Vec::new();
    for id in TextureId::ALL {
        let knobs = |t: f32| {
            Controls::Texture(TextureControls {
                intensity: smoothstep(0.0, 0.8, t) * (1.0 - 0.5 * smoothstep(2.0, 2.2, t)),
                pitch: 1.0 + 0.5 * smoothstep(3.0, 3.8, t),
            })
        };
        let (mid, side) = perform(Patch::Texture(id), &kit, 4.0, knobs);
        let full = &mid[secs(1.0)..secs(2.0)];
        println!(
            "{:<14} {:>7.1} {:>7.1} {:>7.1}   {:>6.0}",
            format!("{id:?}"),
            loudness::steady(full),
            loudness::steady(&mid[secs(2.3)..secs(3.0)]),
            to_db(peak(full) / rms(full)),
            loudness::brightness(full),
        );
        all.extend(mid);
        sides.extend(side);
    }
    save("textures", &all, &sides, 2.0);
}

fn bank(only: Option<&str>) {
    println!(
        "{:<26} {:>6} {:>7} {:>7} {:>7} {:>7}",
        "sound", "ms", "rise ms", "crest", "Hz", "takes"
    );
    let mut files: Vec<(String, Vec<f32>)> = Vec::new();
    for sfx in Sfx::ALL {
        let card = sfx.card();
        if only.is_some_and(|o| !card.name.contains(o)) {
            continue;
        }
        let group = card.name.split('/').next().unwrap_or("other").to_owned();
        for take in 0..card.takes {
            let buf = sfx.synthesise(take);
            let top = peak(&buf);
            let rise = buf.iter().position(|x| x.abs() > 0.5 * top).unwrap_or(0);
            if take == 0 {
                println!(
                    "{:<26} {:>6.0} {:>7.1} {:>7.1} {:>7.0} {:>7}",
                    card.name,
                    1000.0 * buf.len() as f32 / SR,
                    1000.0 * rise as f32 / SR,
                    to_db(top / rms(&buf)),
                    loudness::brightness(&buf),
                    card.takes,
                );
            }
            let gain = 10f32.powf((-18.0 - loudness::loudest(&buf, loudness::FAST)) / 20.0);
            if files.last().is_none_or(|(name, _)| *name != group) {
                files.push((group.clone(), Vec::new()));
            }
            if let Some((_, out)) = files.last_mut() {
                out.extend(buf.iter().map(|x| x * gain));
                out.extend(std::iter::repeat_n(0.0, secs(0.25)));
            }
        }
    }
    for (name, buf) in files {
        save(&format!("bank_{name}"), &buf, &[], 1.0);
    }
}

fn cost() {
    let kit = kit();
    let mut rows: Vec<(String, f32)> = Vec::new();
    let mut time = |name: String, patch: Patch, controls: Controls| {
        let seconds = 10.0;
        let started = Instant::now();
        let (mid, _) = perform(patch, &kit, seconds, |_| controls);
        std::hint::black_box(mid);
        rows.push((name, 100.0 * started.elapsed().as_secs_f32() / seconds));
    };
    for id in EngineId::ALL {
        let c = EngineControls {
            rpm: 0.7,
            load: 1.0,
            boost: 1.0,
            speed: 60.0,
            ..Default::default()
        };
        time(format!("{id:?}"), Patch::Engine(id), Controls::Engine(c));
    }
    for tyre in [Tyre::Slick, Tyre::Knobby, Tyre::Treads] {
        let c = GroundControls {
            speed: 60.0,
            slip: 0.8,
            turn: 30.0,
            ..Default::default()
        };
        time(
            format!("{tyre:?}"),
            Patch::Ground(tyre),
            Controls::Ground(c),
        );
    }
    for id in TextureId::ALL {
        let c = TextureControls {
            intensity: 1.0,
            pitch: 1.0,
        };
        time(format!("{id:?}"), Patch::Texture(id), Controls::Texture(c));
    }
    println!("share of one core in real time");
    for (name, share) in rows {
        println!("{name:<14} {share:>6.2} %");
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = args.get(1).map(String::as_str);
    match args.first().map(String::as_str) {
        Some("engines") => engines(name, recorded()),
        Some("synth") => engines(name, Records::default()),
        Some("drive") => driven(
            name.unwrap_or("captures/lab/drive.txt"),
            args.get(2).map(String::as_str),
        ),
        Some("floors") => floors(),
        Some("textures") => textures(),
        Some("bank") => bank(name),
        Some("cost") => cost(),
        _ => println!("say what to render: engines, synth, floors, textures, bank or cost"),
    }
}
