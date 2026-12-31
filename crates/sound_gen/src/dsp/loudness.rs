//! How loud something sounds, rather than how high its peaks are: the weighting of ITU-R BS.1770
//! with short windows. Every recording is brought to 0 dB with it, so that the tables say how loud things are.

use super::{SR, secs, to_db};

/// Window for short sounds, about the time the ear adds energy up over.
pub const FAST: f32 = 0.125;

/// Applies the two K-weighting filters (ear and head), valid at 48 kHz.
pub fn weighted(buf: &[f32]) -> Vec<f32> {
    let shelf = section(
        buf,
        [1.535_124_9, -2.691_696_2, 1.198_392_8],
        [-1.690_659_3, 0.732_480_77],
    );
    section(&shelf, [1.0, -2.0, 1.0], [-1.990_047_5, 0.990_072_25])
}

fn section(x: &[f32], b: [f64; 3], a: [f64; 2]) -> Vec<f32> {
    let (mut z1, mut z2) = (0.0f64, 0.0f64);
    x.iter()
        .map(|&x| {
            let x = f64::from(x);
            let y = b[0] * x + z1;
            z1 = b[1] * x - a[0] * y + z2;
            z2 = b[2] * x - a[1] * y;
            y as f32
        })
        .collect()
}

/// Loudness in dB (LUFS scale) of the loudest stretch of `window` seconds.
pub fn loudest(buf: &[f32], window: f32) -> f32 {
    let w = weighted(buf);
    let n = secs(window).max(1);
    let hop = (n / 8).max(1);
    let mut best = 0.0f32;
    let mut at = 0;
    loop {
        let end = (at + n).min(w.len());
        let energy: f32 = w[at..end].iter().map(|x| x * x).sum();
        best = best.max(energy / n as f32);
        if at + n >= w.len() {
            break;
        }
        at += hop;
    }
    to_db(best.sqrt()) - 0.691
}

/// Average loudness in dB of a steady sound.
pub fn steady(buf: &[f32]) -> f32 {
    let w = weighted(buf);
    let mean = w.iter().map(|x| x * x).sum::<f32>() / w.len().max(1) as f32;
    to_db(mean.sqrt()) - 0.691
}

/// The frequency half the (weighted) energy lies below: one number for "dull" or "bright".
pub fn brightness(buf: &[f32]) -> f32 {
    let total: f32 = buf.iter().map(|x| x * x).sum();
    if total < 1e-12 {
        return 0.0;
    }
    let (mut low, mut high) = (20.0f32, SR * 0.45);
    for _ in 0..12 {
        let middle = (low * high).sqrt();
        let mut below = buf.to_vec();
        super::filter::lowpass4(&mut below, middle);
        if below.iter().map(|x| x * x).sum::<f32>() < total * 0.5 {
            low = middle;
        } else {
            high = middle;
        }
    }
    (low * high).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f32, amplitude: f32) -> Vec<f32> {
        (0..48_000)
            .map(|i| amplitude * (std::f32::consts::TAU * hz * i as f32 / SR).sin())
            .collect()
    }

    #[test]
    fn a_full_scale_kilohertz_tone_reads_minus_three() {
        // The reference signal of the standard: 0 dBFS at 997 Hz in one channel is -3.01 LUFS.
        let level = steady(&tone(997.0, 1.0));
        assert!((level + 3.01).abs() < 0.1, "{level}");
    }

    #[test]
    fn bass_counts_less_than_middle() {
        assert!(steady(&tone(30.0, 0.5)) < steady(&tone(1000.0, 0.5)) - 6.0);
    }

    #[test]
    fn brightness_finds_a_tone() {
        let hz = brightness(&tone(1000.0, 0.5));
        assert!((800.0..1300.0).contains(&hz), "{hz}");
    }
}
