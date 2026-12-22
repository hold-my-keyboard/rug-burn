//! A map of where everybody drove, seen from above: the higher, the lighter, trouble in red.

use super::watch::Log;
use bevy::prelude::*;
use image::{Rgb, RgbImage};

/// Half the size of the room with a margin, in units.
const HALF: Vec2 = Vec2::new(250.0, 245.0);
const SCALE: f32 = 2.4;

pub fn tracks(logs: &[Log], path: &str) -> image::ImageResult<()> {
    let size = (HALF * 2.0 * SCALE).as_uvec2();
    let mut picture = RgbImage::from_pixel(size.x, size.y, Rgb([18, 20, 26]));
    let mut points: Vec<(Vec3, bool)> = logs.iter().flat_map(|l| l.tracks.clone()).collect();
    // High roads are painted over low ones.
    points.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.y.total_cmp(&b.0.y)));
    for (at, trouble) in points {
        let place = ((at.xz() + HALF) * SCALE).as_ivec2();
        let height = (at.y / 115.0).clamp(0.0, 1.0);
        let color = if trouble {
            Rgb([255, 40, 30])
        } else {
            // From blue on the floor over green to yellow on top of the furniture.
            let mix = |low: f32, high: f32| (low + (high - low) * height) as u8;
            Rgb([mix(40.0, 255.0), mix(110.0, 220.0), mix(235.0, 60.0)])
        };
        let spread = if trouble { 3 } else { 1 };
        for dx in -spread..=spread {
            for dy in -spread..=spread {
                let (x, y) = (place.x + dx, place.y + dy);
                if x >= 0 && y >= 0 && (x as u32) < size.x && (y as u32) < size.y {
                    picture.put_pixel(x as u32, y as u32, color);
                }
            }
        }
    }
    picture.save(path)
}
