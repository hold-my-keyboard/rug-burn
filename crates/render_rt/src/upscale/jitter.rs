//! Sub-pixel camera jitter: the sample positions the upscaler turns into extra detail.

use bevy::math::{UVec2, Vec2};

/// Jitter phases for a render scale of 1.0. Lower scales need more, see [`phase_count`].
const BASE_PHASES: f32 = 8.0;
/// More phases than this only delay convergence.
const MAX_PHASES: u32 = 64;
/// Smallest internal size: below this nothing useful can be reconstructed.
pub const MIN_INTERNAL: u32 = 64;

/// The Halton sequence value of `index` (counting from 1) in `base`, in 0..1.
pub fn halton(mut index: u32, base: u32) -> f32 {
    let mut fraction = 1.0;
    let mut result = 0.0;
    while index > 0 {
        fraction /= base as f32;
        result += fraction * (index % base) as f32;
        index /= base;
    }
    result
}

/// How many different jitter offsets are cycled through. The sequence must cover the area of one
/// output pixel with enough samples: the ratio of output to input pixels, squared, times a base
/// count.
pub fn phase_count(scale: f32) -> u32 {
    let scale = scale.clamp(0.25, 1.0);
    ((BASE_PHASES / (scale * scale)).ceil() as u32).clamp(BASE_PHASES as u32, MAX_PHASES)
}

/// Jitter in pixels of the internal image for this frame, in -0.5..0.5, the way Bevy's
/// `TemporalJitter` wants it.
pub fn offset(frame: u32, scale: f32) -> Vec2 {
    let index = frame % phase_count(scale) + 1;
    Vec2::new(halton(index, 2) - 0.5, halton(index, 3) - 0.5)
}

/// How much sharper than the pixels of the finished picture textures are read, in mip levels. The
/// accumulation can hold detail that is finer than a pixel, but not at once: with a whole level, rug and
/// plastic crawled as soon as the camera moved.
const FINER: f32 = 0.5;

/// Texture sharpness bias for the material shaders. Detail finer than one internal pixel is brought
/// back by the accumulation, so textures may be sampled from a sharper level than the pixel size
/// asks for.
pub fn mip_bias(scale: f32) -> f32 {
    scale.clamp(0.25, 1.0).log2() - FINER
}

/// The size of the internal image for a picture size and render scale.
pub fn internal_size(picture: UVec2, scale: f32) -> UVec2 {
    scaled(picture, scale.clamp(0.25, 1.0))
}

/// The size of a picture with this many lines in the shape of the screen. 0 = as large as the screen, and
/// never larger.
pub fn picture_size(screen: UVec2, lines: u32) -> UVec2 {
    if lines == 0 || lines >= screen.y {
        return screen;
    }
    scaled(screen, lines as f32 / screen.y as f32)
}

/// Even, so the sample grid of a pixel pair stays aligned, and never larger than `size`.
fn scaled(size: UVec2, scale: f32) -> UVec2 {
    size.map(|v| {
        let even = ((v as f32 * scale / 2.0).round() as u32) * 2;
        even.clamp(MIN_INTERNAL.min(v), v)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halton_matches_known_values() {
        assert_eq!(halton(1, 2), 0.5);
        assert_eq!(halton(2, 2), 0.25);
        assert_eq!(halton(3, 2), 0.75);
        assert!((halton(1, 3) - 1.0 / 3.0).abs() < 1e-6);
        assert!((halton(2, 3) - 2.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn phases_grow_as_the_image_shrinks() {
        assert_eq!(phase_count(1.0), 8);
        assert_eq!(phase_count(0.67), 18);
        assert_eq!(phase_count(0.5), 32);
        assert_eq!(phase_count(0.25), 64);
    }

    #[test]
    fn offsets_stay_inside_a_pixel_and_cover_it() {
        for scale in [1.0, 0.67, 0.5] {
            let count = phase_count(scale);
            // A grid with two samples per cell must be visited in every cell.
            let side = ((count / 2) as f32).sqrt() as u32;
            let mut cells = std::collections::HashSet::new();
            for frame in 0..count {
                let o = offset(frame, scale);
                assert!(o.x.abs() <= 0.5 && o.y.abs() <= 0.5, "{o:?}");
                cells.insert((
                    ((o.x + 0.5) * side as f32) as u32,
                    ((o.y + 0.5) * side as f32) as u32,
                ));
            }
            assert_eq!(cells.len() as u32, side * side, "scale {scale}");
        }
    }

    #[test]
    fn the_sequence_repeats_after_one_cycle() {
        let count = phase_count(0.67);
        assert_eq!(offset(5, 0.67), offset(5 + count, 0.67));
    }

    #[test]
    fn internal_sizes_are_even_and_bounded() {
        let output = UVec2::new(3840, 2160);
        assert_eq!(internal_size(output, 1.0), output);
        assert_eq!(internal_size(output, 0.5), UVec2::new(1920, 1080));
        let odd = internal_size(UVec2::new(1921, 1081), 0.67);
        assert_eq!(odd.x % 2, 0);
        assert_eq!(odd.y % 2, 0);
        assert!(odd.x <= 1921 && odd.y <= 1081);
        assert_eq!(internal_size(UVec2::new(32, 32), 0.5), UVec2::new(32, 32));
    }

    #[test]
    fn mip_bias_sharpens_more_for_smaller_images() {
        assert!(mip_bias(0.5) < mip_bias(1.0));
        assert!((-1.0..0.0).contains(&mip_bias(1.0)));
        assert!(mip_bias(0.01) >= -3.0);
    }

    #[test]
    fn a_picture_has_the_shape_of_the_screen() {
        let screen = UVec2::new(7680, 2160);
        assert_eq!(picture_size(screen, 0), screen);
        assert_eq!(picture_size(screen, 2160), screen);
        assert_eq!(picture_size(screen, 4320), screen);
        assert_eq!(picture_size(screen, 1440), UVec2::new(5120, 1440));
        // Far fewer lines than the render scale may leave.
        assert_eq!(picture_size(screen, 360), UVec2::new(1280, 360));
    }
}
