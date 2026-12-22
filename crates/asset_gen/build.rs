//! Hashes the texture generators, so the disk cache never serves textures made by older code.
//!
//! Every recipe file gets its own hash: changing the rug does not throw away the wood. The shared
//! tools have one hash together.

use std::fmt::Write;
use std::hash::Hasher;
use std::path::{Path, PathBuf};

/// Files next to the tools that cannot change a texture.
const HARMLESS: [&str; 3] = ["mod.rs", "preview.rs", "recipe.rs"];

fn files_in(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.retain(|p| p.is_file());
    files.sort();
    files
}

fn hash(files: &[PathBuf]) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    for file in files {
        hasher.write(&std::fs::read(file).unwrap_or_default());
    }
    hasher.finish()
}

fn main() {
    let textures = Path::new("src/textures");
    let mut tools = files_in(textures);
    tools.retain(|p| {
        p.file_name()
            .is_some_and(|name| HARMLESS.iter().all(|h| name != *h))
    });
    // Only the fonts themselves: a correction in their licence text changes no texture.
    let fonts = files_in(Path::new("../../assets/fonts"));
    tools.extend(
        fonts
            .into_iter()
            .filter(|p| p.extension().is_some_and(|e| e == "ttf")),
    );

    let mut table = String::from("/// Hash of the source of every recipe file.\n");
    let recipes = files_in(&textures.join("recipes"));
    let _ = writeln!(table, "pub const RECIPE_HASHES: &[(&str, u64)] = &[");
    for file in &recipes {
        let stem = file.file_stem().unwrap_or_default().to_string_lossy();
        // `print.rs` is the front door of everything in `print/`.
        let mut parts = vec![file.clone()];
        parts.extend(files_in(&file.with_extension("")));
        let hash = hash(&parts);
        let _ = writeln!(table, "    (\"{stem}\", {hash:#018x}),");
    }
    let _ = writeln!(table, "];");
    let _ = writeln!(table, "/// Hash of the shared tools and fonts.");
    let _ = writeln!(table, "pub const TOOLS_HASH: u64 = {:#018x};", hash(&tools));
    let out = PathBuf::from(std::env::var_os("OUT_DIR").unwrap_or_default());
    std::fs::write(out.join("texture_hashes.rs"), table).expect("OUT_DIR is writable");

    println!("cargo:rerun-if-changed=src/textures");
    println!("cargo:rerun-if-changed=../../assets/fonts");
    println!("cargo:rerun-if-changed=build.rs");
    // The prebuilt block compressor of `intel_tex_2` contains C++ that needs the C++ runtime, which
    // the crate itself does not ask for.
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "linux") {
        println!("cargo:rustc-link-lib=stdc++");
    }
}
