//! Compares what one sees with what stops a car: invisible walls, and things one drives through.
//! `BEVY_ASSET_ROOT=$PWD cargo run --profile play -p arena_bedroom --example walls`
//!
//! From every place on a grid that a car can get to, on the floor and on the furniture, rays go out at the height
//! of a car body, once against the solids and once against everything visible. An invisible wall is a spot where a
//! solid stops the ray and nothing visible is around it at that height; a ghost is the opposite. Loose toys and
//! hanging clothes are not in here, they are not part of the level's piece.

use arena_bedroom::level::{Level, world::StaticWorld, world::solid_collider};
use argh::FromArgs;
use asset_gen::piece::{PiecePart, Solid, SolidShape};
use asset_gen::prelude::Detail;
use avian3d::prelude::{Collider, SimpleCollider};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

/// Invisible walls and ghosts.
#[derive(FromArgs)]
struct Args {
    /// distance between the places
    #[argh(option, default = "7.0")]
    step: f32,
    /// how far picture and solid may lie apart
    #[argh(option, default = "2.5")]
    off: f32,
    /// how many places of each kind are printed
    #[argh(option, default = "80")]
    lines: usize,
}

/// Heights above the ground: a bumper, and the roof of a low car.
const HEIGHTS: [f32; 2] = [1.3, 2.3];
const DIRECTIONS: usize = 24;
const REACH: f32 = 70.0;
/// Findings closer together than this are one.
const CLUSTER: f32 = 14.0;

struct Shape {
    collider: Collider,
    at: Transform,
    lo: Vec3,
    hi: Vec3,
    name: String,
    /// Only a skin, without an inside.
    skin: bool,
}

fn shape(solid: &Solid, name: String) -> Option<Shape> {
    let mut collider = solid_collider(solid)?;
    collider.set_scale(solid.transform.scale, 10);
    let aabb = collider.aabb(solid.transform.translation, solid.transform.rotation, 0.0);
    Some(Shape {
        collider,
        at: solid.transform,
        lo: aabb.min,
        hi: aabb.max,
        name,
        skin: matches!(solid.shape, SolidShape::Mesh { .. }),
    })
}

fn seen(part: &PiecePart) -> Option<Shape> {
    let solid = Solid {
        shape: SolidShape::Mesh {
            positions: part.mesh.positions.clone(),
            triangles: part.mesh.indices.as_chunks::<3>().0.to_vec(),
        },
        transform: part.transform,
        ground: GroundSurface::Hardwood,
    };
    shape(&solid, format!("{} ({:?})", part.name, part.surface.kind))
}

fn cast(shapes: &[Shape], from: Vec3, along: Vec3) -> Option<(f32, &Shape)> {
    let end = from + along * REACH;
    let (lo, hi) = (from.min(end), from.max(end));
    shapes
        .iter()
        .filter(|s| s.lo.cmple(hi).all() && s.hi.cmpge(lo).all())
        .filter_map(|s| {
            s.collider
                .cast_ray(s.at.translation, s.at.rotation, from, along, REACH, !s.skin)
                .map(|(d, _)| (d, s))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
}

/// Whether nothing of these shapes is around a point at its own height, in no direction.
fn open_here(shapes: &[Shape], point: Vec3, along: Vec3, off: f32) -> bool {
    let from = point - along * 0.1;
    (0..8).all(|k| {
        let (sin, cos) = (k as f32 / 8.0 * TAU).sin_cos();
        cast(shapes, from, Vec3::new(sin, 0.0, cos)).is_none_or(|(d, _)| d > off)
    })
}

#[derive(Default)]
struct Finding {
    count: usize,
    at: Vec3,
    from: Vec3,
    name: String,
    lo: Vec3,
    hi: Vec3,
}

fn main() {
    let args: Args = argh::from_env();
    let level = Level::build(Detail::Full);
    let world = StaticWorld::new(&level.piece.solids);
    let solids: Vec<Shape> = level
        .piece
        .solids
        .iter()
        .filter_map(|s| {
            let kind = match &s.shape {
                SolidShape::Box { half } => {
                    format!("box {:.1}", (*half * 2.0 * s.transform.scale))
                }
                SolidShape::Cylinder { radius, height } => {
                    format!("cylinder {radius:.1} x {height:.1}")
                }
                SolidShape::Sphere { radius } => format!("ball {radius:.1}"),
                SolidShape::Hull { points } => format!("hull of {}", points.len()),
                SolidShape::Mesh { triangles, .. } => format!("mesh of {}", triangles.len()),
            };
            shape(s, format!("{kind} at {:.1}", s.transform.translation))
        })
        .collect();
    let picture: Vec<Shape> = level.piece.parts.iter().filter_map(seen).collect();
    println!("{} solids, {} visible parts", solids.len(), picture.len());

    let (lo, hi) = (level.info.bounds_min, level.info.bounds_max);
    let mut places = Vec::new();
    let columns = ((hi - lo) / args.step).ceil().as_ivec3();
    for i in 0..columns.x {
        for k in 0..columns.z {
            let (x, z) = (lo.x + i as f32 * args.step, lo.z + k as f32 * args.step);
            // Every level a car can stand on, from the top down.
            let mut top = 130.0;
            while let Some((y, _)) = world.ground(x, z, top) {
                let at = Vec3::new(x, y, z);
                if y > -1.0 && !world.blocked(at, 2.0) {
                    places.push(at);
                }
                top = y - 1.5;
                if top < 0.5 {
                    break;
                }
            }
        }
    }
    // Only places a car can get to: near a node of the road map.
    let nodes = &level.info.nav.nodes;
    places.retain(|p| {
        nodes
            .iter()
            .any(|n| n.position.distance(*p) < 30.0 && (n.position.y - p.y).abs() < 8.0)
    });
    println!("{} places", places.len());

    let mut walls: BTreeMap<[i32; 3], Finding> = BTreeMap::new();
    let mut ghosts: BTreeMap<[i32; 3], Finding> = BTreeMap::new();
    for place in &places {
        for height in HEIGHTS {
            let from = *place + Vec3::Y * height;
            for k in 0..DIRECTIONS {
                let (sin, cos) = (k as f32 / DIRECTIONS as f32 * TAU).sin_cos();
                let along = Vec3::new(sin, 0.0, cos);
                let (stop, sight) = (cast(&solids, from, along), cast(&picture, from, along));
                let (far_stop, far_sight) =
                    (stop.map_or(REACH, |h| h.0), sight.map_or(REACH, |h| h.0));
                let (book, other, hit) = if far_stop + args.off < far_sight {
                    (&mut walls, &picture, stop)
                } else if far_sight + args.off < far_stop {
                    (&mut ghosts, &solids, sight)
                } else {
                    continue;
                };
                let Some((distance, what)) = hit else {
                    continue;
                };
                let at = from + along * distance;
                if !open_here(other, at, along, args.off) {
                    continue;
                }
                let key = (at / CLUSTER).round().to_array().map(|v| v as i32);
                let found = book.entry(key).or_insert_with(|| Finding {
                    at,
                    from,
                    name: what.name.clone(),
                    lo: at,
                    hi: at,
                    ..default()
                });
                found.count += 1;
                found.lo = found.lo.min(at);
                found.hi = found.hi.max(at);
            }
        }
    }
    for (title, book) in [
        (
            "INVISIBLE WALLS: this solid stops the car, nothing visible is there",
            &walls,
        ),
        ("GHOSTS: the car drives through this visible thing", &ghosts),
    ] {
        let mut list: Vec<&Finding> = book.values().collect();
        list.sort_by_key(|f| std::cmp::Reverse(f.count));
        println!("\n== {title}: {} places", list.len());
        for f in list.iter().take(args.lines) {
            println!(
                "{:4} rays | x {:.0} to {:.0}, y {:.1} to {:.1}, z {:.0} to {:.0} | for example at {:.1} seen from {:.1} | {}",
                f.count, f.lo.x, f.hi.x, f.lo.y, f.hi.y, f.lo.z, f.hi.z, f.at, f.from, f.name
            );
        }
    }
}
