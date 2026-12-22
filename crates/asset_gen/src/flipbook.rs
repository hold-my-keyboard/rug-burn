//! Films of smoke and fire for the particle system.
//!
//! `tools/blender/vfx/flipbooks.py` simulates and photographs them; the script explains what the
//! channels mean. Here the pictures get smaller copies for the distance and are packed for the GPU.

use crate::cache;
use intel_tex_2::{RgbaSurface, bc7};
use rayon::prelude::*;

/// The films, one texture layer each, in the order of `PuffLook`.
pub const FILMS: [&str; 3] = ["puff", "blast", "flame"];
/// Edge length of a sheet of 8 x 8 frames.
pub const SIZE: u32 = 2048;
/// Down to 16 pixels per frame. Smaller copies would mix neighbouring frames.
pub const MIPS: u32 = 5;

/// Both texture arrays (`_a` and `_b` of every film) as BC7 blocks: layer after layer, each from the
/// largest to the smallest copy. `None` if the pictures are missing or broken.
pub fn load() -> Option<[Vec<u8>; 2]> {
    let side = |suffix: &str| -> Option<Vec<u8>> {
        FILMS
            .par_iter()
            .map(|name| {
                let path = crate::assets_dir().join(format!("textures/vfx/{name}_{suffix}.png"));
                let file = std::fs::read(path).ok()?;
                let key = format!("flipbook 1 {MIPS} {}", blake3::hash(&file));
                cache::load(&key).or_else(|| {
                    let packed = pack(&decode(&file)?);
                    cache::store(&key, &packed);
                    Some(packed)
                })
            })
            .collect::<Option<Vec<_>>>()
            .map(|layers| layers.concat())
    };
    Some([side("a")?, side("b")?])
}

fn decode(png: &[u8]) -> Option<Vec<[u8; 4]>> {
    let picture = image::load_from_memory(png).ok()?.into_rgba8();
    (picture.dimensions() == (SIZE, SIZE)).then(|| picture.pixels().map(|p| p.0).collect())
}

/// Half the size. The pictures store square roots, so squares are averaged.
fn halve(from: &[[u8; 4]], size: usize) -> Vec<[u8; 4]> {
    let half = size / 2;
    (0..half * half)
        .into_par_iter()
        .with_min_len(4096)
        .map(|i| {
            let at = (i / half) * 2 * size + (i % half) * 2;
            let four = [from[at], from[at + 1], from[at + size], from[at + size + 1]];
            std::array::from_fn(|c| {
                let sum: u32 = four.iter().map(|p| u32::from(p[c]).pow(2)).sum();
                (f64::from(sum) / 4.0).sqrt().round() as u8
            })
        })
        .collect()
}

/// All copies of one sheet, compressed.
fn pack(sheet: &[[u8; 4]]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut level = sheet.to_vec();
    let mut size = SIZE as usize;
    for _ in 0..MIPS {
        out.extend(compress(&level, size));
        level = halve(&level, size);
        size /= 2;
    }
    out
}

/// Rows of blocks one worker compresses at a time.
const BAND: usize = 8;

fn compress(level: &[[u8; 4]], size: usize) -> Vec<u8> {
    let bytes: &[u8] = bytemuck::cast_slice(level);
    let mut blocks = vec![0u8; size * size];
    blocks
        .par_chunks_mut(size * 4 * BAND)
        .zip(bytes.par_chunks(size * 4 * 4 * BAND))
        .for_each(|(blocks, pixels)| {
            let surface = RgbaSurface {
                data: pixels,
                width: size as u32,
                height: (pixels.len() / (size * 4)) as u32,
                stride: size as u32 * 4,
            };
            bc7::compress_blocks_into(&bc7::alpha_fast_settings(), &surface, blocks);
        });
    blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halving_keeps_the_brightness() {
        // Half of the pixels at full brightness: the average light is 0.5, its root 0.707.
        let checker: Vec<[u8; 4]> = (0..16)
            .map(|i| [if (i + i / 4) % 2 == 0 { 255 } else { 0 }; 4])
            .collect();
        let half = halve(&checker, 4);
        assert_eq!(half.len(), 4);
        assert!(half.iter().all(|p| p[0].abs_diff(180) <= 1), "{half:?}");
    }

    #[test]
    fn a_packed_level_has_one_byte_per_pixel() {
        assert_eq!(
            compress(&vec![[10, 20, 30, 40]; 64 * 64], 64).len(),
            64 * 64
        );
    }
}
