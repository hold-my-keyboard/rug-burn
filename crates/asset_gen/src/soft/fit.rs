//! Makes what cars feel and what one sees the same, where the models from Blender do not do that.
//!
//! Their collision shapes are height maps: exact where cars drive, but below the widest line of a round body their
//! walls fall straight to the floor, and what sticks out below them is missing. The things in [`CUTS`] get convex
//! blocks cut out of their own skin, one behind the other, so a car stops where it sees something and nowhere else.
//! Hollow things that small cars got stuck in are filled in the same way. The other way round, [`press`] flattens
//! cloth that stands up where cars drive through it.

use crate::model::ModelData;
use crate::piece::{Solid, SolidShape};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_1_SQRT_2, TAU};

/// A part of a model that is cut into blocks.
struct Cut {
    item: &'static str,
    /// How the names of the nodes begin that are meant.
    node: &'static str,
    /// Only triangles between these two corners.
    lo: Vec3,
    hi: Vec3,
    /// The level way along which the blocks follow each other, where on it the first one begins, how long and how
    /// many they are.
    along: Vec3,
    from: f32,
    length: f32,
    blocks: u32,
    /// They stay this far below the skin, where a smooth height map for the wheels lies on top.
    sunk: f32,
    /// Corners below this height go down to the floor, or cars get their nose under a toe that is turned up.
    foot: f32,
    ground: GroundSurface,
}

/// What a cut is where it does not say anything else.
const PLAIN: Cut = Cut {
    item: "",
    node: "",
    lo: Vec3::MIN,
    hi: Vec3::MAX,
    along: Vec3::Z,
    from: 0.0,
    length: 1.0,
    blocks: 0,
    sunk: 0.0,
    foot: 0.0,
    ground: GroundSurface::Fabric,
};

const CUTS: [Cut; 10] = [
    // The whale: its body, both flippers, the flukes on the floor.
    Cut {
        item: "whale",
        lo: Vec3::new(-12.6, -0.3, -25.4),
        hi: Vec3::new(12.6, 16.2, 36.2),
        from: -25.4,
        length: 4.4,
        blocks: 14,
        sunk: 0.2,
        ..PLAIN
    },
    Cut {
        item: "whale",
        lo: Vec3::new(-25.4, -0.3, -9.1),
        hi: Vec3::new(-10.0, 5.6, 1.1),
        along: Vec3::X,
        from: -25.4,
        length: 3.9,
        blocks: 4,
        ..PLAIN
    },
    Cut {
        item: "whale",
        lo: Vec3::new(10.0, -0.3, -9.1),
        hi: Vec3::new(25.4, 5.6, 1.1),
        along: Vec3::X,
        from: 9.8,
        length: 3.9,
        blocks: 4,
        ..PLAIN
    },
    Cut {
        item: "whale",
        lo: Vec3::new(-14.7, -0.1, 32.0),
        hi: Vec3::new(14.7, 1.2, 43.2),
        along: Vec3::X,
        from: -14.7,
        length: 3.675,
        blocks: 8,
        ..PLAIN
    },
    // The lowest part of the mat that leads up to the bed: cars came in under it from the side. Its last few
    // centimetres stay without a block, they are too low for a kerb and all the wheels need is the height map.
    Cut {
        item: "bedding",
        node: "Mat",
        lo: Vec3::new(100.0, -0.3, 95.0),
        hi: Vec3::new(159.0, 12.0, 151.0),
        along: Vec3::new(FRAC_1_SQRT_2, 0.0, FRAC_1_SQRT_2),
        from: 183.9,
        length: 4.0,
        blocks: 3,
        sunk: 0.7,
        ..PLAIN
    },
    // The canvas bottom of the backpack and the straps beside it.
    Cut {
        item: "backpack",
        lo: Vec3::new(-18.4, -0.1, -13.2),
        hi: Vec3::new(18.4, 9.0, 10.5),
        along: Vec3::X,
        from: -18.4,
        length: 6.14,
        blocks: 6,
        ..PLAIN
    },
    // Shoes: nobody gets in through the hole for the foot, and nobody under the rim or the toe.
    Cut {
        item: "sneaker_side",
        lo: Vec3::new(-6.6, -0.3, -12.4),
        hi: Vec3::new(6.6, 9.2, 12.4),
        from: -12.3,
        length: 3.075,
        blocks: 8,
        foot: 3.0,
        ground: GroundSurface::Rubber,
        ..PLAIN
    },
    Cut {
        item: "boot_standing",
        // Without the loops beside its shaft.
        lo: Vec3::new(-5.3, -0.1, -13.4),
        hi: Vec3::new(5.3, 25.3, 13.4),
        from: -13.32,
        length: 3.33,
        blocks: 8,
        foot: 1.0,
        ground: GroundSurface::Rubber,
        ..PLAIN
    },
    // The slippers are open at the back: they are filled up to the edge of the cap, the insole behind it is free.
    Cut {
        item: "slipper",
        lo: Vec3::new(-5.1, -0.1, -13.3),
        hi: Vec3::new(5.1, 7.1, 4.5),
        from: -13.2,
        length: 3.7,
        blocks: 4,
        ..PLAIN
    },
    Cut {
        item: "slipper_left",
        lo: Vec3::new(-5.1, -0.1, -13.3),
        hi: Vec3::new(5.1, 7.1, 4.5),
        from: -13.2,
        length: 3.7,
        blocks: 4,
        ..PLAIN
    },
];

/// What needs no other walls and no core any more. The top of its height map stays, wheels roll on it.
const ONLY_BLOCKS: [&str; 1] = ["whale"];
/// Round things that have to lie still get a flat foot: everything below this height is pressed to the floor. As it
/// came out of Blender, the pair of socks stood on two threads beside its middle and rolled off by itself.
const FEET: [(&str, f32); 1] = [("sock_ball", 0.65)];

/// Corners of a block are looked for in so many directions around the way, and leaning so far forward and back.
const AROUND: u32 = 20;
const LEANING: [f32; 5] = [-1.2, -0.4, 0.0, 0.4, 1.2];
/// Corners closer together than this are one. Slivers between them would make trouble in the physics.
const ONE_CORNER: f32 = 0.05;
/// Fewer corners than this are a crumb and not a block.
const LEAST_CORNERS: usize = 8;
/// A triangle whose normal goes up or down by less than this share of its length is a wall.
const UPRIGHT: f32 = 1e-3;

/// What [`press`] knows.
const PRESSED: [&str; 2] = ["playmat", "curtain_left"];
/// Height of the play mat where it lies flat, stitches included, and how much is left of what stands up higher: the
/// curled corner and the waves of the edges.
const MAT_TOP: f32 = 0.62;
const MAT_CURL: f32 = 0.1;
/// Below the first height the western curtain hangs flat against the wall, above the second one as it was made: the
/// yardstick ends beside it, and cars there would stick in its folds.
const CURTAIN_FLAT: [f32; 2] = [-100.0, -84.0];
/// The back of the curtain, and how much of its depth is left.
const CURTAIN_BACK: f32 = -2.6;
const CURTAIN_DEPTH: f32 = 0.3;

/// Puts the better shapes into a model that has just been loaded.
pub(super) fn refit(item: &str, model: &mut ModelData) {
    let pressed = if PRESSED.contains(&item) {
        model.nodes.len()
    } else {
        0
    };
    for index in 0..pressed {
        let at = model.global(index);
        let back = at.compute_affine().inverse();
        for primitive in model.nodes[index].lods.iter_mut().flatten() {
            for p in &mut primitive.mesh.positions {
                let old = at.transform_point(*p);
                let new = press(item, old);
                if new != old {
                    *p = back.transform_point3(new);
                }
            }
        }
    }
    if ONLY_BLOCKS.contains(&item) {
        model.solids.retain_mut(|s| keep_top(&mut s.shape));
    }
    for (_, height) in FEET.iter().filter(|(name, _)| *name == item) {
        for solid in &mut model.solids {
            if let SolidShape::Hull { points } = &mut solid.shape {
                for p in points.iter_mut().filter(|p| p.y < *height) {
                    p.y = 0.0;
                }
            }
        }
    }
    for cut in CUTS.iter().filter(|c| c.item == item) {
        let skin = cut.skin(model);
        for i in 0..cut.blocks {
            let from = cut.from + i as f32 * cut.length;
            let points = cut.block(&skin, [from, from + cut.length]);
            if points.len() >= LEAST_CORNERS {
                model.solids.push(Solid {
                    shape: SolidShape::Hull { points },
                    transform: Transform::IDENTITY,
                    ground: cut.ground,
                });
            }
        }
    }
}

/// Where a point of the visible cloth goes.
fn press(item: &str, p: Vec3) -> Vec3 {
    match item {
        "playmat" if p.y > MAT_TOP => p.with_y(MAT_TOP + (p.y - MAT_TOP) * MAT_CURL),
        "curtain_left" => {
            let [low, high] = CURTAIN_FLAT;
            let flat = ((high - p.y) / (high - low)).clamp(0.0, 1.0);
            let depth = 1.0 - (1.0 - CURTAIN_DEPTH) * flat * flat * (3.0 - 2.0 * flat);
            p.with_z(CURTAIN_BACK + (p.z - CURTAIN_BACK) * depth)
        }
        _ => p,
    }
}

/// Takes the walls off a height map. False for a shape that has nothing but walls.
fn keep_top(shape: &mut SolidShape) -> bool {
    let SolidShape::Mesh {
        positions,
        triangles,
    } = shape
    else {
        return false;
    };
    triangles.retain(|t| {
        let [a, b, c] = t.map(|i| positions[i as usize]);
        let normal = (b - a).cross(c - a);
        normal.y.abs() > UPRIGHT * normal.length()
    });
    !triangles.is_empty()
}

impl Cut {
    /// The visible triangles that are meant, as they stand in the model.
    fn skin(&self, model: &ModelData) -> Vec<[Vec3; 3]> {
        let inside = |p: &Vec3| p.cmpge(self.lo).all() && p.cmple(self.hi).all();
        let on_foot = |p: Vec3| if p.y < self.foot { p.with_y(0.0) } else { p };
        let mut out = Vec::new();
        for (index, node) in model.nodes.iter().enumerate() {
            if !node.name.starts_with(self.node) {
                continue;
            }
            let at = model.global(index);
            for primitive in node.lods.first().into_iter().flatten() {
                let mesh = &primitive.mesh;
                for t in mesh.indices.as_chunks::<3>().0 {
                    let corners =
                        t.map(|i| on_foot(at.transform_point(mesh.positions[i as usize])));
                    if corners.iter().all(inside) {
                        out.push(corners);
                    }
                }
            }
        }
        out
    }

    /// Corners of the block between two places on the way: the outermost points of the skin where it is cut at both
    /// ends, and of what lies between.
    fn block(&self, skin: &[[Vec3; 3]], ends: [f32; 2]) -> Vec<Vec3> {
        let mut cuts = [Vec::new(), Vec::new()];
        let mut between = Vec::new();
        for corners in skin {
            let way = corners.map(|p| p.dot(self.along));
            for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                if way[a] >= ends[0] && way[a] <= ends[1] {
                    between.push(corners[a]);
                }
                for (cut, end) in cuts.iter_mut().zip(ends) {
                    if (way[a] < end) != (way[b] < end) {
                        let t = (end - way[a]) / (way[b] - way[a]);
                        cut.push(corners[a].lerp(corners[b], t));
                    }
                }
            }
        }
        let mut out = Vec::new();
        for cut in &cuts {
            self.outermost(cut, 0.0, &mut out);
        }
        for lean in LEANING {
            self.outermost(&between, lean, &mut out);
        }
        for p in &mut out {
            p.y -= self.sunk;
        }
        out
    }

    /// Adds the points that lie farthest out in every direction around the way.
    fn outermost(&self, points: &[Vec3], lean: f32, out: &mut Vec<Vec3>) {
        let across = self.along.cross(Vec3::Y);
        for i in 0..AROUND {
            let (up, side) = (i as f32 / AROUND as f32 * TAU).sin_cos();
            let out_there = across * side + Vec3::Y * up + self.along * lean;
            let farthest = points
                .iter()
                .max_by(|a, b| a.dot(out_there).total_cmp(&b.dot(out_there)));
            let is_new = |p: &&Vec3| out.iter().all(|q| q.distance(**p) > ONE_CORNER);
            if let Some(p) = farthest.filter(is_new) {
                out.push(*p);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::piece;
    use super::*;
    use crate::piece::Detail;

    fn hulls(item: &str) -> Vec<Vec<Vec3>> {
        piece(item, Detail::SolidsOnly)
            .solids
            .into_iter()
            .filter_map(|s| match s.shape {
                SolidShape::Hull { points } => Some(points),
                _ => None,
            })
            .collect()
    }

    /// How far a place is outside of the nearest block, less than nothing inside of one.
    fn outside(hulls: &[Vec<Vec3>], at: Vec3) -> f32 {
        const DIRECTIONS: u32 = 1500;
        let gap = |points: &Vec<Vec3>| {
            (0..DIRECTIONS)
                .map(|i| {
                    // Evenly over a ball, along a spiral.
                    let y = 1.0 - (2.0 * i as f32 + 1.0) / DIRECTIONS as f32;
                    let (sin, cos) = (i as f32 * 2.399_963).sin_cos();
                    let r = (1.0 - y * y).sqrt();
                    let way = Vec3::new(r * cos, y, r * sin);
                    let far = points.iter().map(|p| p.dot(way)).fold(f32::MIN, f32::max);
                    at.dot(way) - far
                })
                .fold(f32::MIN, f32::max)
        };
        hulls.iter().map(gap).fold(f32::MAX, f32::min)
    }

    #[test]
    fn the_whale_stops_cars_at_its_belly_and_not_in_front_of_it() {
        let hulls = hulls("whale");
        // Beside the belly, under the head and under the root of a flipper there is air.
        for at in [
            [11.0, 1.3, -14.0],
            [-11.0, 1.3, -14.0],
            [11.0, 2.3, -16.0],
            [0.0, 1.3, -23.5],
            [6.0, 1.3, -22.0],
            [13.0, 0.8, -5.0],
            [-13.0, 0.8, -5.0],
        ] {
            let gap = outside(&hulls, Vec3::from(at));
            assert!(gap > 0.8, "{at:?} is only {gap} away from a wall");
        }
        // Just behind the skin there is whale.
        for at in [
            [6.5, 1.3, -10.0],
            [-6.5, 1.3, -10.0],
            [0.0, 1.3, -18.0],
            [10.5, 5.0, -10.0],
            [0.0, 5.0, -23.0],
            [4.0, 1.3, 20.0],
            [20.0, 0.8, -5.0],
        ] {
            let gap = outside(&hulls, Vec3::from(at));
            assert!(gap < 0.0, "{at:?} is {gap} outside");
        }
        // What wheels roll on is still there, without its walls.
        for solid in piece("whale", Detail::SolidsOnly).solids {
            let SolidShape::Mesh {
                positions,
                triangles,
            } = solid.shape
            else {
                continue;
            };
            assert!(triangles.len() > 100, "{}", triangles.len());
            for t in triangles {
                let [a, b, c] = t.map(|i| positions[i as usize]);
                assert!((b - a).cross(c - a).y.abs() > 0.0, "a wall is left");
            }
        }
    }

    #[test]
    fn nothing_drives_under_the_mat_or_through_the_bottom_of_the_backpack() {
        let bag = hulls("backpack");
        for at in [[-15.0, 3.0, 0.0], [15.0, 3.0, -8.0], [0.0, 2.0, 0.0]] {
            let gap = outside(&bag, Vec3::from(at));
            assert!(gap < 0.0, "{at:?} is {gap} outside");
        }
        // Halfway down the lowest part, at the height of a bumper; and the edge that wheels climb is free.
        let mat = hulls("bedding");
        let place = |s: f32, y: f32| Vec3::new(52.0 + s, y, 44.0 + s);
        assert!(outside(&mat, place(120.0 * FRAC_1_SQRT_2, 1.5)) < 0.0);
        assert!(outside(&mat, place(131.0 * FRAC_1_SQRT_2, 0.6)) > 0.5);
    }

    #[test]
    fn nobody_gets_into_a_shoe() {
        for (item, full, free) in [
            // In the hole for the foot and under the toe, then a place in front of it.
            (
                "sneaker_side",
                [[0.0, 4.0, 3.0], [-3.0, 0.5, -10.5]],
                [8.0, 2.0, 3.0],
            ),
            (
                "boot_standing",
                [[0.0, 12.0, 6.0], [0.0, 3.0, -9.0]],
                [6.2, 4.0, 6.0],
            ),
            (
                "slipper",
                [[0.0, 3.0, -2.0], [0.0, 0.4, -12.0]],
                [0.0, 3.0, 4.0],
            ),
            (
                "slipper_left",
                [[0.0, 3.0, -2.0], [0.0, 0.4, -12.0]],
                [0.0, 3.0, 4.0],
            ),
        ] {
            let hulls = hulls(item);
            for at in full {
                let gap = outside(&hulls, Vec3::from(at));
                assert!(gap < 0.0, "{item}: {at:?} is {gap} outside");
            }
            let gap = outside(&hulls, Vec3::from(free));
            assert!(gap > 1.0, "{item}: {free:?} is only {gap} away");
        }
    }

    /// Reach of the visible model in a slice between two heights.
    fn slice(item: &str, heights: std::ops::Range<f32>) -> (Vec3, Vec3) {
        let mut all = (Vec3::MAX, Vec3::MIN);
        for part in piece(item, Detail::Full).parts {
            for p in &part.mesh.positions {
                let p = part.transform.transform_point(*p);
                if heights.contains(&p.y) {
                    all = (all.0.min(p), all.1.max(p));
                }
            }
        }
        all
    }

    #[test]
    fn cloth_that_cars_drive_over_or_past_lies_flat() {
        assert!(slice("playmat", -1.0..9.0).1.y < 0.9);
        // The curtain where cars pass it, and further up.
        let z = |heights| slice("curtain_left", heights).1.z;
        assert!(z(-120.0..-104.0) < 0.2, "{}", z(-120.0..-104.0));
        assert!(z(-60.0..-10.0) > 1.5, "{}", z(-60.0..-10.0));
    }

    #[test]
    fn a_pair_of_socks_stands_on_a_flat_foot() {
        for points in hulls("sock_ball") {
            let foot: Vec<Vec3> = points.into_iter().filter(|p| p.y == 0.0).collect();
            let reach = |way: Vec3| foot.iter().map(|p| p.dot(way)).fold(f32::MIN, f32::max);
            for way in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
                assert!(reach(way) > 1.2, "{way}: {}", reach(way));
            }
        }
    }
}
