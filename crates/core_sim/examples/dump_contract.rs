//! Writes the vehicle table as JSON for the Blender scripts:
//! `cargo run -p core_sim --example dump_contract > tools/blender/contract.json`

use core_sim::shells::SHELLS;

fn main() {
    println!(
        "{}",
        serde_json::to_string_pretty(&SHELLS.as_slice()).expect("plain data")
    );
}
