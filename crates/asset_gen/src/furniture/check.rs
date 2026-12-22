//! Tests every generated mesh and piece must pass.

use crate::mesh::MeshData;
use crate::piece::Piece;
use bevy::prelude::*;

/// Corners of all triangles.
pub fn triangles(mesh: &MeshData) -> impl Iterator<Item = [usize; 3]> + '_ {
    let (all, _) = mesh.indices.as_chunks::<3>();
    all.iter().map(|t| t.map(|i| i as usize))
}

/// Every triangle must face the way its vertex normals point.
pub fn faces_outward(mesh: &MeshData) -> Result<(), String> {
    for t in triangles(mesh) {
        let [a, b, c] = t.map(|i| mesh.positions[i]);
        let face = (b - a).cross(c - a);
        if face.length() < 1e-5 {
            continue;
        }
        let normal: Vec3 = t.iter().map(|i| mesh.normals[*i]).sum();
        if face.dot(normal) <= 0.0 {
            return Err(format!("inside-out triangle at {a:.2}"));
        }
    }
    Ok(())
}

/// Finite numbers, unit normals, valid indices, outward triangles.
pub fn sound(mesh: &MeshData) -> Result<(), String> {
    let n = mesh.positions.len();
    if mesh.normals.len() != n || mesh.uvs.len() != n {
        return Err("lists of different length".into());
    }
    if let Some(i) = mesh.indices.iter().find(|i| **i as usize >= n) {
        return Err(format!("index {i} of {n}"));
    }
    for ((p, normal), uv) in mesh.positions.iter().zip(&mesh.normals).zip(&mesh.uvs) {
        if !p.is_finite() || !uv.is_finite() {
            return Err(format!("not a number at {p}"));
        }
        if (normal.length() - 1.0).abs() > 0.01 {
            return Err(format!("normal {normal} at {p:.2}"));
        }
    }
    faces_outward(mesh)
}

/// The share of the surface whose texture is stretched or squeezed more than `limit` times.
pub fn stretched_share(mesh: &MeshData, limit: f32) -> f32 {
    let (mut total, mut bad) = (0.0f32, 0.0f32);
    for t in triangles(mesh) {
        let [a, b, c] = t.map(|i| mesh.positions[i]);
        let [ua, ub, uc] = t.map(|i| mesh.uvs[i]);
        let area = (b - a).cross(c - a).length() / 2.0;
        let flat = (ub - ua).perp_dot(uc - ua).abs() / 2.0;
        total += area;
        if area > 1e-6 && (flat < area / limit || flat > area * limit) {
            bad += area;
        }
    }
    if total > 0.0 { bad / total } else { 0.0 }
}

/// Everything about a finished piece that can be checked without looking at it.
pub fn piece_is_sound(piece: &Piece) -> Result<(), String> {
    for part in &piece.parts {
        sound(&part.mesh).map_err(|e| format!("part `{}`: {e}", part.name))?;
        let share = stretched_share(&part.mesh, 3.0);
        if share > 0.12 {
            return Err(format!(
                "part `{}`: {:.0} % of the texture is stretched",
                part.name,
                share * 100.0
            ));
        }
    }
    Ok(())
}
