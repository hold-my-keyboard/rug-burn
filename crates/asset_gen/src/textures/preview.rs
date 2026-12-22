//! A small software renderer that shows a finished surface under a raking sun and a studio sky. It
//! exists so that textures can be judged, and checked for seams, without the game.

use super::color::to_srgb;
use super::maps::{Finished, Level, mean3};
use super::noise::mix3;
use rayon::prelude::*;

/// An 8-bit RGB picture.
#[derive(Clone, Debug)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<[u8; 3]>,
}

impl Picture {
    pub fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            height,
            rgb: vec![[0; 3]; width * height],
        }
    }

    /// A square picture from a function of the texel index.
    fn of(n: usize, f: impl Fn(usize) -> [f32; 3] + Sync) -> Self {
        Self {
            width: n,
            height: n,
            rgb: (0..n * n)
                .into_par_iter()
                .map(|i| f(i).map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8))
                .collect(),
        }
    }

    /// Copies `other` into this picture at a position.
    pub fn blit(&mut self, other: &Self, x0: usize, y0: usize) {
        for y in 0..other.height.min(self.height.saturating_sub(y0)) {
            for x in 0..other.width.min(self.width.saturating_sub(x0)) {
                self.rgb[(y0 + y) * self.width + x0 + x] = other.rgb[y * other.width + x];
            }
        }
    }

    /// The picture repeated `nx` x `ny` times.
    pub fn tiled(&self, nx: usize, ny: usize) -> Self {
        let mut out = Self::new(self.width * nx, self.height * ny);
        for j in 0..ny {
            for i in 0..nx {
                out.blit(self, i * self.width, j * self.height);
            }
        }
        out
    }

    /// Half size, box filtered, until it is at most `width` wide.
    pub fn shrunk_to(&self, width: usize) -> Self {
        let mut p = self.clone();
        while p.width > width {
            let (w, h) = (p.width / 2, p.height / 2);
            let mut q = Self::new(w, h);
            for y in 0..h {
                for x in 0..w {
                    let mut sum = [0u32; 3];
                    for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                        let c = p.rgb[(2 * y + dy) * p.width + 2 * x + dx];
                        for k in 0..3 {
                            sum[k] += u32::from(c[k]);
                        }
                    }
                    q.rgb[y * w + x] = sum.map(|s| (s / 4) as u8);
                }
            }
            p = q;
        }
        p
    }

    /// A piece of the picture; it wraps around at the edges.
    pub fn crop(&self, x0: usize, y0: usize, w: usize, h: usize) -> Self {
        let mut out = Self::new(w, h);
        for y in 0..h {
            for x in 0..w {
                out.rgb[y * w + x] =
                    self.rgb[(y0 + y) % self.height * self.width + (x0 + x) % self.width];
            }
        }
        out
    }

    /// Draws a scale bar with centimetre steps along the bottom edge.
    pub fn with_ruler(mut self, texels_per_cm: f32) -> Self {
        let thick = (self.height / 100).max(3);
        for y in self.height - thick..self.height {
            for x in 0..self.width {
                let odd = (x as f32 / texels_per_cm) as usize % 2 == 1;
                self.rgb[y * self.width + x] = if odd { [255; 3] } else { [0; 3] };
            }
        }
        self
    }

    /// Writes a PNG.
    pub fn save(&self, path: &std::path::Path) -> Result<(), image::ImageError> {
        let raw: Vec<u8> = self.rgb.iter().flatten().copied().collect();
        image::RgbImage::from_raw(self.width as u32, self.height as u32, raw)
            .expect("size matches")
            .save(path)
    }
}

type Vec3 = [f32; 3];

fn norm(v: Vec3) -> Vec3 {
    let l = dot(v, v).sqrt().max(1e-6);
    v.map(|c| c / l)
}

fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The room as seen along a direction: a bright window up on the left, dim walls, a dark floor.
fn room(d: Vec3) -> Vec3 {
    let up = d[2] * 0.5 + 0.5;
    let window = ((d[0] * -0.5 + d[1] * 0.6 + d[2] * 0.62) - 0.72).max(0.0) * 9.0;
    let wall = 0.1 + 0.35 * up * up;
    [
        wall * 1.02 + window,
        wall + window * 1.05,
        wall * 0.98 + window * 1.15,
    ]
}

/// Everything about one point of a surface that light cares about.
#[derive(Clone, Copy, Debug, Default)]
struct Point {
    base: Vec3,
    tilt: [f32; 2],
    ao: f32,
    rough: f32,
    metal: f32,
    /// 1 in the sun, 0 in the shadow of the surface's own relief.
    sun: f32,
}

/// Light that leaves a point toward `v`. `l` is the direction of the sun.
fn shade(p: &Point, l: Vec3, v: Vec3) -> Vec3 {
    let n = norm([p.tilt[0], p.tilt[1], 1.0]);
    let h = norm([l[0] + v[0], l[1] + v[1], l[2] + v[2]]);
    let alpha = (p.rough * p.rough).max(0.012);
    let (nl, nh) = (dot(n, l).max(0.0), dot(n, h).max(0.0));
    let (nv, vh) = (dot(n, v).max(0.03), dot(v, h).max(0.0));
    let a2 = alpha * alpha;
    let d = a2 / (std::f32::consts::PI * ((nh * nh) * (a2 - 1.0) + 1.0).powi(2));
    let k = alpha * 0.5;
    let g = 1.0 / (4.0 * (nl * (1.0 - k) + k) * (nv * (1.0 - k) + k));
    let two = 2.0 * dot(n, v);
    let r = norm([two * n[0] - v[0], two * n[1] - v[1], two * n[2] - v[2]]);
    // A rough surface sees an average of the room.
    let sharp = room(r);
    let mirror = mix3(sharp, [0.42, 0.43, 0.45], (p.rough * 1.25).min(1.0));
    let sky_light = 0.32 * p.ao * (0.75 + 0.25 * n[2]);
    let sun = [2.0, 1.86, 1.66];
    let mut out = [0.0; 3];
    for k in 0..3 {
        let f0 = 0.04 + (p.base[k] - 0.04) * p.metal;
        let fresnel = f0 + (1.0 - f0) * (1.0 - vh).powi(5);
        let grazing = f0 + ((1.0 - p.rough).max(f0) - f0) * (1.0 - nv).powi(5);
        let diffuse = p.base[k] * (1.0 - p.metal);
        out[k] = diffuse * (nl * p.sun * sun[k] / 1.6 + sky_light)
            + (fresnel * d * g).min(8.0) * nl * p.sun * sun[k]
            + grazing * mirror[k] * p.ao;
    }
    out
}

fn film(c: Vec3) -> Vec3 {
    c.map(|v| to_srgb(v * 0.9 / (1.0 + 0.22 * v)))
}

/// Direction of the sun: from the upper left, `height` 0 is raking, 1 is steep.
fn sun(height: f32) -> Vec3 {
    norm([-0.62, 0.5, height])
}

/// 1 where the sun reaches the texel, 0 where other parts of the relief are in the way.
fn sunlit(level: &Level, depth_texels: f32, l: Vec3, x: usize, y: usize) -> f32 {
    if depth_texels < 1.5 {
        return 1.0;
    }
    let n = level.n;
    let flat = (l[0] * l[0] + l[1] * l[1]).sqrt();
    let rise = l[2] / flat / depth_texels;
    let start = level.height[y * n + x];
    let mut open = 1.0f32;
    let mut t = 1.5;
    while start + t * rise < 1.0 {
        let sx = (x as f32 + l[0] / flat * t).round() as isize;
        let sy = (y as f32 - l[1] / flat * t).round() as isize;
        let at = sy.rem_euclid(n as isize) as usize * n + sx.rem_euclid(n as isize) as usize;
        let over = (level.height[at] - (start + t * rise)) * depth_texels;
        // Penumbra: the further away the edge, the softer.
        open = open.min((1.0 - over / (0.35 + 0.05 * t)).clamp(0.0, 1.0));
        if open <= 0.0 {
            break;
        }
        t *= 1.18;
    }
    open
}

fn point(level: &Level, i: usize, tint: Vec3) -> Point {
    let m = level.mask[i];
    Point {
        base: [0, 1, 2].map(|k| level.albedo[i][k] * (1.0 + (tint[k] - 1.0) * m)),
        tilt: level.tilt[i],
        ao: level.ao[i],
        rough: level.rough[i],
        metal: level.metal[i],
        sun: 1.0,
    }
}

/// The surface from straight above. `tint` is applied where the mask says so.
pub fn lit(f: &Finished, tile: f32, tint: Vec3, light_height: f32) -> Picture {
    let level = &f.level;
    let n = level.n;
    let l = sun(light_height);
    let depth_texels = f.depth / tile * n as f32;
    Picture::of(n, |i| {
        let mut p = point(level, i, tint);
        p.sun = sunlit(level, depth_texels, l, i % n, i / n);
        film(shade(&p, l, [0.0, 0.0, 1.0]))
    })
}

/// How the camera of [`ground_view`] stands. Lengths in centimetres.
#[derive(Clone, Copy, Debug)]
pub struct Eye {
    pub height: f32,
    /// Radians below the horizon.
    pub pitch: f32,
    /// Vertical field of view in radians.
    pub fov: f32,
}

/// The surface as a floor seen from a camera close above it, filtered like a graphics card does.
/// `levels` is the mip chain.
pub fn ground_view(
    levels: &[Level],
    depth: f32,
    tile: f32,
    tint: Vec3,
    light_height: f32,
    eye: Eye,
    size: (usize, usize),
) -> Picture {
    const GRID: usize = 4;
    let (w, h) = size;
    let l = sun(light_height);
    let tan = (eye.fov * 0.5).tan();
    let (sin, cos) = eye.pitch.sin_cos();
    let n = levels[0].n as f32;
    let texel_at = |sx: f32, sy: f32| -> Option<(f32, f32, f32, Vec3)> {
        let x = (sx / w as f32 * 2.0 - 1.0) * tan * w as f32 / h as f32;
        let y = (1.0 - sy / h as f32 * 2.0) * tan;
        // Camera space (right, up, forward) to the ground: x right, y ahead, z up.
        let d = norm([x, cos + y * sin, y * cos - sin]);
        (d[2] < -0.02).then(|| {
            let t = eye.height / -d[2];
            (d[0] * t, d[1] * t, t, d.map(|c| -c))
        })
    };
    let mut out = Picture::new(w, h);
    out.rgb.par_iter_mut().enumerate().for_each(|(i, rgb)| {
        let (px, py) = ((i % w) as f32, (i / w) as f32);
        let mut sum = [0.0f32; 3];
        for s in 0..GRID * GRID {
            let sx = px + ((s % GRID) as f32 + 0.5) / GRID as f32;
            let sy = py + ((s / GRID) as f32 + 0.5) / GRID as f32;
            let color = match texel_at(sx, sy) {
                Some((x, y, t, v)) => {
                    // Texels one pixel covers across the view; the samples take care of the length.
                    let footprint = t * 2.0 * tan / h as f32 / tile * n;
                    let lod = (footprint * 0.7).max(1.0).log2() as usize;
                    let level = &levels[lod.min(levels.len() - 1)];
                    let m = level.n as f32;
                    let (tx, ty) = (x / tile * m, -y / tile * m);
                    let (ix, iy) = (tx.floor(), ty.floor());
                    let (fx, fy) = (tx - ix, ty - iy);
                    let wrap = |v: f32| (v as isize).rem_euclid(level.n as isize) as usize;
                    let mut c = [0.0; 3];
                    for (cx, cy, weight) in [
                        (0.0, 0.0, (1.0 - fx) * (1.0 - fy)),
                        (1.0, 0.0, fx * (1.0 - fy)),
                        (0.0, 1.0, (1.0 - fx) * fy),
                        (1.0, 1.0, fx * fy),
                    ] {
                        let (qx, qy) = (wrap(ix + cx), wrap(iy + cy));
                        let mut p = point(level, qy * level.n + qx, tint);
                        p.sun = sunlit(level, depth / tile * m, l, qx, qy);
                        let s = shade(&p, l, v);
                        c = [0, 1, 2].map(|k| c[k] + s[k] * weight);
                    }
                    c
                }
                None => [0.5, 0.52, 0.55],
            };
            sum = [0, 1, 2].map(|k| sum[k] + color[k]);
        }
        *rgb = film(sum.map(|c| c / (GRID * GRID) as f32))
            .map(|c| (c.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
    });
    out
}

/// Plain albedo (with the tint applied) as a picture.
pub fn albedo(level: &Level, tint: Vec3) -> Picture {
    Picture::of(level.n, |i| point(level, i, tint).base.map(to_srgb))
}

/// The normal map the way an image editor shows it.
pub fn normals(level: &Level) -> Picture {
    Picture::of(level.n, |i| level.normal(i).map(|c| c * 0.5 + 0.5))
}

/// Occlusion in red, roughness in green, metallic in blue: exactly the packed map.
pub fn orm(level: &Level) -> Picture {
    Picture::of(level.n, |i| [level.ao[i], level.rough[i], level.metal[i]])
}

/// Height as grey.
pub fn height(level: &Level) -> Picture {
    Picture::of(level.n, |i| [level.height[i]; 3])
}

/// Mean colour, and mean roughness, metallic and mask of a level, for checks against `look`.
#[derive(Clone, Copy, Debug)]
pub struct Averages {
    pub albedo: Vec3,
    pub roughness: f32,
    pub metallic: f32,
    pub mask: f32,
}

/// Averages in linear light.
pub fn averages(level: &Level) -> Averages {
    let mean = |v: &[f32]| mean3(v, |x| [*x; 3])[0];
    Averages {
        albedo: mean3(&level.albedo, |c| *c),
        roughness: mean(&level.rough),
        metallic: mean(&level.metal),
        mask: mean(&level.mask),
    }
}

/// The sticker atlas as the game draws it: shapes white with a red outline on blue paint.
pub fn decals() -> Picture {
    let side = (super::decals::CELLS * super::decals::CELL_PX) as usize;
    let atlas = super::decals::pixels();
    // Twice as big, so the edges show how sharp they are between texels.
    let n = side * 2;
    let field: Vec<f32> = atlas.iter().map(|v| f32::from(*v) / 255.0).collect();
    Picture::of(n, |i| {
        let (x, y) = ((i % n) as f32 * 0.5 - 0.25, (i / n) as f32 * 0.5 - 0.25);
        let d = super::fields::sample(&field, side, x, y);
        // One pixel wide edges.
        let edge =
            |at: f32| ((d - at) * super::decals::SPREAD_PX * 2.0 * 2.0 + 0.5).clamp(0.0, 1.0);
        let back = mix3([0.02, 0.1, 0.35], [0.6, 0.02, 0.02], edge(0.22));
        mix3(back, [0.9, 0.88, 0.82], edge(0.5)).map(super::color::to_srgb)
    })
}
