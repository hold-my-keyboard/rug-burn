//! A wooden railway: painted engine, wagons with loads, and track pieces with key-shaped joints.
//! Everything points to `-Z`.

mod rails;
mod stock;

pub use rails::{TRACK_HEIGHT, TRACK_WIDTH, on_oval, train_oval, train_track};
pub use stock::{WAGON_LENGTH, train, train_engine, train_wagon};

use bevy::prelude::*;

/// Height of the ground of its two grooves, where the wheels run.
const GROOVE: f32 = 0.86;
/// Middle of a groove, from the middle of the track, and half its width.
const GAUGE: f32 = 1.28;
const GROOVE_HALF: f32 = 0.40;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::MeshData;
    use crate::piece::{Detail, Piece};
    use crate::toys::geom::analyze;
    use std::f32::consts::PI;

    fn check(name: &str, piece: &Piece, most: usize) {
        let mut all = MeshData::default();
        for part in &piece.parts {
            let report = analyze(&part.mesh);
            assert_eq!(report.bad_numbers, 0, "{name} {}: {report:?}", part.name);
            assert!(report.flipped < 3, "{name} {}: {report:?}", part.name);
            all.append(&part.mesh, part.transform);
        }
        let report = analyze(&all);
        println!(
            "{name}: {} triangles, {:.1}",
            report.triangles,
            report.size()
        );
        assert!(report.triangles < most, "{name}: {}", report.triangles);
        assert_eq!(report.open_edges, 0, "{name}: {report:?}");
        assert!(report.min.y > -0.02, "{name}: {report:?}");
    }

    #[test]
    fn rolling_stock_and_track_are_sound() {
        for seed in 0..4 {
            check("engine", &train_engine(seed, Detail::Full).piece, 16_000);
            check("wagon", &train_wagon(seed, Detail::Full).piece, 11_000);
        }
        check("straight", &train_track(14.0, 0.0, Detail::Full), 1_500);
        check("curve", &train_track(14.0, 45.0, Detail::Full), 3_000);
        check("right", &train_track(14.0, -45.0, Detail::Full), 3_000);
    }

    #[test]
    fn the_oval_closes_and_its_frames_follow_it() {
        let (length, radius) = (30.0, 18.0);
        let start = on_oval(length, radius, 0.0);
        let end = on_oval(length, radius, 2.0 * (length + PI * radius) - 1e-3);
        assert!(start.translation.distance(end.translation) < 0.01);
        assert!(start.forward().distance(*end.forward()) < 0.01);
        let half = on_oval(length, radius, length + PI * radius);
        assert!(
            half.translation
                .distance(Vec3::new(-radius, 0.0, -length / 2.0))
                < 0.01
        );
        assert!(
            half.forward().distance(Vec3::Z) < 0.01,
            "{:?}",
            half.forward()
        );
    }
}
