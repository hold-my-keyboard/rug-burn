//! Holds a file against its entry in the manifest.

use crate::{Group, Library, SAMPLE_RATE, Sound, Take, Wave};

/// No recording may come closer to full scale than this, measured on the samples (−1 dB is 0.89; the space above
/// is for what the codec adds).
const PEAK_LIMIT: f32 = 0.92;
/// How much louder than the last beat of its run-up a band may drop in, dB.
const DROP: f32 = 12.0;

/// What is wrong with a take: empty when it can be played as the manifest says.
pub fn problems(library: &Library, sound: &Sound, take: &Take) -> Vec<String> {
    let wave = match library.decode(take) {
        Ok(wave) => wave,
        Err(error) => return vec![error],
    };
    let mut problems = shape(sound, take, &wave);
    let mono = wave.mono();
    let peak = wave.samples.iter().fold(0.0f32, |m, x| m.max(x.abs()));
    if peak > PEAK_LIMIT {
        problems.push(format!("peak {peak:.3}"));
    }
    if peak < 0.02 {
        problems.push(format!("almost silent, peak {peak:.3}"));
    }
    let offset = mono.iter().sum::<f32>() / mono.len().max(1) as f32;
    if offset.abs() > 0.004 {
        problems.push(format!("leans to one side by {offset:.4}"));
    }
    if sound.looped {
        problems.extend(seam(&mono, sound.group == Group::Music));
    } else {
        let end = rms(&mono[mono.len().saturating_sub(48)..]);
        if end > 0.01 {
            problems.push(format!("cut off at the end, {end:.4}"));
        }
    }
    if !take.notes.is_empty() {
        problems.extend(curve(take));
    }
    if sound.looped && sound.group == Group::Music {
        let beats = 240.0 * take.bars as f32 / take.seconds.max(0.1);
        if !(70.0..220.0).contains(&beats) {
            problems.push(format!("{} bars make {beats:.0} beats a minute", take.bars));
        }
    }
    problems
}

/// The curve of notes must run through the whole recording and stay where motors are.
fn curve(take: &Take) -> Option<String> {
    let times = || take.notes.iter().map(|(second, _)| *second);
    let ordered = times().zip(times().skip(1)).all(|(a, b)| a < b);
    let inside = times().all(|t| (-0.01..=take.seconds + 0.01).contains(&t));
    let hearable = take.notes.iter().all(|(_, hz)| (10.0..2000.0).contains(hz));
    (!ordered || !inside || !hearable).then(|| format!("notes {:?}", take.notes))
}

fn shape(sound: &Sound, take: &Take, wave: &Wave) -> Vec<String> {
    let mut problems = Vec::new();
    if wave.rate != SAMPLE_RATE {
        problems.push(format!("{} Hz", wave.rate));
    }
    if wave.frames() != take.frames as usize {
        problems.push(format!("{} frames, not {}", wave.frames(), take.frames));
    }
    if (take.frames as f32 / SAMPLE_RATE as f32 - take.seconds).abs() > 0.01 {
        problems.push(format!("{} s for {} frames", take.seconds, take.frames));
    }
    let wide = matches!(sound.group, Group::Place | Group::Music | Group::Voice);
    if wave.channels != take.channels as usize
        || !(wave.channels == 1 || wide && wave.channels == 2)
    {
        problems.push(format!("{} channels", wave.channels));
    }
    problems
}

/// The bend of the wave from the last samples to the first must not be sharper than bends inside the loop, and
/// the level must not jump there. Only a `song` may stop dead before it begins again, or drop in out of the thin end of a
/// run-up. A song that gets thinner at that point is as wrong as any other loop.
fn seam(wave: &[f32], song: bool) -> Vec<String> {
    let n = wave.len();
    if n < SAMPLE_RATE as usize / 2 {
        return vec![format!("a loop of only {n} frames")];
    }
    let bend = |a: f32, b: f32, c: f32| (c - 2.0 * b + a).abs();
    let across = bend(wave[n - 2], wave[n - 1], wave[0]).max(bend(wave[n - 1], wave[0], wave[1]));
    let mut inside: Vec<f32> = wave.windows(3).map(|w| bend(w[0], w[1], w[2])).collect();
    let rank = inside.len() * 999 / 1000;
    let usual = *inside.select_nth_unstable_by(rank, f32::total_cmp).1;
    let mut problems = Vec::new();
    if across > usual * 1.5 + 1e-4 {
        problems.push(format!("clicks at the seam: {across:.4}, usual {usual:.4}"));
    }
    // Levels of 50 ms: the step at the seam against the largest steps inside.
    let (parts, _) = wave.as_chunks::<2400>();
    let levels: Vec<f32> = parts
        .iter()
        .map(|part| 20.0 * rms(part).max(1e-5).log10())
        .collect();
    let rest = song && levels.iter().rev().take(3).all(|level| *level < -50.0);
    let rise = levels[0] - levels[levels.len() - 1];
    let step = rise.abs();
    let drop = song && (0.0..=DROP).contains(&rise);
    let largest = levels
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0f32, f32::max);
    if step > largest.max(3.0) && !rest && !drop {
        problems.push(format!(
            "jumps by {step:.1} dB at the seam, inside at most {largest:.1}"
        ));
    }
    problems
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_song_may_drop_in_at_the_seam() {
        // Eight seconds of an even tone whose first or last second is softer.
        let tone = |soft: std::ops::Range<usize>, db: f32| -> Vec<f32> {
            let gain = 10f32.powf(db / 20.0);
            let wave = |i: usize| 0.3 * (i as f32 * 0.05 * std::f32::consts::TAU / 8.0).sin();
            let rate = SAMPLE_RATE as usize;
            let fade = |i: usize| {
                // Into the soft part it goes slowly, so that no step inside excuses the one at the seam.
                let away = if soft.start == 0 {
                    i.saturating_sub(soft.end)
                } else {
                    soft.start.saturating_sub(i)
                };
                (away as f32 / (3 * rate) as f32).min(1.0)
            };
            (0..8 * rate)
                .map(|i| wave(i) * (gain + (1.0 - gain) * fade(i)))
                .collect()
        };
        let rate = SAMPLE_RATE as usize;
        let level = |wave: &[f32], song| seam(wave, song).iter().any(|p| p.contains("jumps"));
        let run_up = tone(7 * rate..8 * rate, -10.0);
        assert!(!level(&run_up, true));
        assert!(level(&run_up, false));
        assert!(level(&tone(0..rate, -10.0), true), "a hole");
        assert!(level(&tone(7 * rate..8 * rate, -15.0), true), "too much");
    }
}
