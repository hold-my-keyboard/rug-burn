//! Quantising, block compression and the bytes kept in the disk cache.
//!
//! BC7 for colour (the tint mask rides in alpha) and for occlusion / roughness / metallic, BC5 for the
//! normal's two channels, BC4 for height. Every mip level is stored one after the other, the way the
//! GPU upload wants it.
//!
//! The pictures of a big set differ in size: nobody can see that its roughness and occlusion have half
//! as many texels as its colour, and it saves a quarter of the memory.

use super::bc4;
use super::color::to_srgb;
use super::maps::{Finished, Level};
use super::mips::chain;
use intel_tex_2::{RgbaSurface, bc7};
use rayon::prelude::*;
use std::sync::LazyLock;

/// Sets from this size on keep roughness and occlusion (and faint relief) at half of it.
const HALVED_FROM: u32 = 2048;

/// Bytes of a block of 4 x 4 texels in BC5 and BC7, and in BC4.
const BLOCK: usize = 16;
const SMALL_BLOCK: usize = 8;

/// Compressed data of one surface, all mip levels back to back. Every map goes down to one texel.
#[derive(Clone, Debug, PartialEq)]
pub struct Packed {
    /// Edge length of the biggest level of the albedo and the height map.
    pub size: u32,
    /// The same for the normal map and for occlusion, roughness and metallic: `size` or half of it.
    pub normal_size: u32,
    pub orm_size: u32,
    /// Height range in centimetres.
    pub depth: f32,
    /// BC7, sRGB, alpha = tint mask.
    pub albedo: Vec<u8>,
    /// BC5, tangent space x and y.
    pub normal: Vec<u8>,
    /// BC7, linear: occlusion, roughness, metallic.
    pub orm: Vec<u8>,
    /// BC4, only for deep surfaces.
    pub height: Option<Vec<u8>>,
}

#[inline]
fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// sRGB bytes of linear values in steps of 1/65535, a twentieth of a byte where the curve is steepest.
/// Working out the power for every channel of every texel took as long as painting a simple surface.
static SRGB: LazyLock<Vec<u8>> = LazyLock::new(|| {
    (0..=u16::MAX)
        .map(|i| byte(to_srgb(f32::from(i) / f32::from(u16::MAX))))
        .collect()
});

#[inline]
fn srgb(table: &[u8], v: f32) -> u8 {
    table[(v.clamp(0.0, 1.0) * f32::from(u16::MAX) + 0.5) as usize]
}

/// Rows of texels each worker compresses at once. Must be a multiple of 4.
const BAND: usize = 32;

/// Compresses RGBA texels as BC7. Levels smaller than a block repeat their edge.
///
/// The "fast" settings take half the time of the "basic" ones, and what they lose is far below the
/// grain of these surfaces.
pub fn bc7(n: usize, texel: impl Fn(usize) -> [u8; 4] + Sync) -> Vec<u8> {
    let padded = n.next_multiple_of(4);
    let row_bytes = padded / 4 * 16;
    let mut out = vec![0u8; row_bytes * padded / 4];
    out.par_chunks_mut(row_bytes * BAND / 4)
        .enumerate()
        .for_each(|(band, blocks)| {
            let rows = blocks.len() / row_bytes * 4;
            let mut data = Vec::with_capacity(rows * padded * 4);
            for y in band * BAND..band * BAND + rows {
                let row = y.min(n - 1) * n;
                for x in 0..padded {
                    data.extend(texel(row + x.min(n - 1)));
                }
            }
            let surface = RgbaSurface {
                data: &data,
                width: padded as u32,
                height: rows as u32,
                stride: padded as u32 * 4,
            };
            // Trying the modes with an alpha channel takes two to three times as long, and most
            // surfaces have nothing in theirs.
            let settings = if data.iter().skip(3).step_by(4).all(|a| *a == u8::MAX) {
                bc7::opaque_fast_settings()
            } else {
                bc7::alpha_fast_settings()
            };
            bc7::compress_blocks_into(&settings, &surface, blocks);
        });
    out
}

fn all_levels(levels: &[Level], compress: impl Fn(&Level) -> Vec<u8> + Send + Sync) -> Vec<u8> {
    levels.par_iter().map(compress).collect::<Vec<_>>().concat()
}

/// Builds the mip chain and compresses everything.
pub fn pack(finished: Finished) -> Packed {
    let Finished {
        level,
        depth,
        deep,
        threads,
        faint,
    } = finished;
    let size = level.n as u32;
    let levels = chain(level, &threads);
    // Deep surfaces are looked at from up close and live from the darkness between their loops.
    let skipped = |halve: bool| usize::from(halve && size >= HALVED_FROM);
    let (from_normal, from_orm) = (skipped(faint), skipped(!deep));
    let table: &[u8] = &SRGB;
    let albedo = || {
        all_levels(&levels, |l| {
            bc7(l.n, |i| {
                let [r, g, b] = l.albedo[i].map(|c| srgb(table, c));
                [r, g, b, byte(l.mask[i])]
            })
        })
    };
    let orm = || {
        all_levels(&levels[from_orm..], |l| {
            bc7(l.n, |i| {
                [byte(l.ao[i]), byte(l.rough[i]), byte(l.metal[i]), 255]
            })
        })
    };
    let normal = || {
        all_levels(&levels[from_normal..], |l| {
            bc4::encode::<2>(l.n, |i| {
                let [x, y, _] = l.normal(i);
                [x * 0.5 + 0.5, y * 0.5 + 0.5]
            })
        })
    };
    let height = || deep.then(|| all_levels(&levels, |l| bc4::encode::<1>(l.n, |i| [l.height[i]])));
    let ((albedo, orm), (normal, height)) =
        rayon::join(|| rayon::join(albedo, orm), || rayon::join(normal, height));
    Packed {
        size,
        normal_size: size >> from_normal,
        orm_size: size >> from_orm,
        depth,
        albedo,
        normal,
        orm,
        height,
    }
}

/// Leaves out the biggest levels of a map and corrects its size. One texel always stays.
fn drop_levels(data: &mut Vec<u8>, size: &mut u32, block: usize, times: u32) {
    for _ in 0..times {
        if *size > 1 {
            let blocks = size.div_ceil(4) as usize;
            data.drain(..(blocks * blocks * block).min(data.len()));
            *size /= 2;
        }
    }
}

/// First word of a stored set. Change it with the layout of the bytes.
const MAGIC: u32 = 0x5254_5833;

/// Words before the pictures: magic, three sizes, depth, and the lengths of four pictures.
const WORDS: usize = 9;

impl Packed {
    /// The set with its `times` biggest levels left out. It is what a smaller set of the same surface
    /// would be, only cleaner, because it was painted finer first.
    pub fn halved(mut self, times: u32) -> Self {
        if let Some(height) = &mut self.height {
            let mut size = self.size;
            drop_levels(height, &mut size, SMALL_BLOCK, times);
        }
        drop_levels(&mut self.albedo, &mut self.size, BLOCK, times);
        drop_levels(&mut self.normal, &mut self.normal_size, BLOCK, times);
        drop_levels(&mut self.orm, &mut self.orm_size, BLOCK, times);
        self
    }

    /// Bytes for the disk cache.
    pub fn to_bytes(&self) -> Vec<u8> {
        let height = self.height.as_deref().unwrap_or_default();
        let parts = [&self.albedo[..], &self.normal, &self.orm, height];
        let mut out = Vec::with_capacity(WORDS * 4 + parts.iter().map(|p| p.len()).sum::<usize>());
        for word in [
            MAGIC,
            self.size,
            self.normal_size,
            self.orm_size,
            self.depth.to_bits(),
        ] {
            out.extend(word.to_le_bytes());
        }
        for part in parts {
            out.extend((part.len() as u32).to_le_bytes());
        }
        for part in parts {
            out.extend(part);
        }
        out
    }

    /// Reads what [`to_bytes`](Self::to_bytes) wrote; `None` for anything else.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let (head, mut rest) = bytes.split_at_checked(WORDS * 4)?;
        let word = |i: usize| u32::from_le_bytes([0, 1, 2, 3].map(|k| head[i * 4 + k]));
        if word(0) != MAGIC {
            return None;
        }
        let mut part = |i: usize| -> Option<Vec<u8>> {
            let (body, after) = rest.split_at_checked(word(i) as usize)?;
            rest = after;
            Some(body.to_vec())
        };
        let (albedo, normal, orm, height) = (part(5)?, part(6)?, part(7)?, part(8)?);
        Some(Self {
            size: word(1),
            normal_size: word(2),
            orm_size: word(3),
            depth: f32::from_bits(word(4)),
            albedo,
            normal,
            orm,
            height: (!height.is_empty()).then_some(height),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_round_trip() {
        let p = Packed {
            size: 64,
            normal_size: 64,
            orm_size: 32,
            depth: 1.5,
            albedo: vec![1, 2, 3],
            normal: vec![4],
            orm: vec![5, 6],
            height: Some(vec![7, 8, 9]),
        };
        assert_eq!(Packed::from_bytes(&p.to_bytes()), Some(p.clone()));
        let q = Packed { height: None, ..p };
        assert_eq!(Packed::from_bytes(&q.to_bytes()), Some(q.clone()));
        assert_eq!(Packed::from_bytes(&[1, 2, 3]), None);
        let mut cut = q.to_bytes();
        cut.pop();
        assert_eq!(Packed::from_bytes(&cut), None);
    }

    #[test]
    fn a_packed_set_has_every_level() {
        let mut maps = crate::textures::maps::Maps::new(64, 8.0);
        maps.deep = true;
        let p = pack(crate::textures::maps::finish(maps));
        assert_eq!((p.size, p.normal_size, p.orm_size), (64, 64, 64));
        // 16 bytes per block: 256 + 64 + 16 + 4 + 1 + 1 + 1 blocks.
        assert_eq!(p.albedo.len(), 343 * 16);
        assert_eq!(p.normal.len(), 343 * 16);
        assert_eq!(p.height.as_ref().map(Vec::len), Some(343 * 8));

        // Two levels less: what is left starts with the one of 16 texels, 23 blocks in all.
        let small = p.clone().halved(2);
        assert_eq!(
            (small.size, small.normal_size, small.orm_size),
            (16, 16, 16)
        );
        assert_eq!(small.albedo, p.albedo[(256 + 64) * 16..]);
        assert_eq!(small.orm.len(), 23 * 16);
        assert_eq!(small.height.map(|h| h.len()), Some(23 * 8));
        // Asking for less than nothing leaves one texel.
        let least = p.halved(40);
        assert_eq!((least.size, least.orm.len()), (1, 16));
    }

    #[test]
    fn the_table_of_bytes_agrees_with_the_curve() {
        for i in 0..=1000 {
            let v = i as f32 / 1000.0;
            let exact = to_srgb(v) * 255.0;
            assert!((f32::from(srgb(&SRGB, v)) - exact).abs() < 0.56, "{v}");
        }
        assert_eq!((srgb(&SRGB, -1.0), srgb(&SRGB, 7.0)), (0, 255));
    }

    /// Both ways through the compressor: with something in the alpha channel and without.
    #[test]
    fn bc7_writes_one_block_for_every_sixteen_texels() {
        for alpha in [255, 90] {
            let data = bc7(40, |i| [(i % 40) as u8 * 6, 128, 20, alpha]);
            assert_eq!(data.len(), 10 * 10 * 16);
            // Mode bits of a block are never all zero: that would be a reserved mode, black.
            assert!(data.chunks(16).all(|block| block[0] != 0));
        }
    }
}
