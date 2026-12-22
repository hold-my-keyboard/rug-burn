//! Colour helpers. Everything inside the generators is linear light; files and the albedo texture are
//! sRGB.

/// One sRGB channel in `[0, 1]` to linear light.
#[inline]
pub fn to_linear(c: f32) -> f32 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light to one sRGB channel in `[0, 1]`.
#[inline]
pub fn to_srgb(c: f32) -> f32 {
    let c = c.clamp(0.0, 1.0);
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// A colour written as `0xRRGGBB` (sRGB), as linear light.
pub fn hex(rgb: u32) -> [f32; 3] {
    let [_, r, g, b] = rgb.to_be_bytes();
    [
        to_linear(f32::from(r) / 255.0),
        to_linear(f32::from(g) / 255.0),
        to_linear(f32::from(b) / 255.0),
    ]
}

/// Brightness of a linear colour.
#[inline]
pub fn luma(c: [f32; 3]) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

/// Multiplies a colour by a number.
#[inline]
pub fn scale(c: [f32; 3], k: f32) -> [f32; 3] {
    [c[0] * k, c[1] * k, c[2] * k]
}

/// Multiplies two colours.
#[inline]
pub fn mul(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] * b[0], a[1] * b[1], a[2] * b[2]]
}

/// Sum of two colours.
#[inline]
pub fn add(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// Shifts hue-ish: pushes a colour toward warm (`t > 0`) or cool (`t < 0`) without changing its
/// brightness much. Good for natural variation of wood and paper.
pub fn warm(c: [f32; 3], t: f32) -> [f32; 3] {
    [
        c[0] * (1.0 + 0.12 * t),
        c[1] * (1.0 + 0.02 * t),
        c[2] * (1.0 - 0.14 * t),
    ]
}

/// A colour from hue (turns), saturation and value, in sRGB, returned as linear light.
pub fn hsv(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let i = h.floor();
    let f = h - i;
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i as i32 {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [to_linear(r), to_linear(g), to_linear(b)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn srgb_round_trip() {
        for i in 0..=255 {
            let c = i as f32 / 255.0;
            assert!((to_srgb(to_linear(c)) - c).abs() < 1e-4);
        }
    }

    #[test]
    fn hex_is_linear() {
        let c = hex(0xffffff);
        assert!((c[0] - 1.0).abs() < 1e-5);
        assert!(hex(0x808080)[0] < 0.25);
    }
}
