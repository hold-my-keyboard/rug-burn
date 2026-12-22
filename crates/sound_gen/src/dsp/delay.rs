//! Delay-based building blocks: pipes, combs and short echoes.

use super::SR;
use super::filter::OnePole;

/// Metres per second, as sound travels in the air of the engines we imitate. Pipe lengths below are
/// real-car sizes: the engines are meant to sound like full-size ones, heard from a toy's height.
pub const SPEED_OF_SOUND: f32 = 343.0;

/// A tube with an excitation at its closed end and an open end: the exhaust and intake pipes.
///
/// The open end flips the sign of the wave and loses highs, the closed end returns it as it came,
/// so a pulse rings at the odd multiples of `c / 4L`. `reflect` is how much survives a round trip
/// and `damping_hz` how fast highs die in it.
pub fn pipe(input: &[f32], length_m: f32, reflect: f32, damping_hz: f32) -> Vec<f32> {
    let delay = ((2.0 * length_m / SPEED_OF_SOUND) * SR).round().max(2.0) as usize;
    let mut out = vec![0.0f32; input.len()];
    let mut damp = OnePole::lowpass(damping_hz);
    for i in 0..input.len() {
        let echo = if i >= delay { out[i - delay] } else { 0.0 };
        out[i] = input[i] - reflect * damp.process(echo);
    }
    out
}

/// Feedback comb: a metallic ring at `SR / delay`.
pub fn comb(input: &[f32], delay: usize, feedback: f32) -> Vec<f32> {
    let delay = delay.max(1);
    let mut out = vec![0.0f32; input.len()];
    for i in 0..input.len() {
        let echo = if i >= delay { out[i - delay] } else { 0.0 };
        out[i] = input[i] + feedback * echo;
    }
    out
}

/// A short smear: four all-pass stages that blur clicks into a "room" without colouring them much.
pub fn diffuse(input: &[f32], gain: f32) -> Vec<f32> {
    const STAGES: [usize; 4] = [113, 337, 521, 677];
    let mut signal = input.to_vec();
    for delay in STAGES {
        let mut out = vec![0.0f32; signal.len()];
        for i in 0..signal.len() {
            let past_in = if i >= delay { signal[i - delay] } else { 0.0 };
            let past_out = if i >= delay { out[i - delay] } else { 0.0 };
            out[i] = -gain * signal[i] + past_in + gain * past_out;
        }
        signal = out;
    }
    signal
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dsp::buf::rms;

    #[test]
    fn a_pipe_rings_at_its_quarter_wave_frequency() {
        let mut click = vec![0.0f32; 24_000];
        click[0] = 1.0;
        let ring = pipe(&click, 0.5, 0.9, 6000.0);
        // Quarter-wave of a 0.5 m pipe: 343 / 2 = 171 Hz. Compare power at it and at an even
        // multiple, which an open-closed pipe does not support.
        let power = |freq: f32| {
            let (mut re, mut im) = (0.0f32, 0.0f32);
            for (i, x) in ring.iter().enumerate() {
                let phase = std::f32::consts::TAU * freq * i as f32 / SR;
                re += x * phase.cos();
                im += x * phase.sin();
            }
            re * re + im * im
        };
        assert!(power(171.5) > 8.0 * power(343.0));
        assert!(rms(&ring) > 0.0);
    }
}
