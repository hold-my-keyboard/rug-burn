//! Writes pieces of the catalog as .glb files, for the game's viewer, Blender or `check_model`:
//!
//! ```text
//! cargo run -p asset_gen --example export_piece -- captures/pieces letter_block track_tour
//! tools/game shot out.png --scene viewer --model $PWD/captures/pieces/letter_block.glb
//! ```
//!
//! Set `GAME_TURN` to turn the pieces by that many degrees first: the viewer's turntable moves on by 0.48
//! degrees per frame.

use asset_gen::catalog;
use asset_gen::prelude::*;
use bevy::prelude::*;

/// Numbers from the glTF specification.
const FLOAT: u32 = 5126;
const UNSIGNED_INT: u32 = 5125;
const VERTICES: u32 = 34962;
const INDICES: u32 = 34963;

#[derive(Default)]
struct Glb {
    bin: Vec<u8>,
    views: Vec<String>,
    accessors: Vec<String>,
    meshes: Vec<String>,
    nodes: Vec<String>,
    materials: Vec<String>,
}

impl Glb {
    /// Adds an array and returns the number of its accessor.
    fn array(
        &mut self,
        bytes: &[u8],
        target: u32,
        component: u32,
        kind: &str,
        more: &str,
    ) -> usize {
        let (width, size) = match kind {
            "VEC3" => (3, 12),
            "VEC2" => (2, 8),
            _ => (1, 4),
        };
        debug_assert_eq!(size, width * 4);
        self.views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{},"target":{target}}}"#,
            self.bin.len(),
            bytes.len()
        ));
        self.bin.extend(bytes);
        self.accessors.push(format!(
            r#"{{"bufferView":{},"componentType":{component},"count":{},"type":"{kind}"{more}}}"#,
            self.views.len() - 1,
            bytes.len() / size
        ));
        self.accessors.len() - 1
    }

    fn material(&mut self, surface: Surface) -> usize {
        let [r, g, b] = surface.color;
        let entry = format!(
            r#"{{"name":"{}#{r:02x}{g:02x}{b:02x}"}}"#,
            surface.kind.name()
        );
        let known = self.materials.iter().position(|m| *m == entry);
        known.unwrap_or_else(|| {
            self.materials.push(entry);
            self.materials.len() - 1
        })
    }

    fn part(&mut self, part: &PiecePart, turn: Transform) {
        let mesh = &part.mesh;
        let Some((lo, hi)) = mesh.bounds() else {
            return;
        };
        let floats = |v: &mut dyn Iterator<Item = f32>| -> Vec<u8> {
            v.flat_map(f32::to_le_bytes).collect()
        };
        let range = format!(
            r#","min":[{},{},{}],"max":[{},{},{}]"#,
            lo.x, lo.y, lo.z, hi.x, hi.y, hi.z
        );
        let positions = floats(&mut mesh.positions.iter().flat_map(|p| p.to_array()));
        let normals = floats(&mut mesh.normals.iter().flat_map(|p| p.to_array()));
        let uvs = floats(&mut mesh.uvs.iter().flat_map(|p| p.to_array()));
        let indices: Vec<u8> = mesh.indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        let p = self.array(&positions, VERTICES, FLOAT, "VEC3", &range);
        let n = self.array(&normals, VERTICES, FLOAT, "VEC3", "");
        let u = self.array(&uvs, VERTICES, FLOAT, "VEC2", "");
        let i = self.array(&indices, INDICES, UNSIGNED_INT, "SCALAR", "");
        let material = self.material(part.surface);
        self.meshes.push(format!(
            r#"{{"primitives":[{{"attributes":{{"POSITION":{p},"NORMAL":{n},"TEXCOORD_0":{u}}},"indices":{i},"material":{material}}}]}}"#
        ));
        let at = turn * part.transform;
        let (t, r, s) = (at.translation, at.rotation, at.scale);
        self.nodes.push(format!(
            r#"{{"name":"{}_{}","mesh":{},"translation":[{},{},{}],"rotation":[{},{},{},{}],"scale":[{},{},{}]}}"#,
            part.name,
            self.nodes.len(),
            self.meshes.len() - 1,
            t.x, t.y, t.z, r.x, r.y, r.z, r.w, s.x, s.y, s.z
        ));
    }

    fn bytes(&self) -> Vec<u8> {
        let roots: Vec<String> = (0..self.nodes.len()).map(|i| i.to_string()).collect();
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[{}]}}],"nodes":[{}],"meshes":[{}],"materials":[{}],"accessors":[{}],"bufferViews":[{}],"buffers":[{{"byteLength":{}}}]}}"#,
            roots.join(","),
            self.nodes.join(","),
            self.meshes.join(","),
            self.materials.join(","),
            self.accessors.join(","),
            self.views.join(","),
            self.bin.len()
        );
        while !json.len().is_multiple_of(4) {
            json.push(' ');
        }
        let mut out = Vec::new();
        out.extend(b"glTF");
        let total = 12 + 8 + json.len() + 8 + self.bin.len();
        for number in [2, total as u32, json.len() as u32] {
            out.extend(number.to_le_bytes());
        }
        out.extend(b"JSON");
        out.extend(json.as_bytes());
        out.extend((self.bin.len() as u32).to_le_bytes());
        out.extend(b"BIN\0");
        out.extend(&self.bin);
        out
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let Some(folder) = args.next() else {
        eprintln!(
            "usage: export_piece FOLDER NAME...  (names: {:?})",
            catalog::names()
        );
        std::process::exit(2);
    };
    let degrees: f32 = std::env::var("GAME_TURN")
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or(0.0);
    let turn = Transform::from_rotation(Quat::from_rotation_y(degrees.to_radians()));
    std::fs::create_dir_all(&folder).expect("cannot make the folder");
    for name in args {
        let Some(entry) = catalog::find(&name) else {
            eprintln!("no piece called {name}; there are {:?}", catalog::names());
            std::process::exit(2);
        };
        let started = std::time::Instant::now();
        let piece = (entry.build)(Detail::Full);
        let ms = started.elapsed().as_secs_f32() * 1000.0;
        let mut glb = Glb::default();
        for part in &piece.parts {
            glb.part(part, turn);
        }
        let path = format!("{folder}/{name}.glb");
        std::fs::write(&path, glb.bytes()).expect("cannot write the file");
        let triangles: usize = piece.parts.iter().map(|p| p.mesh.triangle_count()).sum();
        println!(
            "{path}: {} parts, {triangles} triangles, {} solids, built in {ms:.1} ms",
            piece.parts.len(),
            piece.solids.len()
        );
    }
}
