//! Ink on paper, card and tin: shared by everything that is printed.

use super::canvas::Canvas;
use super::maps::Texel;
use super::noise::{mix, mix3};

/// How a printed layer sits on what is under it.
#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub rough: f32,
    pub metal: f32,
    /// Thickness in centimetres.
    pub thick: f32,
    /// How much of the colour under it shows through, 0 = none.
    pub sheer: f32,
}

impl Ink {
    /// Prints the colour of a sheet at a texel. `cover` below 1 lets the ink break up.
    pub fn print(&self, t: &mut Texel, sheet: &Canvas, x: usize, y: usize, cover: f32) {
        let [r, g, b, a] = sheet.ink(x, y);
        let a = a * cover;
        if a <= 0.0 {
            return;
        }
        let through = |ink: f32, stock: f32| mix(ink, ink * stock, self.sheer);
        let color = [
            through(r, t.albedo[0]),
            through(g, t.albedo[1]),
            through(b, t.albedo[2]),
        ];
        t.albedo = mix3(t.albedo, color, a);
        t.rough = mix(t.rough, self.rough, a);
        t.metal = mix(t.metal, self.metal, a);
        t.height += self.thick * a;
        // Ink keeps its own colour whatever the paper is tinted with.
        t.mask *= 1.0 - a;
    }
}
