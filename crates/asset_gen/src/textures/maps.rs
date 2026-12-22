//! The material model every recipe fills in, and what comes out of it.
//!
//! A recipe describes a surface by **one height field** (in centimetres) plus colour, roughness,
//! metallic and occlusion that it paints on top. The normal map is computed from the height, so
//! relief and shading always agree, and crevices darken by the same height field.

use super::fields;
use rayon::prelude::*;

/// Everything known about one texel while a recipe paints.
#[derive(Clone, Copy, Debug)]
pub struct Texel {
    /// Linear colour of the material itself, before any tint.
    pub albedo: [f32; 3],
    /// 1 where the surface colour tints this texel fully, 0 where the print keeps its own colour.
    pub mask: f32,
    /// Height of the surface in centimetres (only differences matter).
    pub height: f32,
    /// Perceptual roughness.
    pub rough: f32,
    pub metal: f32,
    /// Occlusion the recipe knows about (gaps, folds); crevices in the height field add to it.
    pub ao: f32,
}

impl Default for Texel {
    fn default() -> Self {
        Self {
            albedo: [0.5; 3],
            mask: 0.0,
            height: 0.0,
            rough: 0.5,
            metal: 0.0,
            ao: 1.0,
        }
    }
}

/// Where a texel is.
#[derive(Clone, Copy, Debug)]
pub struct Pos {
    pub x: usize,
    pub y: usize,
    /// Centre of the texel in centimetres from the tile corner.
    pub u: f32,
    pub v: f32,
}

/// The unfinished maps of one surface.
#[derive(Clone, Debug)]
pub struct Maps {
    /// Edge length in texels.
    pub n: usize,
    /// Edge length of the tile in centimetres.
    pub tile: f32,
    pub texels: Vec<Texel>,
    /// How much the height field tilts the normals: 1 is true to scale, more is a boost for relief
    /// that would otherwise be too small to catch light at this resolution.
    pub relief: f32,
    /// Hand the height field to the renderer for parallax (rug, knit, plush).
    pub deep: bool,
    /// Occlusion from the height field: `(radius in cm, strength)` for every scale that matters.
    pub cavities: Vec<(f32, f32)>,
    /// Distances in centimetres after which a woven pattern repeats, the finest first. Smaller
    /// versions of the picture lose each of them before it gets too fine to be shown, see
    /// [`mips::chain`](super::mips::chain).
    pub threads: Vec<f32>,
    /// The relief is so fine and shallow that a normal map of half the size shows all of it.
    pub faint: bool,
}

impl Maps {
    pub fn new(n: usize, tile: f32) -> Self {
        Self {
            n,
            tile,
            texels: vec![Texel::default(); n * n],
            relief: 1.0,
            deep: false,
            cavities: vec![(0.2, 0.6)],
            threads: Vec::new(),
            faint: false,
        }
    }

    /// Centimetres per texel.
    pub fn px(&self) -> f32 {
        self.tile / self.n as f32
    }

    /// Computes every texel independently, in parallel.
    pub fn fill(&mut self, f: impl Fn(Pos) -> Texel + Sync) {
        self.update(|p, t| *t = f(p));
    }

    /// Changes every texel in parallel, with access to what is there.
    pub fn update(&mut self, f: impl Fn(Pos, &mut Texel) + Sync) {
        let (n, px) = (self.n, self.px());
        self.texels
            .par_chunks_mut(n)
            .enumerate()
            .for_each(|(y, row)| {
                for (x, t) in row.iter_mut().enumerate() {
                    f(
                        Pos {
                            x,
                            y,
                            u: (x as f32 + 0.5) * px,
                            v: (y as f32 + 0.5) * px,
                        },
                        t,
                    );
                }
            });
    }

    /// The height of every texel.
    pub fn heights(&self) -> Vec<f32> {
        self.channel(|t| t.height)
    }

    /// Any scalar channel as its own field.
    pub fn channel(&self, f: impl Fn(&Texel) -> f32 + Sync + Send) -> Vec<f32> {
        self.texels.par_iter().map(f).collect()
    }

    /// Scales the colour channels so that the mean becomes `target` (linear). Natural materials use
    /// it to agree with `look`, which is what rays and far-away levels of detail show.
    pub fn match_average(&mut self, target: [f32; 3]) {
        let mean = mean3(&self.texels, |t| t.albedo);
        let gain = [0, 1, 2].map(|k| target[k] / mean[k].max(1e-4));
        self.texels.par_iter_mut().for_each(|t| {
            for k in 0..3 {
                t.albedo[k] = (t.albedo[k] * gain[k]).clamp(0.002, 1.0);
            }
        });
    }
}

/// Mean of a colour over many texels. Summed in 64 bits: 16 million small numbers added up in 32 bits
/// are off by several percent.
pub fn mean3<T: Sync>(items: &[T], f: impl Fn(&T) -> [f32; 3] + Sync) -> [f32; 3] {
    let sum = items
        .par_chunks(4096)
        .map(|chunk| {
            chunk.iter().fold([0.0f64; 3], |a, t| {
                let c = f(t);
                [
                    a[0] + f64::from(c[0]),
                    a[1] + f64::from(c[1]),
                    a[2] + f64::from(c[2]),
                ]
            })
        })
        .reduce(|| [0.0; 3], |a, b| [a[0] + b[0], a[1] + b[1], a[2] + b[2]]);
    let count = items.len().max(1) as f64;
    sum.map(|s| (s / count) as f32)
}

/// Final maps of one mip level.
#[derive(Clone, Debug)]
pub struct Level {
    pub n: usize,
    /// Linear colour.
    pub albedo: Vec<[f32; 3]>,
    pub mask: Vec<f32>,
    /// How the surface falls along +x and along the top of the image: the tangent-space normal is
    /// `(x, y, 1)` normalised, OpenGL style.
    pub tilt: Vec<[f32; 2]>,
    pub ao: Vec<f32>,
    pub rough: Vec<f32>,
    pub metal: Vec<f32>,
    /// 0 to 1, 1 = top.
    pub height: Vec<f32>,
}

impl Level {
    /// Unit tangent-space normal of a texel.
    pub fn normal(&self, i: usize) -> [f32; 3] {
        let [x, y] = self.tilt[i];
        let inv = 1.0 / (x * x + y * y + 1.0).sqrt();
        [x * inv, y * inv, inv]
    }
}

/// The biggest level with what is common to all of them.
#[derive(Clone, Debug)]
pub struct Finished {
    pub level: Level,
    /// Height range in centimetres.
    pub depth: f32,
    pub deep: bool,
    /// See [`Maps::threads`], here in texels of the biggest level.
    pub threads: Vec<f32>,
    pub faint: bool,
}

/// Turns the recipe's maps into the final set: normals from height, occlusion from height.
pub fn finish(maps: Maps) -> Finished {
    let n = maps.n;
    let px = maps.px();
    let h = maps.heights();
    let (lo, hi) = fields::range(&h);
    let depth = (hi - lo).max(1e-4);
    let k = maps.relief / px;
    // The surface falls where the height drops. Image rows run down while tangent-space Y runs up,
    // so the sign of the second one flips.
    let tilt = fields::slopes(&h, n)
        .into_par_iter()
        .map(|[dx, dy]| [-dx * k, dy * k])
        .collect();

    let mut ao = maps.channel(|t| t.ao);
    for &(radius_cm, strength) in &maps.cavities {
        let radius = ((radius_cm / px).round() as usize).max(1);
        let cavity = fields::cavity(&h, n, radius);
        ao.par_iter_mut().zip(cavity.par_iter()).for_each(|(a, c)| {
            *a *= 1.0 - strength * (c / radius_cm * 1.5).clamp(0.0, 1.0);
        });
    }

    Finished {
        level: Level {
            n,
            albedo: maps.texels.par_iter().map(|t| t.albedo).collect(),
            mask: maps.channel(|t| t.mask.clamp(0.0, 1.0)),
            tilt,
            ao,
            rough: maps.channel(|t| t.rough.clamp(0.02, 1.0)),
            metal: maps.channel(|t| t.metal.clamp(0.0, 1.0)),
            height: h.par_iter().map(|v| (v - lo) / depth).collect(),
        },
        depth,
        deep: maps.deep,
        threads: maps.threads.iter().map(|cm| cm / px).collect(),
        faint: maps.faint,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bump_tilts_normals_away_from_its_top() {
        let mut m = Maps::new(64, 6.4);
        m.fill(|p| {
            let (dx, dy) = (p.u - 3.2, p.v - 3.2);
            Texel {
                height: 0.3 * (-(dx * dx + dy * dy) / 0.5).exp(),
                ..Texel::default()
            }
        });
        let f = finish(m);
        let at = |x: usize, y: usize| f.level.normal(y * 64 + x);
        // Right of the bump the surface falls to the right, so the normal leans to +x.
        assert!(at(38, 32)[0] > 0.1, "{:?}", at(38, 32));
        assert!(at(26, 32)[0] < -0.1);
        // Below the bump (larger row number) the surface falls toward the bottom of the image,
        // and tangent-space +Y is the top of the image, so the normal leans to -Y.
        assert!(at(32, 38)[1] < -0.1, "{:?}", at(32, 38));
        assert!(at(32, 26)[1] > 0.1);
    }

    #[test]
    fn crevices_are_darker() {
        let mut m = Maps::new(64, 6.4);
        m.fill(|p| Texel {
            height: if (p.u - 3.2).abs() < 0.1 { -0.2 } else { 0.0 },
            ..Texel::default()
        });
        let f = finish(m);
        assert!(f.level.ao[32] < 0.7 && f.level.ao[10] > 0.95);
    }

    #[test]
    fn averages_hold_for_millions_of_texels() {
        let mean = mean3(&vec![[0.33f32, 0.1, 0.05]; 4_000_000], |c| *c);
        assert!((mean[0] - 0.33).abs() < 1e-5 && (mean[2] - 0.05).abs() < 1e-5);
    }
}
