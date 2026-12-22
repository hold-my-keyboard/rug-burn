//! Names what is at a place in the room: every visible part, every solid and every loose toy within a few units.
//! `BEVY_ASSET_ROOT=$PWD cargo run --profile play -p arena_bedroom --example whatis -- 187,11.7,-8 79,1.2,-44`

use arena_bedroom::level::{Level, world::solid_collider};
use argh::FromArgs;
use asset_gen::piece::{PiecePart, Solid, SolidShape};
use asset_gen::prelude::Detail;
use avian3d::prelude::SimpleCollider;
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::collections::BTreeMap;

/// What is where.
#[derive(FromArgs)]
struct Args {
    /// how far around each place
    #[argh(option, default = "4.0")]
    reach: f32,
    /// places as x,y,z
    #[argh(positional)]
    places: Vec<String>,
}

fn bounds(solid: &Solid) -> Option<(Vec3, Vec3)> {
    let mut collider = solid_collider(solid)?;
    collider.set_scale(solid.transform.scale, 10);
    let aabb = collider.aabb(solid.transform.translation, solid.transform.rotation, 0.0);
    Some((aabb.min, aabb.max))
}

fn seen(part: &PiecePart) -> Option<(Vec3, Vec3)> {
    let mut points = part
        .mesh
        .positions
        .iter()
        .map(|p| part.transform.transform_point(*p));
    let first = points.next()?;
    Some(points.fold((first, first), |(lo, hi), p| (lo.min(p), hi.max(p))))
}

fn main() {
    let args: Args = argh::from_env();
    let level = Level::build(Detail::Full);
    let parts: Vec<_> = level
        .piece
        .parts
        .iter()
        .filter_map(|p| Some((format!("{} ({:?})", p.name, p.surface.kind), seen(p)?)))
        .collect();
    let solids: Vec<_> = level
        .piece
        .solids
        .iter()
        .filter_map(|s| {
            let kind = match &s.shape {
                SolidShape::Box { .. } => "box",
                SolidShape::Cylinder { .. } => "cylinder",
                SolidShape::Sphere { .. } => "ball",
                SolidShape::Hull { .. } => "hull",
                SolidShape::Mesh { .. } => "mesh",
            };
            let _: GroundSurface = s.ground;
            Some((format!("{kind} on {:?}", s.ground), bounds(s)?))
        })
        .collect();
    for place in &args.places {
        let c: Vec<f32> = place
            .split(',')
            .map(|n| n.trim().parse().expect("x,y,z"))
            .collect();
        let at = Vec3::new(c[0], c[1], c[2]);
        println!("== {at}");
        for (what, list) in [("seen", &parts), ("solid", &solids)] {
            let mut found: BTreeMap<String, (usize, Vec3, Vec3)> = BTreeMap::new();
            for (name, (lo, hi)) in list {
                let gap = (*lo - at).max(at - *hi).max(Vec3::ZERO);
                let big = (*hi - *lo).max_element() > 250.0;
                if gap.length() <= args.reach && !big {
                    let e = found.entry(name.clone()).or_insert((0, *lo, *hi));
                    *e = (e.0 + 1, e.1.min(*lo), e.2.max(*hi));
                }
            }
            for (name, (n, lo, hi)) in found {
                println!(
                    "  {what} {n:3} {name:<44} x {:.1}..{:.1}  y {:.1}..{:.1}  z {:.1}..{:.1}",
                    lo.x, hi.x, lo.y, hi.y, lo.z, hi.z
                );
            }
        }
        for prop in &level.props {
            if prop.home.translation.distance(at) < args.reach + 6.0 {
                println!(
                    "  loose {} at {:.1} (group {})",
                    level.toys[prop.toy].name, prop.home.translation, prop.cluster
                );
            }
        }
    }
}
