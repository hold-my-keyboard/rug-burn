//! BC4 and BC5 blocks from floating point values.
//!
//! Ready-made encoders start from 8 bits per channel. A normal map of something glossy needs finer
//! steps: one step of 1/255 is half a degree, which shows as terraces in a reflection. A BC4 block
//! stores two 8-bit ends and six values between them, so a smooth block can hold steps of 1/7 of that.
//! This encoder keeps the input in floating point and uses them.

use super::noise::{round_up, split};
use rayon::prelude::*;

/// Order of the block's palette from the lower end to the upper end.
const ORDER: [u64; 8] = [1, 7, 6, 5, 4, 3, 2, 0];

fn try_ends(v: &[f32; 16], low: i32, high: i32) -> (f32, u64) {
    let (lo, span) = (low as f32, (high - low) as f32);
    let (steps, height) = (7.0 / span, span / 7.0);
    let (mut error, mut bits) = (0.0, 0u64);
    for (i, x) in v.iter().enumerate() {
        // Half a step more and cut off: `round` is a slow call on the processors this is built for.
        let step = ((x - lo) * steps + 0.5).clamp(0.0, 7.0) as usize;
        let miss = x - (lo + height * step as f32);
        error += miss * miss;
        bits |= ORDER[step] << (3 * i);
    }
    (error, bits)
}

/// Encodes 16 values of 0..=255 (row by row) as one 8-byte block.
pub fn encode_block(v: &[f32; 16]) -> [u8; 8] {
    let (min, max) = v
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
    let mut low = split(min).0.clamp(0, 254);
    let mut high = round_up(max).clamp(low + 1, 255);
    let (mut error, mut bits) = try_ends(v, low, high);
    // A few outliers often cost everybody else precision: try ends that cut them off.
    let range = high - low;
    if range > 8 {
        for (a, b) in [(range / 16, 0), (0, range / 16), (range / 16, range / 16)] {
            let (l, h) = (low + a, high - b);
            let (e, tried) = try_ends(v, l, h);
            if e < error {
                (error, bits, low, high) = (e, tried, l, h);
            }
        }
    }
    let index = bits.to_le_bytes();
    // The bigger end first selects the mode with eight interpolated values.
    let mut out = [high as u8, low as u8, 0, 0, 0, 0, 0, 0];
    out[2..].copy_from_slice(&index[..6]);
    out
}

/// Encodes `CHANNELS` values per texel (0..=1) of an `n` x `n` image: one channel is BC4, two are BC5.
/// Levels smaller than a block repeat their edge.
pub fn encode<const CHANNELS: usize>(
    n: usize,
    texel: impl Fn(usize) -> [f32; CHANNELS] + Sync,
) -> Vec<u8> {
    let blocks = n.div_ceil(4);
    let mut out = vec![0u8; blocks * blocks * 8 * CHANNELS];
    out.par_chunks_mut(blocks * 8 * CHANNELS)
        .enumerate()
        .for_each(|(by, row)| {
            for (bx, block) in row.chunks_mut(8 * CHANNELS).enumerate() {
                let mut values = [[0.0f32; 16]; CHANNELS];
                for i in 0..16 {
                    let (x, y) = ((bx * 4 + i % 4).min(n - 1), (by * 4 + i / 4).min(n - 1));
                    let t = texel(y * n + x);
                    for (channel, value) in values.iter_mut().zip(t) {
                        channel[i] = value.clamp(0.0, 1.0) * 255.0;
                    }
                }
                for (channel, bytes) in values.iter().zip(block.chunks_mut(8)) {
                    bytes.copy_from_slice(&encode_block(channel));
                }
            }
        });
    out
}

/// Decodes one block to values of 0..=255, the way a graphics card does.
pub fn decode_block(b: &[u8]) -> [f32; 16] {
    let (e0, e1) = (f32::from(b[0]), f32::from(b[1]));
    let mut palette = [e0, e1, 0.0, 0.0, 0.0, 0.0, 0.0, 255.0];
    if e0 > e1 {
        for i in 1..7 {
            palette[i + 1] = ((7 - i) as f32 * e0 + i as f32 * e1) / 7.0;
        }
    } else {
        for i in 1..5 {
            palette[i + 1] = ((5 - i) as f32 * e0 + i as f32 * e1) / 5.0;
        }
    }
    let mut bits = 0u64;
    for (i, v) in b[2..8].iter().enumerate() {
        bits |= u64::from(*v) << (8 * i);
    }
    std::array::from_fn(|i| palette[((bits >> (3 * i)) & 7) as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gentle_slope_keeps_steps_finer_than_a_byte() {
        let v: [f32; 16] = std::array::from_fn(|i| 127.0 + i as f32 / 16.0);
        let back = decode_block(&encode_block(&v));
        for (a, b) in v.iter().zip(back) {
            assert!((a - b).abs() < 0.08, "{a} became {b}");
        }
    }

    #[test]
    fn extremes_and_flat_blocks_survive() {
        for value in [0.0, 1.0, 127.5, 254.6, 255.0] {
            let back = decode_block(&encode_block(&[value; 16]));
            assert!(
                back.iter().all(|b| (b - value).abs() <= 0.08),
                "{value}: {back:?}"
            );
        }
        let v: [f32; 16] = std::array::from_fn(|i| if i % 3 == 0 { 0.0 } else { 255.0 });
        assert_eq!(decode_block(&encode_block(&v)), v);
    }

    #[test]
    fn two_channels_stay_apart() {
        let n = 16;
        let data = encode::<2>(n, |i| [(i % n) as f32 / 15.0, (i / n) as f32 / 15.0]);
        assert_eq!(data.len(), n * n);
        // The block that starts at texel (4, 8).
        let at = (2 * 4 + 1) * 16;
        let (r, g) = (decode_block(&data[at..]), decode_block(&data[at + 8..]));
        assert!((r[0] - 4.0 * 17.0).abs() < 1.0 && (g[0] - 8.0 * 17.0).abs() < 1.0);
    }
}
