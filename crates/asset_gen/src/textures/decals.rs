//! Stickers and race numbers for cars, as one atlas of signed distances.
//!
//! The atlas has [`CELLS`] by [`CELLS`] cells of [`CELL_PX`] texels, row by row. Cell `art as usize`
//! holds a [`DecalArt`]; the cells from [`DIGITS`] on hold the digits 0 to 9. A value of 0.5 is the edge
//! of the shape, more is inside; it changes by 0.5 over [`SPREAD_PX`] texels. That stays sharp at any
//! size, and one threshold further out gives an outline.

use super::canvas::shape::{all, arc, circle, curve, ellipse, line, plate, polygon, star};
use super::outline::{Loops, distance, flatten, letter};
use super::text::Font;
use bevy::asset::RenderAssetUsages;
use bevy::image::{Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use core_sim::loadout::DecalArt;
use rayon::prelude::*;
use tiny_skia::{LineCap, LineJoin, Path, Stroke, Transform};
use wgpu_types::{Extent3d, TextureDimension, TextureFormat};

pub const CELLS: u32 = 5;
pub const CELL_PX: u32 = 128;
pub const SPREAD_PX: f32 = 8.0;
/// Cell of the digit 0.
pub const DIGITS: usize = 12;

/// Shapes are drawn in a square from -1 to 1 and stay inside this radius, so the distances around them
/// still fit into their cell.
const REACH: f32 = 0.84;

/// One step of building a sticker.
enum Step {
    Add(Path),
    Cut(Path),
}

use Step::{Add, Cut};

/// A line with a thickness, as a shape.
fn bar(path: &Path, width: f32) -> Path {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    path.stroke(&stroke, 200.0)
        .unwrap_or_else(|| circle(0.0, 0.0, 1e-3))
}

fn turned(path: Path, degrees: f32) -> Path {
    path.transform(Transform::from_rotate(degrees))
        .unwrap_or_else(|| circle(0.0, 0.0, 1e-3))
}

fn steps(art: DecalArt) -> Vec<Step> {
    match art {
        DecalArt::None => vec![],
        // A plate for the number and a ring around it.
        DecalArt::Roundel => vec![
            Add(circle(0.0, 0.0, REACH)),
            Cut(circle(0.0, 0.0, 0.75)),
            Add(circle(0.0, 0.0, 0.67)),
        ],
        DecalArt::Bolt => vec![Add(polygon(&[
            [0.22, -0.84],
            [-0.5, 0.1],
            [-0.08, 0.1],
            [-0.26, 0.84],
            [0.5, -0.2],
            [0.07, -0.2],
            [0.42, -0.84],
        ]))],
        // Not frightening: round, with a gap between its teeth.
        DecalArt::Skull => vec![
            Add(ellipse(0.0, -0.18, 0.7, 0.62)),
            Add(plate(0.0, 0.42, 0.78, 0.66, 0.16)),
            Cut(turned(ellipse(0.31, -0.08, 0.2, 0.22), 8.0)),
            Cut(turned(ellipse(-0.31, -0.08, 0.24, 0.25), -8.0)),
            Add(circle(-0.27, -0.13, 0.07)),
            Cut(curve(
                &[[0.0, 0.1], [0.1, 0.27], [0.0, 0.23], [-0.1, 0.27]],
                true,
            )),
            Cut(bar(&line(&[[-0.2, 0.52], [-0.2, 0.8]]), 0.055)),
            Cut(plate(0.02, 0.7, 0.17, 0.4, 0.04)),
            Cut(bar(&line(&[[0.24, 0.52], [0.24, 0.8]]), 0.055)),
        ],
        DecalArt::Star => vec![
            Add(bar(&star(0.0, 0.05, 0.72, 0.33, 5), 0.16)),
            Add(star(0.0, 0.05, 0.74, 0.35, 5)),
        ],
        DecalArt::Crown => vec![
            Add(polygon(&[
                [-0.62, 0.62],
                [-0.76, -0.3],
                [-0.36, 0.06],
                [0.0, -0.6],
                [0.36, 0.06],
                [0.76, -0.3],
                [0.62, 0.62],
            ])),
            Add(circle(-0.74, -0.38, 0.1)),
            Add(circle(0.0, -0.68, 0.12)),
            Add(circle(0.74, -0.38, 0.1)),
            Cut(bar(&line(&[[-0.56, 0.4], [0.56, 0.4]]), 0.07)),
            Cut(polygon(&[
                [0.0, -0.08],
                [0.12, 0.1],
                [0.0, 0.28],
                [-0.12, 0.1],
            ])),
        ],
        DecalArt::Paw => vec![
            Add(curve(
                &[
                    [0.0, -0.02],
                    [0.34, 0.22],
                    [0.5, 0.56],
                    [0.24, 0.74],
                    [0.0, 0.66],
                    [-0.24, 0.74],
                    [-0.5, 0.56],
                    [-0.34, 0.22],
                ],
                true,
            )),
            Add(turned(ellipse(0.0, -0.58, 0.16, 0.24), 17.0)),
            Add(turned(ellipse(0.0, -0.58, 0.16, 0.24), -17.0)),
            Add(turned(ellipse(0.0, -0.62, 0.15, 0.22), 56.0)),
            Add(turned(ellipse(0.0, -0.62, 0.15, 0.22), -56.0)),
        ],
        DecalArt::Cherry => vec![
            Add(bar(
                &curve(&[[-0.36, 0.2], [-0.2, -0.3], [0.2, -0.72]], false),
                0.07,
            )),
            Add(bar(
                &curve(&[[0.38, 0.3], [0.36, -0.2], [0.2, -0.72]], false),
                0.07,
            )),
            Add(curve(
                &[[0.2, -0.72], [-0.12, -0.78], [-0.5, -0.56], [-0.16, -0.5]],
                true,
            )),
            Add(circle(-0.38, 0.4, 0.38)),
            Cut(circle(0.38, 0.46, 0.42)),
            Add(circle(0.38, 0.46, 0.35)),
            Cut(bar(&arc(-0.38, 0.4, 0.25, -70.0, -20.0), 0.08)),
            Cut(bar(&arc(0.38, 0.46, 0.22, -70.0, -20.0), 0.08)),
        ],
        DecalArt::Eye => vec![
            Add(curve(
                &[
                    [-0.84, 0.08],
                    [-0.42, -0.32],
                    [0.0, -0.44],
                    [0.42, -0.32],
                    [0.84, 0.08],
                    [0.42, 0.42],
                    [0.0, 0.52],
                    [-0.42, 0.42],
                ],
                true,
            )),
            Cut(circle(0.0, 0.04, 0.38)),
            Add(circle(0.0, 0.04, 0.29)),
            Cut(circle(0.1, -0.07, 0.09)),
            Add(bar(&line(&[[-0.5, -0.46], [-0.6, -0.62]]), 0.09)),
            Add(bar(&line(&[[0.0, -0.6], [0.0, -0.78]]), 0.09)),
            Add(bar(&line(&[[0.5, -0.46], [0.6, -0.62]]), 0.09)),
        ],
        DecalArt::Wrench => vec![
            Add(turned(plate(0.0, 0.05, 0.24, 1.1, 0.02), 45.0)),
            Add(turned(circle(0.0, -0.52, 0.31), 45.0)),
            // The jaw is a little crooked, as on real ones.
            Cut(turned(
                all(&[
                    plate(0.05, -0.76, 0.23, 0.42, 0.02),
                    circle(0.03, -0.55, 0.115),
                ]),
                41.0,
            )),
            Add(turned(circle(0.0, 0.56, 0.27), 45.0)),
            Cut(turned(star(0.0, 0.56, 0.155, 0.135, 6), 45.0)),
            Cut(bar(&turned(line(&[[0.0, -0.08], [0.0, 0.18]]), 45.0), 0.07)),
        ],
        DecalArt::Dice => {
            let pips: Vec<Path> = [
                [-0.3, -0.3],
                [0.3, -0.3],
                [0.0, 0.0],
                [-0.3, 0.3],
                [0.3, 0.3],
            ]
            .iter()
            .map(|p| circle(p[0], p[1], 0.125))
            .collect();
            vec![
                Add(turned(plate(0.0, 0.0, 1.22, 1.22, 0.22), 14.0)),
                Cut(turned(all(&pips), 14.0)),
            ]
        }
        DecalArt::Rocket => {
            let turn = |p: Path| turned(p, 38.0);
            vec![
                Add(turn(polygon(&[
                    [-0.2, 0.05],
                    [-0.5, 0.42],
                    [-0.46, 0.6],
                    [-0.16, 0.42],
                    [0.16, 0.42],
                    [0.46, 0.6],
                    [0.5, 0.42],
                    [0.2, 0.05],
                ]))),
                Add(turn(curve(
                    &[
                        [0.0, -0.86],
                        [0.2, -0.56],
                        [0.27, -0.14],
                        [0.2, 0.42],
                        [-0.2, 0.42],
                        [-0.27, -0.14],
                        [-0.2, -0.56],
                    ],
                    true,
                ))),
                Cut(turn(circle(0.0, -0.22, 0.135))),
                Cut(turn(bar(&line(&[[-0.3, 0.27], [0.3, 0.27]]), 0.055))),
                Add(turn(curve(
                    &[
                        [-0.13, 0.52],
                        [0.13, 0.52],
                        [0.09, 0.7],
                        [0.0, 0.88],
                        [-0.09, 0.7],
                    ],
                    true,
                ))),
            ]
        }
    }
}

/// Signed distance of a cell's shape at a point of the square from -1 to 1, in the same units.
fn field(steps: &[(bool, Loops)], x: f32, y: f32) -> f32 {
    steps.iter().fold(-9.0, |d, (add, shape)| {
        let here = distance(shape, x, y);
        if *add { d.max(here) } else { d.min(-here) }
    })
}

fn cell(index: usize) -> Vec<(bool, Loops)> {
    if let Some(art) = DecalArt::ALL.get(index) {
        return steps(*art)
            .iter()
            .map(|s| match s {
                Add(p) => (true, flatten(p)),
                Cut(p) => (false, flatten(p)),
            })
            .collect();
    }
    let Some(digit) = char::from_digit((index - DIGITS) as u32, 10) else {
        return Vec::new();
    };
    // All digits are equally wide, so two of them can stand side by side at a fixed distance.
    let (mut loops, width) = letter(Font::Black, digit);
    let height = 1.5;
    for p in loops.iter_mut().flatten() {
        *p = [(p[0] - 0.5 * width) * height, (0.5 - p[1]) * height];
    }
    vec![(true, loops)]
}

/// Width of a digit's place in a number, as a share of its cell.
pub fn digit_advance() -> f32 {
    letter(Font::Black, '0').1 * 1.5 / 2.0
}

/// One byte per texel of the whole atlas.
pub fn pixels() -> Vec<u8> {
    let side = (CELLS * CELL_PX) as usize;
    let cell_px = CELL_PX as usize;
    let shapes: Vec<_> = (0..(CELLS * CELLS) as usize).map(cell).collect();
    let mut out = vec![0u8; side * side];
    out.par_chunks_mut(side).enumerate().for_each(|(y, row)| {
        let place = |i: usize| ((i % cell_px) as f32 + 0.5) / cell_px as f32 * 2.0 - 1.0;
        for (x, texel) in row.iter_mut().enumerate() {
            let shape = &shapes[y / cell_px * CELLS as usize + x / cell_px];
            let d = field(shape, place(x), place(y)) * 0.5 * cell_px as f32;
            *texel = ((0.5 + 0.5 * d / SPREAD_PX).clamp(0.0, 1.0) * 255.0).round() as u8;
        }
    });
    out
}

/// The atlas as an image: one channel, linear, no mip levels (distances keep small sizes smooth).
pub fn atlas() -> Image {
    let side = CELLS * CELL_PX;
    let mut image = Image::new(
        Extent3d {
            width: side,
            height: side,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        pixels(),
        TextureFormat::R8Unorm,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        label: Some("decals".into()),
        address_mode_u: ImageAddressMode::ClampToEdge,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        ..ImageSamplerDescriptor::default()
    });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_cell_has_a_shape_that_stays_inside() {
        let side = (CELLS * CELL_PX) as usize;
        let cell = CELL_PX as usize;
        let atlas = pixels();
        for i in 1..DIGITS + 10 {
            let (cx, cy) = (i % CELLS as usize * cell, i / CELLS as usize * cell);
            let at = |x: usize, y: usize| atlas[(cy + y) * side + cx + x];
            let inside = (0..cell * cell)
                .filter(|k| at(k % cell, k / cell) > 127)
                .count();
            assert!(inside > cell * cell / 12, "cell {i}: {inside}");
            for k in 0..cell {
                for v in [at(k, 0), at(k, cell - 1), at(0, k), at(cell - 1, k)] {
                    assert!(v < 20, "cell {i} touches its border: {v}");
                }
            }
        }
    }
}
