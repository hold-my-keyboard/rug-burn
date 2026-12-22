//! Puts `assets/audio` into one file for a release: `tools/game pack-audio [--no-music]`.

use std::path::Path;
use std::process::ExitCode;

fn main() -> ExitCode {
    let (options, files): (Vec<String>, Vec<String>) =
        std::env::args().skip(1).partition(|a| a.starts_with("--"));
    let music = options.is_empty();
    let ([folder, out], true) = (&files[..], music || options == ["--no-music"]) else {
        eprintln!("usage: pack FOLDER FILE [--no-music]");
        return ExitCode::FAILURE;
    };
    match sound_files::write_pack(Path::new(folder), Path::new(out), music) {
        Ok(size) => {
            println!("{out}: {:.1} MB", size as f64 / 1e6);
            ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}");
            ExitCode::FAILURE
        }
    }
}
