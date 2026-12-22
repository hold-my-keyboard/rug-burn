//! How levels of detail are kept on disk, next to the generated textures.

use crate::cache;
use crate::mesh::MeshData;
use bevy::prelude::*;

/// Bump when the way levels are made changes, so old cache files are not used any more.
const VERSION: u32 = 3;

/// The levels 1 and up of `mesh`, from the cache when they are there, else made by `make` and kept.
pub(super) fn cached(
    mesh: &MeshData,
    count: usize,
    make: impl FnOnce() -> Vec<MeshData>,
) -> Vec<MeshData> {
    let key = key(mesh, count);
    cache::load(&key)
        .and_then(|bytes| decode(&bytes, count - 1))
        .unwrap_or_else(|| {
            let chain = make();
            cache::store(&key, &encode(&chain));
            chain
        })
}

fn key(mesh: &MeshData, count: usize) -> String {
    let mut hasher = blake3::Hasher::new();
    let mut bytes = Vec::with_capacity(mesh.positions.len() * 32 + mesh.indices.len() * 4);
    write_mesh(&mut bytes, mesh);
    hasher.update(&bytes);
    format!("lods:{VERSION}:{count}:{}", hasher.finalize().to_hex())
}

fn encode(levels: &[MeshData]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for level in levels {
        write_mesh(&mut bytes, level);
    }
    bytes
}

fn write_mesh(bytes: &mut Vec<u8>, mesh: &MeshData) {
    bytes.extend_from_slice(&(mesh.positions.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&(mesh.indices.len() as u32).to_le_bytes());
    for p in &mesh.positions {
        p.to_array()
            .iter()
            .for_each(|v| bytes.extend_from_slice(&v.to_le_bytes()));
    }
    for n in &mesh.normals {
        n.to_array()
            .iter()
            .for_each(|v| bytes.extend_from_slice(&v.to_le_bytes()));
    }
    for uv in &mesh.uvs {
        uv.to_array()
            .iter()
            .for_each(|v| bytes.extend_from_slice(&v.to_le_bytes()));
    }
    mesh.indices
        .iter()
        .for_each(|i| bytes.extend_from_slice(&i.to_le_bytes()));
}

/// The levels written by [`encode`], or `None` for anything that is not exactly `levels` of them.
fn decode(bytes: &[u8], levels: usize) -> Option<Vec<MeshData>> {
    let mut rest = bytes;
    let mut out = Vec::with_capacity(levels);
    for _ in 0..levels {
        let vertices = take_u32(&mut rest)? as usize;
        let indices = take_u32(&mut rest)? as usize;
        // 8 floats per vertex and one index per entry; refuse sizes the data cannot hold.
        let needed = vertices
            .checked_mul(32)?
            .checked_add(indices.checked_mul(4)?)?;
        if rest.len() < needed || !indices.is_multiple_of(3) {
            return None;
        }
        let positions = (0..vertices)
            .map(|_| take_vec3(&mut rest))
            .collect::<Option<_>>()?;
        let normals = (0..vertices)
            .map(|_| take_vec3(&mut rest))
            .collect::<Option<_>>()?;
        let uvs = (0..vertices)
            .map(|_| Some(Vec2::new(take_f32(&mut rest)?, take_f32(&mut rest)?)))
            .collect::<Option<_>>()?;
        let indices = (0..indices)
            .map(|_| take_u32(&mut rest))
            .collect::<Option<Vec<u32>>>()?;
        if indices.iter().any(|&i| i as usize >= vertices) {
            return None;
        }
        let mesh = MeshData {
            positions,
            normals,
            uvs,
            indices,
        };
        out.push(mesh);
    }
    rest.is_empty().then_some(out)
}

fn take_u32(bytes: &mut &[u8]) -> Option<u32> {
    let (head, tail) = bytes.split_first_chunk::<4>()?;
    *bytes = tail;
    Some(u32::from_le_bytes(*head))
}

fn take_f32(bytes: &mut &[u8]) -> Option<f32> {
    take_u32(bytes).map(f32::from_bits)
}

fn take_vec3(bytes: &mut &[u8]) -> Option<Vec3> {
    Some(Vec3::new(
        take_f32(bytes)?,
        take_f32(bytes)?,
        take_f32(bytes)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::rounded_box;

    fn chain() -> Vec<MeshData> {
        let mesh = rounded_box(Vec3::new(2.0, 1.0, 1.5), 0.3, 8);
        super::super::levels_uncached(&mesh, 3)[1..].to_vec()
    }

    #[test]
    fn the_disk_format_round_trips_and_rejects_damage() {
        let chain = chain();
        let bytes = encode(&chain);
        let back = decode(&bytes, 2).expect("own output decodes");
        assert_eq!(back.len(), 2);
        assert_eq!(back[1].indices, chain[1].indices);
        assert_eq!(back[1].positions, chain[1].positions);
        assert_eq!(back[0].uvs, chain[0].uvs);
        assert!(decode(&bytes, 1).is_none(), "trailing data");
        assert!(decode(&bytes, 3).is_none(), "missing level");
        assert!(decode(&bytes[..bytes.len() - 5], 2).is_none(), "cut off");
        let mut wild = bytes.clone();
        let at = wild.len() - 4;
        wild[at..].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(decode(&wild, 2).is_none(), "index out of range");
        assert!(decode(&[], 1).is_none());
    }
}
