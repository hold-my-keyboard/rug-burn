//! Small pictograms, drawn from polygons and circles into white images that the interface tints.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

/// Pixels per side. Icons are shown at 20 to 60 design pixels, on a 4K screen twice that.
const SIZE: usize = 128;
/// Samples per pixel and axis for smooth edges.
const SAMPLES: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    Weight,
    Power,
    Heat,
    Pencil,
    Undo,
    Redo,
    Dice,
    Trash,
    Copy,
    Lock,
    Warning,
}

impl Icon {
    pub const ALL: [Self; 11] = [
        Self::Weight,
        Self::Power,
        Self::Heat,
        Self::Pencil,
        Self::Undo,
        Self::Redo,
        Self::Dice,
        Self::Trash,
        Self::Copy,
        Self::Lock,
        Self::Warning,
    ];
}

/// One building block, in a unit square with the origin at the top left.
enum Shape {
    Polygon(&'static [[f32; 2]]),
    /// Centre and radius.
    Disc([f32; 2], f32),
    /// Centre, radius of the middle line, half its width, and the arc in turns (0 = right, 0.25 =
    /// down) from start to end.
    Arc([f32; 2], f32, f32, f32, f32),
}

impl Shape {
    fn contains(&self, p: Vec2) -> bool {
        match self {
            Self::Polygon(points) => {
                let mut inside = false;
                let mut b = Vec2::from(points[points.len() - 1]);
                for a in points.iter().map(|a| Vec2::from(*a)) {
                    if (a.y > p.y) != (b.y > p.y)
                        && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x
                    {
                        inside = !inside;
                    }
                    b = a;
                }
                inside
            }
            Self::Disc(center, radius) => p.distance(Vec2::from(*center)) <= *radius,
            Self::Arc(center, radius, half, from, to) => {
                let d = p - Vec2::from(*center);
                let turn = (d.y.atan2(d.x) / std::f32::consts::TAU - from).rem_euclid(1.0);
                (d.length() - radius).abs() <= *half && turn <= to - from
            }
        }
    }
}

/// What is filled, then what is cut out of it.
type Drawing = (&'static [Shape], &'static [Shape]);

fn drawing(icon: Icon) -> Drawing {
    use Shape::{Arc, Disc, Polygon};
    match icon {
        // A kettlebell.
        Icon::Weight => (
            &[
                Polygon(&[[0.24, 0.42], [0.76, 0.42], [0.93, 0.90], [0.07, 0.90]]),
                Arc([0.5, 0.30], 0.17, 0.065, 0.0, 1.0),
            ],
            &[],
        ),
        Icon::Power => (
            &[Polygon(&[
                [0.60, 0.04],
                [0.16, 0.56],
                [0.45, 0.56],
                [0.36, 0.96],
                [0.84, 0.40],
                [0.54, 0.40],
            ])],
            &[],
        ),
        Icon::Heat => (
            &[
                Polygon(&[
                    [0.50, 0.03],
                    [0.64, 0.24],
                    [0.70, 0.36],
                    [0.78, 0.30],
                    [0.88, 0.52],
                    [0.86, 0.72],
                    [0.14, 0.72],
                    [0.13, 0.54],
                    [0.25, 0.32],
                    [0.40, 0.22],
                ]),
                Disc([0.5, 0.64], 0.365),
            ],
            &[
                Disc([0.5, 0.75], 0.15),
                Polygon(&[[0.50, 0.42], [0.63, 0.68], [0.37, 0.68]]),
            ],
        ),
        Icon::Pencil => (
            &[
                Polygon(&[[0.70, 0.08], [0.92, 0.30], [0.36, 0.86], [0.14, 0.64]]),
                Polygon(&[[0.10, 0.70], [0.30, 0.90], [0.05, 0.95]]),
            ],
            &[Polygon(&[
                [0.58, 0.16],
                [0.62, 0.12],
                [0.88, 0.38],
                [0.84, 0.42],
            ])],
        ),
        Icon::Undo => (
            &[
                Arc([0.52, 0.56], 0.29, 0.075, 0.5, 1.18),
                Polygon(&[[0.02, 0.56], [0.44, 0.56], [0.23, 0.84]]),
            ],
            &[],
        ),
        Icon::Redo => (
            &[
                Arc([0.48, 0.56], 0.29, 0.075, 0.32, 1.0),
                Polygon(&[[0.98, 0.56], [0.56, 0.56], [0.77, 0.84]]),
            ],
            &[],
        ),
        Icon::Dice => (
            &[Polygon(&[
                [0.14, 0.08],
                [0.86, 0.08],
                [0.92, 0.14],
                [0.92, 0.86],
                [0.86, 0.92],
                [0.14, 0.92],
                [0.08, 0.86],
                [0.08, 0.14],
            ])],
            &[
                Disc([0.29, 0.29], 0.085),
                Disc([0.71, 0.29], 0.085),
                Disc([0.5, 0.5], 0.085),
                Disc([0.29, 0.71], 0.085),
                Disc([0.71, 0.71], 0.085),
            ],
        ),
        Icon::Trash => (
            &[
                Polygon(&[[0.18, 0.30], [0.82, 0.30], [0.76, 0.95], [0.24, 0.95]]),
                Polygon(&[[0.10, 0.14], [0.90, 0.14], [0.90, 0.24], [0.10, 0.24]]),
                Polygon(&[[0.38, 0.04], [0.62, 0.04], [0.62, 0.16], [0.38, 0.16]]),
            ],
            &[
                Polygon(&[[0.36, 0.40], [0.43, 0.40], [0.44, 0.85], [0.38, 0.85]]),
                Polygon(&[[0.57, 0.40], [0.64, 0.40], [0.62, 0.85], [0.56, 0.85]]),
            ],
        ),
        Icon::Copy => (
            &[
                Polygon(&[
                    [0.08, 0.06],
                    [0.64, 0.06],
                    [0.64, 0.22],
                    [0.24, 0.22],
                    [0.24, 0.72],
                    [0.08, 0.72],
                ]),
                Polygon(&[[0.34, 0.30], [0.92, 0.30], [0.92, 0.95], [0.34, 0.95]]),
            ],
            &[],
        ),
        Icon::Lock => (
            &[
                Polygon(&[[0.16, 0.44], [0.84, 0.44], [0.84, 0.94], [0.16, 0.94]]),
                Arc([0.5, 0.40], 0.21, 0.07, 0.5, 1.0),
                Polygon(&[[0.22, 0.38], [0.36, 0.38], [0.36, 0.48], [0.22, 0.48]]),
                Polygon(&[[0.64, 0.38], [0.78, 0.38], [0.78, 0.48], [0.64, 0.48]]),
            ],
            &[
                Disc([0.5, 0.63], 0.075),
                Polygon(&[[0.46, 0.64], [0.54, 0.64], [0.56, 0.82], [0.44, 0.82]]),
            ],
        ),
        Icon::Warning => (
            &[Polygon(&[[0.50, 0.05], [0.98, 0.92], [0.02, 0.92]])],
            &[
                Polygon(&[[0.44, 0.34], [0.56, 0.34], [0.54, 0.64], [0.46, 0.64]]),
                Disc([0.5, 0.76], 0.055),
            ],
        ),
    }
}

/// Coverage of each pixel, 0 to 255.
fn rasterize(icon: Icon) -> Vec<u8> {
    let (fill, cut) = drawing(icon);
    let step = 1.0 / (SIZE * SAMPLES) as f32;
    let hit = |x: usize, y: usize| {
        let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) * step;
        fill.iter().any(|s| s.contains(p)) && !cut.iter().any(|s| s.contains(p))
    };
    let mut pixels = Vec::with_capacity(SIZE * SIZE);
    for y in 0..SIZE {
        for x in 0..SIZE {
            let covered = (0..SAMPLES * SAMPLES)
                .filter(|i| hit(x * SAMPLES + i % SAMPLES, y * SAMPLES + i / SAMPLES))
                .count();
            pixels.push((covered * 255 / (SAMPLES * SAMPLES)) as u8);
        }
    }
    pixels
}

/// The finished images.
#[derive(Resource)]
pub struct Icons([Handle<Image>; Icon::ALL.len()]);

impl FromWorld for Icons {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(Icon::ALL.map(|icon| images.add(stencil(SIZE, SIZE, &rasterize(icon)))))
    }
}

impl Icons {
    /// An icon `size` design pixels large.
    pub fn node(&self, icon: Icon, size: f32, tint: Color) -> impl Bundle + use<> {
        (
            ImageNode {
                image: self.0[icon as usize].clone(),
                color: tint,
                ..default()
            },
            Node {
                width: px(size),
                height: px(size),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        )
    }
}

/// A white image with this coverage as its opacity.
pub fn stencil(width: usize, height: usize, coverage: &[u8]) -> Image {
    let data = coverage.iter().flat_map(|a| [255, 255, 255, *a]).collect();
    Image::new(
        Extent3d {
            width: width as u32,
            height: height as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// A white image, as opaque as `cover` says. It is asked with points from 0 to 1.
pub fn drawn(width: u32, height: u32, cover: impl Fn(Vec2) -> f32) -> Image {
    const FINE: u32 = 4;
    let size = Vec2::new(width as f32, height as f32);
    let coverage: Vec<u8> = (0..width * height)
        .map(|i| {
            let corner = Vec2::new((i % width) as f32, (i / width) as f32);
            let sum: f32 = (0..FINE * FINE)
                .map(|k| {
                    let within = Vec2::new((k % FINE) as f32, (k / FINE) as f32);
                    cover((corner + (within + 0.5) / FINE as f32) / size)
                })
                .sum();
            (sum / (FINE * FINE) as f32 * 255.0) as u8
        })
        .collect();
    stencil(width as usize, height as usize, &coverage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_is_a_shape_and_not_a_square() {
        for icon in Icon::ALL {
            let pixels = rasterize(icon);
            let ink = pixels.iter().map(|p| f32::from(*p)).sum::<f32>() / 255.0;
            let share = ink / (SIZE * SIZE) as f32;
            assert!((0.12..0.80).contains(&share), "{icon:?} {share}");
        }
    }
}
