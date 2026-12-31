//! The Blender scripts read the shells from a copy, `tools/blender/contract.json`. With an old copy a new
//! model gets its wheels, lamps or mounts in the wrong places, and nothing else would tell.

use core_sim::shells::SHELLS;
use serde_json::Value;

/// The columns the scripts build from. The others may lag behind without harm.
const MEASURES: [&str; 13] = [
    "slug",
    "size",
    "wheels",
    "steer_degrees",
    "primary_mount",
    "mount_scale",
    "front_mount",
    "rear_mount",
    "rack_mount",
    "turret_limits",
    "headlights",
    "taillights",
    "exhausts",
];

#[test]
fn the_copy_for_blender_has_the_measures_of_the_shells() {
    let file = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../tools/blender/contract.json"
    );
    let table = |text: &str| serde_json::from_str::<Vec<Value>>(text).expect("a list of shells");
    let copy = table(&std::fs::read_to_string(file).expect("the copy"));
    // Through text on both sides, so that the numbers are rounded alike.
    let shells = table(&serde_json::to_string(SHELLS.as_slice()).expect("plain data"));
    assert_eq!(copy.len(), shells.len());
    for (old, new) in copy.iter().zip(&shells) {
        for column in MEASURES {
            assert_eq!(
                old[column], new[column],
                "{column} of {}: write the copy again with `cargo run -q -p core_sim --example dump_contract > \
                 tools/blender/contract.json` and export the model",
                new["slug"]
            );
        }
    }
}
