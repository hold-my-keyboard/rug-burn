//! Averages frames of linear light, writes them, and says in numbers how two pictures differ.

use super::Args;
use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use half::f16;
use std::path::Path;

/// Side of the blocks two pictures are compared in, so noise averages out and only real
/// differences in brightness remain.
const BLOCK: usize = 16;

/// Pictures are compared in light between black and this, twenty times brighter than white. Lamps
/// seen directly would drown everything else.
const LIGHT_LIMIT: f32 = 20.0;

/// Frames a denoiser averages over, roughly. Samples that repeat from frame to frame look calm in
/// one frame but do not get better when averaged; this many frames together show it.
const WINDOW: u32 = 16;

#[derive(Resource)]
pub struct Frames {
    pub size: UVec2,
    pub count: u32,
    sum: Vec<Vec3>,
    /// Sum of the squared brightness, for the noise.
    square: Vec<f32>,
    /// Brightness summed over the current window, and the squares of the finished sums.
    window: Vec<f32>,
    window_square: Vec<f32>,
}

fn brightness(color: Vec3) -> f32 {
    color.dot(Vec3::new(0.2126, 0.7152, 0.0722))
}

impl Frames {
    pub fn new(size: UVec2) -> Self {
        let pixels = (size.x * size.y) as usize;
        Self {
            size,
            count: 0,
            sum: vec![Vec3::ZERO; pixels],
            square: vec![0.0; pixels],
            window: vec![0.0; pixels],
            window_square: vec![0.0; pixels],
        }
    }

    /// Adds one frame of half floats, `row` bytes per line.
    pub fn add(&mut self, data: &[u8], row: usize) {
        self.count += 1;
        let width = self.size.x as usize;
        for (index, (sum, square)) in self.sum.iter_mut().zip(&mut self.square).enumerate() {
            let at = (index / width) * row + (index % width) * 8;
            let channel = |c: usize| {
                let v = f16::from_le_bytes([data[at + c * 2], data[at + c * 2 + 1]]).to_f32();
                if v.is_finite() { v.max(0.0) } else { 0.0 }
            };
            let color = Vec3::new(channel(0), channel(1), channel(2));
            let color = color.min(Vec3::splat(LIGHT_LIMIT));
            *sum += color;
            let y = brightness(color);
            *square += y * y;
            self.window[index] += y;
        }
        if self.count.is_multiple_of(WINDOW) {
            for (window, square) in self.window.iter_mut().zip(&mut self.window_square) {
                *square += (*window / WINDOW as f32).powi(2);
                *window = 0.0;
            }
        }
    }

    pub fn finish(&self, args: &Args) {
        let mean: Vec<Vec3> = self.sum.iter().map(|s| *s / self.count as f32).collect();
        let out = Path::new(&args.out);
        if let Some(folder) = out.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let written = write_png(out, &mean, self.size)
            .and_then(|()| write_npy(&out.with_extension("npy"), &mean, self.size));
        if let Err(problem) = written {
            eprintln!("{}: {problem}", args.out);
        }
        if self.count > 1 {
            println!(
                "noise of one frame: {:.3}",
                noise(&mean, &self.square, self.count)
            );
        }
        if self.count >= WINDOW * 4 {
            let windows = self.count / WINDOW;
            println!(
                "noise of {WINDOW} frames: {:.3}",
                noise(&mean, &self.window_square, windows)
            );
        }
        if let Some(against) = &args.against {
            match read_npy(Path::new(against), mean.len()) {
                Some(reference) => self.compare(&mean, &reference),
                None => eprintln!("{against}: not a picture of this size"),
            }
        }
    }

    /// Pixels that are black in `mean` are left out: they show no surface, and only the path
    /// tracer draws the sky.
    fn compare(&self, mean: &[Vec3], reference: &[Vec3]) {
        let reference: Vec<Vec3> = mean
            .iter()
            .zip(reference)
            .map(|(m, r)| if *m == Vec3::ZERO { Vec3::ZERO } else { *r })
            .collect();
        let reference = &reference[..];
        let total = |p: &[Vec3]| p.iter().copied().sum::<Vec3>() / p.len() as f32;
        let (a, b) = (total(mean), total(reference));
        println!(
            "brightness against reference: r {:.3} g {:.3} b {:.3}",
            a.x / b.x,
            a.y / b.y,
            a.z / b.z
        );
        let (a, b) = (self.blocks(mean), self.blocks(reference));
        let sum: f32 = b.iter().map(|b| brightness(b.1)).sum();
        let mut differences: Vec<(f32, UVec2, f32, f32)> = a
            .iter()
            .zip(&b)
            .map(|(a, b)| {
                let (x, y) = (brightness(a.1), brightness(b.1));
                (x - y, a.0, x, y)
            })
            .collect();
        let error: f32 = differences.iter().map(|d| d.0.abs()).sum();
        println!(
            "blocks of {BLOCK} pixels: mean error {:.1} %",
            error / sum * 100.0
        );
        // The eye judges ratios: how far off is a typical block.
        let mut ratios: Vec<f32> = differences
            .iter()
            .filter(|d| d.3 > 1e-4)
            .map(|d| (d.2.max(1e-6) / d.3).ln().abs())
            .collect();
        ratios.sort_by(f32::total_cmp);
        if let (Some(median), Some(ninety)) = (
            ratios.get(ratios.len() / 2),
            ratios.get(ratios.len() * 9 / 10),
        ) {
            println!(
                "a block is typically off by {:.1} %, one in ten by more than {:.1} %",
                (median.exp() - 1.0) * 100.0,
                (ninety.exp() - 1.0) * 100.0
            );
        }
        differences.sort_by(|a, b| b.0.abs().total_cmp(&a.0.abs()));
        for (_, at, x, y) in differences.iter().take(3) {
            println!("  worst at {},{}: {x:.4} instead of {y:.4}", at.x, at.y);
        }
    }

    /// Mean colour of every full block, with the pixel in its middle.
    fn blocks(&self, picture: &[Vec3]) -> Vec<(UVec2, Vec3)> {
        let (width, height) = (self.size.x as usize, self.size.y as usize);
        let mut blocks = Vec::new();
        for by in 0..height / BLOCK {
            for bx in 0..width / BLOCK {
                let mut sum = Vec3::ZERO;
                for y in 0..BLOCK {
                    let start = (by * BLOCK + y) * width + bx * BLOCK;
                    sum += picture[start..start + BLOCK].iter().copied().sum::<Vec3>();
                }
                let middle = UVec2::new(
                    (bx * BLOCK + BLOCK / 2) as u32,
                    (by * BLOCK + BLOCK / 2) as u32,
                );
                blocks.push((middle, sum / (BLOCK * BLOCK) as f32));
            }
        }
        blocks
    }
}

/// Standard deviation of a pixel's brightness between `count` samples, relative to its mean,
/// averaged over the picture. `square` is the sum of the squared samples.
fn noise(mean: &[Vec3], square: &[f32], count: u32) -> f32 {
    let lit = |m: &&Vec3| **m != Vec3::ZERO;
    let pixels = mean.iter().filter(lit).count().max(1) as f32;
    let floor = mean.iter().map(|m| brightness(*m)).sum::<f32>() / pixels * 0.05;
    let total: f32 = mean
        .iter()
        .zip(square)
        .filter(|(m, _)| **m != Vec3::ZERO)
        .map(|(m, square)| {
            let y = brightness(*m);
            let variance = (square / count as f32 - y * y).max(0.0);
            variance.sqrt() / y.max(floor)
        })
        .sum();
    total / pixels
}

/// A plain film curve, close enough to the game's to judge a picture by eye.
fn film(x: f32) -> f32 {
    let y = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    y.clamp(0.0, 1.0)
}

fn write_png(path: &Path, picture: &[Vec3], size: UVec2) -> Result<(), String> {
    let mut data = Vec::with_capacity(picture.len() * 4);
    for color in picture {
        let shown = Color::linear_rgb(film(color.x), film(color.y), film(color.z)).to_srgba();
        data.extend_from_slice(&shown.to_u8_array());
    }
    let image = Image::new(
        Extent3d {
            width: size.x,
            height: size.y,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::MAIN_WORLD,
    );
    let image = image.try_into_dynamic().map_err(|e| e.to_string())?;
    image.to_rgb8().save(path).map_err(|e| e.to_string())
}

/// The picture as linear light, in the format of Python's numpy.
fn write_npy(path: &Path, picture: &[Vec3], size: UVec2) -> Result<(), String> {
    let mut header = format!(
        "{{'descr': '<f4', 'fortran_order': False, 'shape': ({}, {}, 3), }}",
        size.y, size.x
    );
    // The format wants the data to start at a multiple of 64 bytes, after a line break.
    while (10 + header.len() + 1) % 64 != 0 {
        header.push(' ');
    }
    header.push('\n');
    let mut data = b"\x93NUMPY\x01\x00".to_vec();
    data.extend_from_slice(&(header.len() as u16).to_le_bytes());
    data.extend_from_slice(header.as_bytes());
    for color in picture {
        for value in color.to_array() {
            data.extend_from_slice(&value.to_le_bytes());
        }
    }
    std::fs::write(path, data).map_err(|e| e.to_string())
}

fn read_npy(path: &Path, pixels: usize) -> Option<Vec<Vec3>> {
    let data = std::fs::read(path.with_extension("npy")).ok()?;
    let header = u16::from_le_bytes([*data.get(8)?, *data.get(9)?]) as usize;
    let (colors, _) = data.get(10 + header..)?.as_chunks::<12>();
    let picture = colors.iter().map(|b| {
        let channel = |c: usize| f32::from_le_bytes([b[c], b[c + 1], b[c + 2], b[c + 3]]);
        Vec3::new(channel(0), channel(4), channel(8))
    });
    (colors.len() == pixels).then(|| picture.collect())
}
