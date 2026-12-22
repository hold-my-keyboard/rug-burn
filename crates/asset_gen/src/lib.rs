//! Everything you can see that is not drawn by a shader: meshes, UVs and textures.
//!
//! Three sources, one result type ([`mesh::MeshData`]):
//! * generators in Rust for things made of boards, tubes and patterns (furniture, track, books,
//!   bricks, tyres),
//! * models built by scripted Blender (`tools/blender`) for sculpted things (vehicles, sneakers,
//!   bedding), loaded by [`model`],
//! * textures synthesised in code and kept in the disk [`cache`].

pub mod cache;
pub mod catalog;
pub mod flipbook;
pub mod furniture;
pub mod garage;
pub mod look;
pub mod mesh;
pub mod model;
pub mod pad;
pub mod piece;
pub mod prints;
pub mod simplify;
pub mod soft;
pub mod surface;
pub mod sweep;
pub mod tactical;
pub mod textures;
pub mod toys;
pub mod weapons;
pub mod wheels;

use std::path::{Path, PathBuf};

pub mod prelude {
    pub use crate::look::{BaseLook, MaterialClass, kind_look, look};
    pub use crate::mesh::{MeshData, hexahedron, lathe, rounded_box};
    pub use crate::model::{ModelData, ModelNode, ModelPrimitive, load_glb};
    pub use crate::piece::{Detail, Piece, PiecePart, Solid, SolidShape};
    pub use crate::surface::{Surface, SurfaceKind};
}

/// The assets in the workspace this program was built from. A release does not know that folder: it
/// would name a place on the computer of whoever built it (`tools/game release` sets the variable).
const WORKSPACE_ASSETS: Option<&str> = if option_env!("GAME_RELEASE").is_some() {
    None
} else {
    Some(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"))
};

/// The folder with `models/` in it: `$BEVY_ASSET_ROOT/assets`, next to the executable, or the
/// workspace while developing. Where nothing is found it is the place next to the executable, so that
/// a message about it helps.
pub fn assets_dir() -> PathBuf {
    let root = std::env::var_os("BEVY_ASSET_ROOT").map(PathBuf::from);
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    choose_assets(root, program, WORKSPACE_ASSETS.map(PathBuf::from))
}

/// `root` is what the caller asked for, `program` the folder of the executable.
fn choose_assets(
    root: Option<PathBuf>,
    program: Option<PathBuf>,
    workspace: Option<PathBuf>,
) -> PathBuf {
    if let Some(root) = root {
        return root.join("assets");
    }
    let beside = program.unwrap_or_default().join("assets");
    if beside.is_dir() {
        return beside;
    }
    workspace.filter(|p| p.is_dir()).unwrap_or(beside)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_looks_beside_the_program_and_nowhere_else() {
        let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        // Beside the program of a release lies `assets`; the workspace itself has that shape too.
        let release = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let nowhere = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        assert_eq!(
            choose_assets(None, Some(release.clone()), None),
            release.join("assets")
        );
        // Missing files are looked for beside the program, that is what the message will say.
        assert_eq!(
            choose_assets(None, Some(nowhere.clone()), None),
            nowhere.join("assets")
        );
        assert_eq!(
            choose_assets(None, Some(nowhere.clone()), Some(workspace.clone())),
            workspace
        );
        assert_eq!(
            choose_assets(Some(release.clone()), Some(nowhere), Some(workspace)),
            release.join("assets")
        );
    }
}
