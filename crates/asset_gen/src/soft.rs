//! Cloth and other sculpted things: bedding, sneakers, socks, jackets, plush.
//!
//! The shapes come from Blender (`tools/blender/soft`, one `.glb` per item in `assets/models/soft`);
//! this module lists them and loads them as arena pieces. [`piece`] is all the arena needs:
//!
//! ```no_run
//! # use asset_gen::{piece::Detail, soft};
//! let bed = soft::piece("bedding", Detail::Full); // origin: BED.base() of the floor plan
//! ```

mod fit;

use crate::model::{ModelData, load_glb};
use crate::piece::{Detail, Piece};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::sync::{Arc, Mutex, OnceLock};

/// Where the origin of an item is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    /// On the ground under the middle, like every other piece.
    Floor,
    /// On the axis of the rail or rod it hangs from; the item extends below. The rail runs along `X`.
    /// Turning the item around `X` makes it swing.
    Rail,
    /// Under the middle of folded clothes in an open drawer, whose front is at `-X`. The drivable top
    /// is [`DRAWER_TOP`] above it; a sleeve hangs over the front board to below the origin.
    Drawer,
}

/// Height of the clothes that fill a drawer. Only their upper layer is modelled, so there is room
/// for a tunnel below.
pub const DRAWER_TOP: f32 = 3.6;

/// One entry of the list.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftItem {
    pub name: &'static str,
    pub anchor: Anchor,
    /// Mass in the units of the vehicle table for things cars push around. `None` for things that
    /// must not move, because their collision shape is hollow or curved.
    pub mass: Option<f32>,
}

const fn still(name: &'static str) -> SoftItem {
    SoftItem {
        name,
        anchor: Anchor::Floor,
        mass: None,
    }
}

const fn loose(name: &'static str, mass: f32) -> SoftItem {
    SoftItem {
        name,
        anchor: Anchor::Floor,
        mass: Some(mass),
    }
}

const fn hung(name: &'static str) -> SoftItem {
    SoftItem {
        name,
        anchor: Anchor::Rail,
        mass: None,
    }
}

const fn folded(name: &'static str) -> SoftItem {
    SoftItem {
        name,
        anchor: Anchor::Drawer,
        mass: None,
    }
}

/// Everything there is. Names ending in a digit are the same thing in another fall of the cloth.
pub const ITEMS: [SoftItem; 49] = [
    // The bed: mattress, sheet, quilt, pillows and the slide down to the floor in one piece.
    still("bedding"),
    hung("bed_skirt"),
    // Shoes. Toes point along -Z.
    still("sneaker_ramp"),
    still("sneaker_side"),
    still("slipper"),
    still("slipper_left"),
    still("slide_sandal"),
    still("flip_flop"),
    still("boot_standing"),
    still("boot_lying"),
    // Socks. Cars enter the tunnel from +Z.
    still("sock_tunnel"),
    still("sock_crumpled"),
    loose("sock_ball", 6.0),
    // The closet. No collision shapes: cars drive through them.
    hung("raincoat_0"),
    hung("raincoat_1"),
    hung("bathrobe_0"),
    hung("bathrobe_1"),
    hung("hoodie_0"),
    hung("hoodie_1"),
    hung("jeans_0"),
    hung("jeans_1"),
    // The dresser: clothes up to the rim of its open drawers, 50.4 wide and 36 or 26 deep, and a
    // trouser leg across the gap between two of them.
    folded("drawer_fill_a"),
    folded("drawer_fill_b"),
    still("drawer_spill"),
    // Plush. The snake and the whale are roads, starting at the tail (+Z).
    still("bear"),
    still("snake"),
    still("whale"),
    // Things that lie around.
    loose("dust_bunny_s", 0.4),
    loose("dust_bunny_m", 1.0),
    loose("dust_bunny_l", 2.5),
    loose("paper_ball", 1.5),
    loose("tissue", 0.8),
    still("backpack"),
    still("cap"),
    still("scarf"),
    still("towel"),
    still("tshirt"),
    still("jeans_floor"),
    hung("jeans_chair"),
    still("playmat"),
    still("octopus"),
    still("rabbit"),
    still("cushion_star"),
    still("cushion_stripe"),
    still("bean_bag"),
    still("laundry_basket"),
    // The window and the lamp.
    hung("curtain_left"),
    hung("curtain_right"),
    still("lamp_shade"),
];

pub fn item(name: &str) -> Option<&'static SoftItem> {
    ITEMS.iter().find(|i| i.name == name)
}

type Loaded = HashMap<String, Option<Arc<ModelData>>>;

/// The model file of an item. Every file is read once and kept, because socks and dust bunnies
/// appear many times. `None`, with one message in the log, if the file is missing or broken.
pub fn model(name: &str) -> Option<Arc<ModelData>> {
    static LOADED: OnceLock<Mutex<Loaded>> = OnceLock::new();
    let mut loaded = LOADED
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|broken| broken.into_inner());
    loaded
        .entry(name.to_owned())
        .or_insert_with(|| {
            let path = crate::assets_dir().join(format!("models/soft/{name}.glb"));
            load_glb(path)
                .map(|mut model| {
                    fit::refit(name, &mut model);
                    Arc::new(model)
                })
                .inspect_err(|e| error!("soft: {e}"))
                .ok()
        })
        .clone()
}

/// An item as an arena piece. Empty if the model cannot be loaded.
pub fn piece(name: &str, detail: Detail) -> Piece {
    model(name).map_or_else(Piece::default, |m| m.piece(detail))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::SolidShape;
    use std::f32::consts::PI;

    fn bounds(name: &str) -> (Vec3, Vec3) {
        model(name)
            .and_then(|m| m.bounds())
            .unwrap_or_else(|| panic!("{name}: no model"))
    }

    #[test]
    fn every_item_loads_and_stands_or_hangs_where_it_should() {
        for item in &ITEMS {
            let piece = piece(item.name, Detail::Full);
            assert!(!piece.parts.is_empty(), "{}: nothing to see", item.name);
            let (lo, hi) = bounds(item.name);
            match item.anchor {
                Anchor::Floor => assert!(
                    lo.y > -0.3 && lo.y < 0.5,
                    "{}: bottom at {}",
                    item.name,
                    lo.y
                ),
                Anchor::Rail => assert!(
                    hi.y < 8.0 && lo.y < -10.0,
                    "{}: hangs from {} to {}",
                    item.name,
                    hi.y,
                    lo.y
                ),
                Anchor::Drawer => assert!(
                    hi.y > DRAWER_TOP - 0.1 && hi.y < DRAWER_TOP + 1.5,
                    "{}: top at {}",
                    item.name,
                    hi.y
                ),
            }
        }
    }

    #[test]
    fn solids_are_the_same_with_and_without_visuals() {
        for item in &ITEMS {
            let full = piece(item.name, Detail::Full);
            let bare = piece(item.name, Detail::SolidsOnly);
            assert!(bare.parts.is_empty());
            assert_eq!(full.solids.len(), bare.solids.len(), "{}", item.name);
        }
    }

    #[test]
    fn things_that_move_have_convex_shapes() {
        for item in ITEMS.iter().filter(|i| i.mass.is_some()) {
            let solids = piece(item.name, Detail::SolidsOnly).solids;
            assert!(!solids.is_empty(), "{}: nothing to push", item.name);
            for solid in solids {
                assert!(
                    !matches!(solid.shape, SolidShape::Mesh { .. }),
                    "{}: exact triangles cannot move",
                    item.name
                );
            }
        }
    }

    /// The ways cars take over soft things: item, then points (x, z) one after the other.
    fn roads() -> Vec<(&'static str, Vec<Vec2>)> {
        let slide =
            |s: f32| Vec2::new(52.0, 44.0) + Vec2::splat(std::f32::consts::FRAC_1_SQRT_2) * s;
        let valley = |z: f32| {
            let t = ((z - 10.0) / 50.0).clamp(0.0, 1.0);
            Vec2::new(
                5.0 * (0.4 - 0.045 * z).sin() + 9.0 * t * t * (3.0 - 2.0 * t),
                z,
            )
        };
        let snake = |z: f32| Vec2::new(18.0 * (-z / 70.0 * PI * 1.25).sin(), z);
        let straight = |x: f32, from: f32, to: f32| vec![Vec2::new(x, from), Vec2::new(x, to)];
        vec![
            ("bedding", vec![slide(-45.0), slide(137.0)]),
            (
                "bedding",
                (0..=30).map(|i| valley(-38.0 + i as f32 * 3.0)).collect(),
            ),
            ("sneaker_ramp", straight(0.0, -18.5, 6.0)),
            ("slide_sandal", straight(0.0, 13.0, -13.0)),
            ("flip_flop", straight(0.0, 12.5, -11.5)),
            (
                "snake",
                (0..=60).map(|i| snake(68.0 - i as f32 * 2.0)).collect(),
            ),
            ("whale", straight(0.0, 34.0, -16.0)),
            ("cap", straight(0.0, -14.5, -6.5)),
            ("scarf", straight(0.0, 48.0, -48.0)),
            ("towel", straight(4.0, 33.0, -31.0)),
        ]
    }

    /// Height of the exact collision shapes under a point, seen from above, among those below `limit`.
    fn top(triangles: &[[Vec3; 3]], at: Vec2, limit: f32) -> Option<f32> {
        triangles
            .iter()
            .filter_map(|[a, b, c]| {
                let (ab, ac, ap) = ((b - a).xz(), (c - a).xz(), at - a.xz());
                let area = ab.perp_dot(ac);
                let (u, v) = (ap.perp_dot(ac) / area, ab.perp_dot(ap) / area);
                let y = a.y + u * (b.y - a.y) + v * (c.y - a.y);
                (area.abs() > 1e-6 && u >= 0.0 && v >= 0.0 && u + v <= 1.0 && y < limit)
                    .then_some(y)
            })
            .reduce(f32::max)
    }

    #[test]
    fn cars_can_climb_the_roads() {
        /// Between two measurements.
        const STEP: f32 = 0.5;
        /// Measurements between the axles of a small car, 3 units apart.
        const BASE: usize = 6;
        /// A car fits under straps that are higher than this above its wheels.
        const HEADROOM: f32 = 3.5;
        /// In degrees. All shells climb this on cloth and rubber.
        const STEEPEST: f32 = 35.0;
        /// Highest kerb the smallest wheels roll over.
        const KERB: f32 = 0.8;
        for (name, way) in roads() {
            let mut triangles = Vec::new();
            for solid in piece(name, Detail::SolidsOnly).solids {
                if let SolidShape::Mesh {
                    positions,
                    triangles: t,
                } = solid.shape
                {
                    let point = |i: u32| solid.transform.transform_point(positions[i as usize]);
                    triangles.extend(t.iter().map(|t| t.map(point)));
                }
            }
            let mut heights = vec![top(&triangles, way[0], f32::MAX).unwrap_or(0.0)];
            for leg in way.windows(2) {
                let steps = ((leg[1] - leg[0]).length() / STEP).ceil();
                for i in 1..=steps as usize {
                    let at = leg[0].lerp(leg[1], i as f32 / steps);
                    let last = heights[heights.len() - 1];
                    heights.push(top(&triangles, at, last + HEADROOM).unwrap_or(0.0));
                }
            }
            let slope = |w: &[f32]| {
                ((w[BASE] - w[0]) / (BASE as f32 * STEP))
                    .atan()
                    .to_degrees()
                    .abs()
            };
            let steepest = heights.windows(BASE + 1).map(slope).fold(0.0, f32::max);
            let kerb = heights
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max);
            assert!(
                steepest < STEEPEST && kerb < KERB,
                "{name}: up to {steepest:.0} degrees, kerbs up to {kerb:.2}"
            );
        }
    }

    #[test]
    fn a_missing_file_is_an_empty_piece() {
        assert!(piece("no_such_thing", Detail::Full).parts.is_empty());
    }
}
