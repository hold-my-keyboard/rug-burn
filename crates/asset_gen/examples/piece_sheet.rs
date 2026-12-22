//! Draws pieces of the catalog to a PNG with no window and no GPU: flat colours, one sun and a sky.
//! It cannot show textures or ray-traced light, only shape, size and how parts meet, which is what
//! most mistakes are.
//!
//! ```text
//! cargo run -p asset_gen --example piece_sheet -- dresser captures/dresser.png
//! cargo run -p asset_gen --example piece_sheet -- dresser out.png "x,y,z:tx,ty,tz:fov" ...
//! ```
//!
//! With no view given it draws six: four diagonals, the top and one at car height.

use asset_gen::catalog;
use asset_gen::furniture::bounds;
use asset_gen::look::look;
use asset_gen::piece::Detail;
use bevy::prelude::*;
use image::{Rgb, RgbImage};

const WIDTH: u32 = 800;
const HEIGHT: u32 = 520;
const SAMPLES: u32 = 2;

struct View {
    eye: Vec3,
    target: Vec3,
    fov: f32,
}

struct Target {
    color: Vec<Vec3>,
    depth: Vec<f32>,
    w: usize,
    h: usize,
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(name), Some(out)) = (args.first(), args.get(1)) else {
        eprintln!(
            "usage: piece_sheet NAME OUT.png [view...]  (names: {:?})",
            catalog::names()
        );
        std::process::exit(2);
    };
    let started = std::time::Instant::now();
    // Running gear has too many versions for the catalog: `wheels:big_gulch:knobby`.
    let gear = asset_gen::wheels::preview(name).map(|model| model.piece(Detail::Full));
    let Some(piece) = gear.or_else(|| catalog::find(name).map(|e| (e.build)(Detail::Full))) else {
        eprintln!("no piece called {name}; there are {:?}", catalog::names());
        std::process::exit(2);
    };
    let triangles: usize = piece.parts.iter().map(|p| p.mesh.triangle_count()).sum();
    println!(
        "{name}: {} parts, {triangles} triangles, {} solids, built in {:.0} ms",
        piece.parts.len(),
        piece.solids.len(),
        started.elapsed().as_secs_f32() * 1000.0
    );
    let (lo, hi) = bounds(&piece).unwrap_or((Vec3::NEG_ONE, Vec3::ONE));
    println!("bounds {lo:.1} to {hi:.1}, size {:.1}", hi - lo);
    let views: Vec<View> = if args.len() > 2 {
        args[2..].iter().filter_map(|a| parse_view(a)).collect()
    } else {
        default_views(lo, hi)
    };
    let columns = if views.len() > 3 {
        3
    } else {
        views.len().max(1) as u32
    };
    let rows = (views.len() as u32).div_ceil(columns);
    let mut sheet = RgbImage::new(columns * WIDTH, rows * HEIGHT);
    for (i, view) in views.iter().enumerate() {
        let image = draw(&piece, view);
        let (cx, cy) = (i as u32 % columns, i as u32 / columns);
        for (x, y, pixel) in image.enumerate_pixels() {
            sheet.put_pixel(cx * WIDTH + x, cy * HEIGHT + y, *pixel);
        }
    }
    if let Some(folder) = std::path::Path::new(out).parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    sheet.save(out).expect("cannot write the picture");
    println!("wrote {out}");
}

fn parse_view(text: &str) -> Option<View> {
    let mut parts = text.split(':');
    let vector = |s: &str| {
        let v: Vec<f32> = s.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        <[f32; 3]>::try_from(v).ok().map(Vec3::from)
    };
    Some(View {
        eye: vector(parts.next()?)?,
        target: vector(parts.next()?)?,
        fov: parts
            .next()
            .and_then(|f| f.parse::<f32>().ok())
            .unwrap_or(40.0)
            .to_radians(),
    })
}

fn default_views(lo: Vec3, hi: Vec3) -> Vec<View> {
    let center = (lo + hi) / 2.0;
    let size = hi - lo;
    let radius = size.length() / 2.0;
    let fov = 38f32.to_radians();
    let distance = radius / (fov / 2.0).tan() * 1.05;
    let around = |direction: Vec3, up: f32| View {
        eye: center + Vec3::new(direction.x, up, direction.z).normalize() * distance,
        target: center,
        fov,
    };
    let car = |direction: Vec3| {
        let flat = Vec3::new(direction.x, 0.0, direction.z).normalize();
        View {
            eye: Vec3::new(center.x, lo.y + 4.5, center.z)
                + flat * (size.max_element() * 0.9 + 14.0),
            target: Vec3::new(center.x, lo.y + size.y * 0.35, center.z),
            fov: 55f32.to_radians(),
        }
    };
    vec![
        around(Vec3::new(1.0, 0.0, -1.0), 0.75),
        around(Vec3::new(-1.0, 0.0, -1.0), 0.75),
        around(Vec3::new(-1.0, 0.0, 1.0), 0.75),
        around(Vec3::new(1.0, 0.0, 1.0), 0.75),
        View {
            eye: center + Vec3::new(0.0, distance, 0.001),
            target: center,
            fov,
        },
        car(Vec3::new(0.7, 0.0, -1.0)),
    ]
}

fn draw(piece: &asset_gen::piece::Piece, view: &View) -> RgbImage {
    let (w, h) = ((WIDTH * SAMPLES) as usize, (HEIGHT * SAMPLES) as usize);
    let mut target = Target {
        color: vec![Vec3::ZERO; w * h],
        depth: vec![f32::INFINITY; w * h],
        w,
        h,
    };
    for (pixel, color) in target.color.iter_mut().enumerate() {
        // A sky that gets lighter toward the horizon.
        let t = (pixel / w) as f32 / h as f32;
        *color = Vec3::new(0.16, 0.2, 0.26).lerp(Vec3::new(0.34, 0.37, 0.42), t);
    }
    let up = if (view.target - view.eye).normalize().dot(Vec3::Y).abs() > 0.999 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let camera = Transform::from_translation(view.eye)
        .looking_at(view.target, up)
        .to_matrix()
        .inverse();
    let lens = Vec2::new(
        1.0 / ((view.fov / 2.0).tan() * WIDTH as f32 / HEIGHT as f32),
        1.0 / (view.fov / 2.0).tan(),
    );
    let sun = Vec3::new(-0.45, -0.8, 0.4).normalize();
    for part in &piece.parts {
        let base = look(part.surface);
        let color = Vec3::new(base.color.red, base.color.green, base.color.blue);
        let glow = base.emission > 0.0;
        let model = part.transform.to_matrix();
        let normal_matrix = Mat3::from_mat4(model).inverse().transpose();
        let mesh = &part.mesh;
        for t in mesh.indices.as_chunks::<3>().0 {
            let corner = |i: u32| {
                let p = model.transform_point3(mesh.positions[i as usize]);
                let n = (normal_matrix * mesh.normals[i as usize]).normalize_or_zero();
                (camera.transform_point3(p), n, p)
            };
            let tri = [corner(t[0]), corner(t[1]), corner(t[2])];
            raster(&mut target, &tri, lens, |normal, position| {
                let facing = (view.eye - position).normalize_or_zero();
                let n = if normal.dot(facing) < 0.0 {
                    -normal
                } else {
                    normal
                };
                let diffuse = n.dot(-sun).max(0.0);
                let sky = 0.5 + 0.5 * n.y;
                let light = 0.16 + 0.95 * diffuse + 0.42 * sky * sky;
                let lit = if glow { color * 2.5 } else { color * light };
                let spec = if base.roughness < 0.5 {
                    let half = (facing - sun).normalize_or_zero();
                    n.dot(half).max(0.0).powf(40.0) * (1.0 - base.roughness) * 0.5
                } else {
                    0.0
                };
                lit + Vec3::splat(spec)
            });
        }
    }
    let mut out = RgbImage::new(WIDTH, HEIGHT);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let mut sum = Vec3::ZERO;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let i = ((y * SAMPLES + sy) as usize) * w + (x * SAMPLES + sx) as usize;
                    sum += target.color[i];
                }
            }
            let linear = sum / (SAMPLES * SAMPLES) as f32;
            let encode =
                |c: f32| ((c / (1.0 + c * 0.35)).clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
            out.put_pixel(
                x,
                y,
                Rgb([encode(linear.x), encode(linear.y), encode(linear.z)]),
            );
        }
    }
    out
}

/// Position in the camera's frame (it looks down `-Z`), normal and position in the world.
type Vertex = (Vec3, Vec3, Vec3);

/// Fills one triangle, clipped against the near plane.
fn raster(target: &mut Target, tri: &[Vertex; 3], lens: Vec2, shade: impl Fn(Vec3, Vec3) -> Vec3) {
    const NEAR: f32 = 0.2;
    let mut polygon: Vec<Vertex> = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b) = (tri[i], tri[(i + 1) % 3]);
        let (da, db) = (-a.0.z - NEAR, -b.0.z - NEAR);
        if da >= 0.0 {
            polygon.push(a);
        }
        if (da >= 0.0) != (db >= 0.0) {
            let t = da / (da - db);
            polygon.push((a.0.lerp(b.0, t), a.1.lerp(b.1, t), a.2.lerp(b.2, t)));
        }
    }
    for k in 1..polygon.len().saturating_sub(1) {
        fill(
            target,
            &[polygon[0], polygon[k], polygon[k + 1]],
            lens,
            &shade,
        );
    }
}

fn fill(target: &mut Target, tri: &[Vertex; 3], lens: Vec2, shade: &impl Fn(Vec3, Vec3) -> Vec3) {
    let screen: Vec<Vec3> = tri
        .iter()
        .map(|(view, _, _)| {
            let depth = -view.z;
            let ndc = Vec2::new(view.x / depth * lens.x, view.y / depth * lens.y);
            Vec3::new(
                (ndc.x * 0.5 + 0.5) * target.w as f32,
                (0.5 - ndc.y * 0.5) * target.h as f32,
                depth,
            )
        })
        .collect();
    let area = (screen[1].x - screen[0].x) * (screen[2].y - screen[0].y)
        - (screen[2].x - screen[0].x) * (screen[1].y - screen[0].y);
    if area.abs() < 1e-9 {
        return;
    }
    let min_x = screen
        .iter()
        .map(|s| s.x)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as usize;
    let max_x =
        (screen.iter().map(|s| s.x).fold(f32::MIN, f32::max).ceil() as usize).min(target.w - 1);
    let min_y = screen
        .iter()
        .map(|s| s.y)
        .fold(f32::MAX, f32::min)
        .floor()
        .max(0.0) as usize;
    let max_y =
        (screen.iter().map(|s| s.y).fold(f32::MIN, f32::max).ceil() as usize).min(target.h - 1);
    if min_x > max_x || min_y > max_y {
        return;
    }
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
            let edge = |a: Vec3, b: Vec3| (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x);
            let w = [
                edge(screen[1], screen[2]) / area,
                edge(screen[2], screen[0]) / area,
                edge(screen[0], screen[1]) / area,
            ];
            if w.iter().any(|v| *v < 0.0) {
                continue;
            }
            // Perspective-correct weights.
            let inv: Vec<f32> = (0..3).map(|i| w[i] / screen[i].z).collect();
            let sum: f32 = inv.iter().sum();
            let depth = 1.0 / sum;
            let index = y * target.w + x;
            if depth >= target.depth[index] {
                continue;
            }
            let mix =
                |f: &dyn Fn(usize) -> Vec3| (f(0) * inv[0] + f(1) * inv[1] + f(2) * inv[2]) / sum;
            let normal = mix(&|i| tri[i].1).normalize_or_zero();
            let position = mix(&|i| tri[i].2);
            target.depth[index] = depth;
            target.color[index] = shade(normal, position);
        }
    }
}
