//! Draws the room from above into a PNG: height as colour, the road map, spawns, pads, zones and
//! gates on top. `cargo run -p arena_bedroom --example plan -- --out captures/plan.png`.
//!
//! `--top 60` cuts the room at that height, to see the floor under the bed or one level at a time.

use arena_bedroom::level::{Level, world::StaticWorld};
use arena_bedroom::plan::ROOM;
use argh::FromArgs;
use asset_gen::prelude::Detail;
use bevy::prelude::*;
use core_sim::nav::LinkKind;
use image::{Rgb, RgbImage};

/// Top view of the bedroom.
#[derive(FromArgs)]
struct Args {
    /// output file
    #[argh(option, default = "String::from(\"captures/plan.png\")")]
    out: String,
    /// pixels per unit
    #[argh(option, default = "2.0")]
    scale: f32,
    /// highest surface to show
    #[argh(option, default = "245.0")]
    top: f32,
    /// leave out the road map
    #[argh(switch)]
    bare: bool,
}

fn height_colour(y: f32) -> Rgb<u8> {
    // Dark floor, brighter with height, hue turns with every 40 units so levels separate.
    let t = (y / 200.0).clamp(0.0, 1.0);
    let band = ((y / 26.0).floor() as i32).rem_euclid(3);
    let base = [
        [70.0, 90.0, 140.0],
        [90.0, 130.0, 100.0],
        [140.0, 100.0, 90.0],
    ][band as usize];
    let lift = 40.0 + 190.0 * t;
    Rgb([
        (base[0] * 0.4 + lift * 0.6) as u8,
        (base[1] * 0.4 + lift * 0.6) as u8,
        (base[2] * 0.4 + lift * 0.6) as u8,
    ])
}

fn main() {
    let args: Args = argh::from_env();
    let level = Level::build(Detail::SolidsOnly);
    for problem in &level.problems {
        eprintln!("problem: {problem}");
    }
    let world = StaticWorld::new(&level.piece.solids);
    let (x0, z0) = (ROOM.min.x - 20.0, ROOM.min.z - 10.0);
    let (x1, z1) = (ROOM.max.x + 20.0, ROOM.max.z + 80.0);
    let s = args.scale;
    let (w, h) = (((x1 - x0) * s) as u32, ((z1 - z0) * s) as u32);
    let mut img = RgbImage::new(w, h);
    for py in 0..h {
        for px in 0..w {
            let (x, z) = (x0 + px as f32 / s, z0 + py as f32 / s);
            let colour = world
                .ground(x, z, args.top)
                .map_or(Rgb([10, 10, 14]), |(y, _)| height_colour(y));
            img.put_pixel(px, py, colour);
        }
    }
    let to_px = |p: Vec3| ((p.x - x0) * s, (p.z - z0) * s);
    let line = |img: &mut RgbImage, a: Vec3, b: Vec3, c: Rgb<u8>| {
        let (ax, ay) = to_px(a);
        let (bx, by) = to_px(b);
        let n = ((bx - ax).abs().max((by - ay).abs()) as u32).max(1);
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, y) = (ax + (bx - ax) * t, ay + (by - ay) * t);
            if x >= 0.0 && y >= 0.0 && (x as u32) < w && (y as u32) < h {
                img.put_pixel(x as u32, y as u32, c);
            }
        }
    };
    let nav = &level.info.nav;
    if !args.bare {
        for link in &nav.links {
            let (a, b) = (nav.node(link.from).position, nav.node(link.to).position);
            let c = match link.kind {
                LinkKind::Drive => Rgb([255, 255, 255]),
                LinkKind::Ramp => Rgb([255, 200, 0]),
                LinkKind::Jump { .. } => Rgb([255, 60, 255]),
                LinkKind::Drop => Rgb([60, 200, 255]),
                LinkKind::Boost => Rgb([255, 120, 0]),
            };
            line(&mut img, a, b, c);
        }
        for n in &nav.nodes {
            let (px, py) = to_px(n.position);
            for d in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (x, y) = (px as i32 + d.0, py as i32 + d.1);
                if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                    img.put_pixel(x as u32, y as u32, Rgb([255, 40, 40]));
                }
            }
        }
    }
    for sp in &level.info.spawns {
        let d = Vec3::new(-sp.yaw.sin(), 0.0, -sp.yaw.cos()) * 6.0;
        line(&mut img, sp.position, sp.position + d, Rgb([40, 255, 40]));
    }
    for pad in &level.info.pickups {
        let (px, py) = to_px(pad.position);
        for dx in -3..=3 {
            for dy in -3..=3 {
                let (x, y) = (px as i32 + dx, py as i32 + dy);
                if x >= 0 && y >= 0 && (x as u32) < w && (y as u32) < h {
                    img.put_pixel(x as u32, y as u32, Rgb([255, 230, 0]));
                }
            }
        }
    }
    for zone in &level.info.zones {
        let n = 64;
        for i in 0..n {
            let (a0, a1) = (
                i as f32 / n as f32 * std::f32::consts::TAU,
                (i + 1) as f32 / n as f32 * std::f32::consts::TAU,
            );
            let p = |a: f32| zone.position + Vec3::new(a.cos(), 0.0, a.sin()) * zone.radius;
            line(&mut img, p(a0), p(a1), Rgb([80, 120, 255]));
        }
    }
    for (i, gate) in level.info.checkpoints.iter().enumerate() {
        let side = gate.forward.cross(Vec3::Y).normalize_or(Vec3::X) * gate.half_width;
        line(
            &mut img,
            gate.position - side,
            gate.position + side,
            Rgb([255, 0, 200]),
        );
        let _ = i;
    }
    if let Some(folder) = std::path::Path::new(&args.out).parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    img.save(&args.out).expect("write the picture");
    println!(
        "{}: {} solids, {} nav nodes, {} links, {} spawns, {} pads, {} zones, {} gates, {} props",
        args.out,
        level.piece.solids.len(),
        nav.nodes.len(),
        nav.links.len(),
        level.info.spawns.len(),
        level.info.pickups.len(),
        level.info.zones.len(),
        level.info.checkpoints.len(),
        level.props.len(),
    );
}
