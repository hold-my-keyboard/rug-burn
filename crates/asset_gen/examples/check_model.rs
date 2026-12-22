//! Loads models the way the game does and prints what is in them:
//! `cargo run -p asset_gen --example check_model -- assets/models/vehicles/*.glb`
//! Exits with an error if a file does not load (unknown material slot, missing normals, ...).

use asset_gen::prelude::*;
use std::collections::BTreeMap;

fn main() {
    let mut failed = false;
    for path in std::env::args().skip(1) {
        let model = match load_glb(&path) {
            Ok(model) => model,
            Err(error) => {
                println!("FAIL {error}");
                failed = true;
                continue;
            }
        };
        let Some((lo, hi)) = model.bounds() else {
            println!("FAIL {path}: empty");
            failed = true;
            continue;
        };
        let size = hi - lo;
        println!("{path}");
        println!(
            "  size x {:.2}  y {:.2}  z {:.2}   min {lo:.2}  max {hi:.2}",
            size.x, size.y, size.z
        );
        let levels = model.nodes.iter().map(|n| n.lods.len()).max().unwrap_or(0);
        let counts: Vec<_> = (0..levels).map(|l| model.triangle_count(l)).collect();
        println!("  triangles per level {counts:?}");
        let mut slots: BTreeMap<String, usize> = BTreeMap::new();
        for (index, node) in model.nodes.iter().enumerate() {
            let at = model.global(index).translation;
            let tris: usize = node
                .lods
                .first()
                .map_or(0, |l| l.iter().map(|p| p.mesh.triangle_count()).sum());
            println!(
                "  {:<28} at {at:.2}  levels {}  triangles {tris}",
                node.name,
                node.lods.len()
            );
            for p in node.lods.iter().flatten() {
                let flat = p.mesh.uvs.iter().all(|uv| *uv == p.mesh.uvs[0]);
                if flat {
                    println!("    warning: no UVs on a `{}` part", p.surface.kind.name());
                }
            }
            for p in node.lods.first().into_iter().flatten() {
                *slots.entry(p.surface.kind.name().to_owned()).or_default() +=
                    p.mesh.triangle_count();
            }
        }
        println!("  materials {slots:?}");
        for solid in &model.solids {
            let kind = match &solid.shape {
                SolidShape::Hull { points } => format!("hull of {} points", points.len()),
                SolidShape::Mesh { triangles, .. } => {
                    format!("{} exact triangles", triangles.len())
                }
                other => format!("{other:?}"),
            };
            println!("  solid: {kind}, {:?}", solid.ground);
        }
    }
    if failed {
        std::process::exit(1);
    }
}
