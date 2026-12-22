//! Counts what the room is made of, and how long building it takes.
//! `cargo run -p arena_bedroom --example stats`.

use arena_bedroom::level::Level;
use asset_gen::prelude::*;
use std::collections::BTreeMap;
use std::time::Instant;

fn main() {
    let start = Instant::now();
    let bare = Level::build(Detail::SolidsOnly);
    println!("solids only: {:.2} s", start.elapsed().as_secs_f32());
    let start = Instant::now();
    let full = Level::build(Detail::Full);
    println!("with meshes: {:.2} s", start.elapsed().as_secs_f32());

    let kind = |s: &Solid| match &s.shape {
        SolidShape::Box { .. } => ("box", 0),
        SolidShape::Cylinder { .. } => ("cylinder", 0),
        SolidShape::Sphere { .. } => ("sphere", 0),
        SolidShape::Hull { points } => ("hull", points.len()),
        SolidShape::Mesh { triangles, .. } => ("mesh", triangles.len()),
    };
    let mut solids: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for solid in &bare.piece.solids {
        let (name, size) = kind(solid);
        let entry = solids.entry(name).or_default();
        entry.0 += 1;
        entry.1 += size;
    }
    println!("{} solids: {solids:?}", bare.piece.solids.len());

    let mut parts: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    let mut looks: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for part in &full.piece.parts {
        let triangles = part.mesh.indices.len() / 3;
        for entry in [
            parts.entry(part.name).or_default(),
            looks.entry(format!("{:?}", part.surface.kind)).or_default(),
        ] {
            entry.0 += 1;
            entry.1 += triangles;
        }
    }
    let count = |all: &BTreeMap<&str, (usize, usize)>| all.values().map(|v| v.1).sum::<usize>();
    println!(
        "{} parts, {} triangles, {} surfaces",
        full.piece.parts.len(),
        count(&parts),
        looks.len()
    );
    let mut order: Vec<_> = parts.into_iter().collect();
    order.sort_by_key(|(_, (_, triangles))| std::cmp::Reverse(*triangles));
    for (name, (count, triangles)) in order.into_iter().take(45) {
        println!("  {triangles:8} triangles in {count:4} of {name}");
    }
    for (name, (count, triangles)) in looks {
        println!("  {name}: {count} parts, {triangles} triangles");
    }

    let mut props: BTreeMap<&str, usize> = BTreeMap::new();
    for prop in &full.props {
        *props.entry(full.toys[prop.toy].name).or_default() += 1;
    }
    println!(
        "{} props of {} kinds: {props:?}",
        full.props.len(),
        full.toys.len()
    );
    let i = &full.info;
    println!(
        "{} nodes, {} links, {} spawns, {} pads, {} zones, {} gates, {} volumes, {} movers",
        i.nav.nodes.len(),
        i.nav.links.len(),
        i.spawns.len(),
        i.pickups.len(),
        i.zones.len(),
        i.checkpoints.len(),
        full.volumes.len(),
        full.movers.len()
    );
}
