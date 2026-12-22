//! Buffer helpers: noise, mixing, loudness and seamless loops.

use super::{Rng, SR};

/// A mono sound as the synthesisers make it.
pub type Buf = Vec<f32>;

pub fn silence(n: usize) -> Buf {
    vec![0.0; n]
}

pub fn white(n: usize, rng: &mut Rng) -> Buf {
    (0..n).map(|_| rng.signed()).collect()
}

/// Pink noise (-3 dB per octave) by Paul Kellet's filter.
pub fn pink(n: usize, rng: &mut Rng) -> Buf {
    let (mut b0, mut b1, mut b2, mut b3, mut b4, mut b5, mut b6) =
        (0.0f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    (0..n)
        .map(|_| {
            let w = rng.signed();
            b0 = 0.99886 * b0 + w * 0.055_517_9;
            b1 = 0.99332 * b1 + w * 0.075_075_9;
            b2 = 0.96900 * b2 + w * 0.153_852;
            b3 = 0.86650 * b3 + w * 0.310_485_6;
            b4 = 0.55000 * b4 + w * 0.532_952_2;
            b5 = -0.7616 * b5 - w * 0.016_898;
            let out = b0 + b1 + b2 + b3 + b4 + b5 + b6 + w * 0.5362;
            b6 = w * 0.115_926;
            out * 0.11
        })
        .collect()
}

/// Brown noise (-6 dB per octave), leaky so it never drifts away.
pub fn brown(n: usize, rng: &mut Rng) -> Buf {
    let mut z = 0.0f32;
    (0..n)
        .map(|_| {
            z = z * 0.997 + rng.signed() * 0.05;
            z * 3.5
        })
        .collect()
}

/// Adds `src` into `dst` starting at sample `at`, scaled by `gain`. Anything past the end is cut.
pub fn add(dst: &mut [f32], src: &[f32], at: usize, gain: f32) {
    if at >= dst.len() {
        return;
    }
    for (d, s) in dst[at..].iter_mut().zip(src) {
        *d += s * gain;
    }
}

/// Like [`add`], but `src` is read at `rate` times normal speed (pitch shift by resampling).
pub fn add_pitched(dst: &mut [f32], src: &[f32], at: usize, gain: f32, rate: f32) {
    if at >= dst.len() || rate <= 0.0 {
        return;
    }
    let mut pos = 0.0f32;
    for d in &mut dst[at..] {
        let i = pos as usize;
        if i + 1 >= src.len() {
            break;
        }
        let f = pos - i as f32;
        *d += (src[i] * (1.0 - f) + src[i + 1] * f) * gain;
        pos += rate;
    }
}

pub fn scale(buf: &mut [f32], gain: f32) {
    for x in buf {
        *x *= gain;
    }
}

pub fn peak(buf: &[f32]) -> f32 {
    buf.iter().fold(0.0, |m, x| m.max(x.abs()))
}

pub fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    (buf.iter().map(|x| x * x).sum::<f32>() / buf.len() as f32).sqrt()
}

/// Scales the loudest sample to `target`.
pub fn normalize(buf: &mut [f32], target: f32) {
    let p = peak(buf);
    if p > 1e-9 {
        scale(buf, target / p);
    }
}

/// Scales the whole buffer so its RMS is `target`.
pub fn normalize_rms(buf: &mut [f32], target: f32) {
    let r = rms(buf);
    if r > 1e-9 {
        scale(buf, target / r);
    }
}

/// Gentle saturation: adds harmonics, keeps everything inside +-1.
pub fn saturate(buf: &mut [f32], drive: f32) {
    let norm = drive.tanh().max(1e-3);
    for x in buf {
        *x = (*x * drive).tanh() / norm;
    }
}

/// Removes any constant offset.
pub fn remove_dc(buf: &mut [f32]) {
    if buf.is_empty() {
        return;
    }
    let mean = buf.iter().sum::<f32>() / buf.len() as f32;
    for x in buf {
        *x -= mean;
    }
}

/// Turns a long render into a loop of exactly `len` samples that has no seam: the first `overlap`
/// samples are cross-faded with what follows the loop, which is what the signal would have done
/// next. `render` must be at least `len + overlap` long.
pub fn seamless(render: &[f32], len: usize, overlap: usize) -> Buf {
    let mut out = render[..len].to_vec();
    for i in 0..overlap.min(render.len().saturating_sub(len)) {
        let t = (i as f32 + 0.5) / overlap as f32;
        // Equal-power, so uncorrelated noise keeps its level through the blend.
        let (head, tail) = (
            (t * std::f32::consts::FRAC_PI_2).sin(),
            (t * std::f32::consts::FRAC_PI_2).cos(),
        );
        out[i] = render[i] * head + render[len + i] * tail;
    }
    out
}

/// Cosine fade-in over the first `n` samples.
pub fn fade_in(buf: &mut [f32], n: usize) {
    let n = n.min(buf.len());
    for (i, x) in buf[..n].iter_mut().enumerate() {
        *x *= 0.5 - 0.5 * (std::f32::consts::PI * i as f32 / n as f32).cos();
    }
}

/// Cosine fade-out over the last `n` samples.
pub fn fade_out(buf: &mut [f32], n: usize) {
    let len = buf.len();
    let n = n.min(len);
    for (i, x) in buf[len - n..].iter_mut().enumerate() {
        *x *= 0.5 + 0.5 * (std::f32::consts::PI * i as f32 / n as f32).cos();
    }
}

/// Echoes: each tap is `(delay seconds, gain)`. Gives a one-shot a room.
pub fn echoes(buf: &[f32], taps: &[(f32, f32)], tail: f32) -> Buf {
    let extra = super::secs(tail);
    let mut out = vec![0.0; buf.len() + extra];
    add(&mut out, buf, 0, 1.0);
    for &(delay, gain) in taps {
        add(&mut out, buf, super::secs(delay), gain);
    }
    out
}

/// Seconds a buffer lasts.
pub fn seconds(buf: &[f32]) -> f32 {
    buf.len() as f32 / SR
}

/// Pad or cut to exactly `n` samples.
pub fn fit(mut buf: Buf, n: usize) -> Buf {
    buf.resize(n, 0.0);
    buf
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_seamless_loop_has_no_jump_at_the_seam() {
        let mut rng = Rng::new(11);
        let mut render = white(3 * 4800, &mut rng);
        super::super::filter::lowpass(&mut render, 2000.0);
        let looped = seamless(&render, 2 * 4800, 1200);
        let seam = (looped[0] - looped[looped.len() - 1]).abs();
        let typical =
            looped.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f32>() / looped.len() as f32;
        assert!(
            seam < 6.0 * typical,
            "seam {seam} against typical step {typical}"
        );
    }

    #[test]
    fn pink_noise_has_more_bass_than_treble() {
        let mut rng = Rng::new(5);
        let mut low = pink(48_000, &mut rng);
        let mut high = low.clone();
        super::super::filter::lowpass(&mut low, 400.0);
        super::super::filter::highpass(&mut high, 6000.0);
        assert!(rms(&low) > 1.2 * rms(&high));
    }

    #[test]
    fn normalizing_hits_the_target() {
        let mut b = vec![0.1, -0.4, 0.2];
        normalize(&mut b, 0.8);
        assert!((peak(&b) - 0.8).abs() < 1e-6);
    }
}
