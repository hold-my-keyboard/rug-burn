//! The numbers of a paint job: what the sliders of the paint shop mean to the shader.

use super::{rgb, uniform};
use crate::materials::toy::{DECAL_SLOTS, ToyUniform};
use asset_gen::prelude::*;
use asset_gen::textures::decals::digit_advance;
use bevy::prelude::*;
use core_sim::loadout::{DecalArt, DecalFace, PaintJob, StripePattern};
use std::sync::LazyLock;

/// Half the width of a digit on the sticker sheet. Measuring it means reading the font.
static HALF_DIGIT: LazyLock<f32> = LazyLock::new(digit_advance);

fn srgb(color: [u8; 3]) -> Vec3 {
    let [r, g, b] = color;
    rgb(Color::srgb_u8(r, g, b).to_linear())
}

/// Roughness of the base coat, the layer with the colour and the flakes, for a paint-shop value.
pub fn paint_roughness(job: &PaintJob) -> f32 {
    0.30 + 0.45 * f32::from(job.roughness) / 255.0
}

/// Roughness of the lacquer on top: from wet gloss to matt.
pub fn paint_gloss(job: &PaintJob) -> f32 {
    let r = f32::from(job.roughness) / 255.0;
    0.02 + 0.55 * r * r * r
}

/// Metal in the base coat. Flake is aluminium, and little of it already covers the pigment.
pub fn paint_metallic(job: &PaintJob) -> f32 {
    0.8 * (f32::from(job.flake) / 255.0).sqrt()
}

/// The shader numbers of a painted part. `kind` is `BodyPaint` or `TrimPaint`.
pub fn paint_uniform(kind: SurfaceKind, job: &PaintJob, size: Vec3) -> ToyUniform {
    let part = |byte: u8| f32::from(byte) / 255.0;
    let body = kind == SurfaceKind::BodyPaint;
    let color = if body { job.base } else { job.accent };
    let (_, mut u) = uniform(Surface::tinted(kind, color));
    let stripes = if body {
        StripePattern::ALL
            .iter()
            .position(|p| *p == job.stripes)
            .unwrap_or(0)
    } else {
        0
    };
    u.accent = srgb(job.accent).extend(stripes as f32);
    u.base = Vec4::new(
        paint_roughness(job),
        paint_metallic(job),
        u.base.z,
        part(job.clearcoat),
    );
    u.paint = Vec4::new(
        part(job.flake),
        part(job.weathering),
        f32::from(job.number),
        *HALF_DIGIT,
    );
    u.optics.x = paint_gloss(job);
    u.marks.z *= 0.4 + 2.0 * part(job.weathering);
    u.body = size.max(Vec3::splat(0.1)).extend(0.0);
    if body {
        for (slot, decal) in job.decals.iter().take(DECAL_SLOTS).enumerate() {
            let art = DecalArt::ALL
                .iter()
                .position(|a| *a == decal.art)
                .unwrap_or(0);
            let face = match decal.face {
                DecalFace::Sides => 0.0,
                DecalFace::Top => 1.0,
                DecalFace::Front => 2.0,
                DecalFace::Rear => 3.0,
            };
            u.decals[slot * 3] = Vec4::new(art as f32, face, part(decal.u), part(decal.v));
            let turn = f32::from(decal.turn) / 256.0 * std::f32::consts::TAU;
            u.decals[slot * 3 + 1] = Vec4::new(part(decal.size), turn, 0.0, 0.0);
            u.decals[slot * 3 + 2] = srgb(decal.color).extend(0.0);
        }
    }
    u
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stripes_and_stickers_stay_on_the_body_coat() {
        let job = PaintJob::default();
        let size = Vec3::new(3.0, 2.0, 7.0);
        let body = paint_uniform(SurfaceKind::BodyPaint, &job, size);
        assert_eq!(body.accent.w, 1.0, "rally stripes");
        assert_eq!(body.decals[0].x, 1.0, "a roundel");
        let trim = paint_uniform(SurfaceKind::TrimPaint, &job, size);
        assert_eq!(trim.accent.w, 0.0);
        assert!(trim.decals.iter().all(|d| *d == Vec4::ZERO));
        let flat = paint_uniform(SurfaceKind::BodyPaint, &job, Vec3::ZERO);
        assert!(
            flat.body.min_element() >= 0.0 && flat.body.x > 0.0,
            "no division by zero"
        );
    }
}
