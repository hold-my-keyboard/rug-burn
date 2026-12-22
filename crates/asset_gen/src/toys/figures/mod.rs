//! Toys with a face: a wind-up robot, a toy rocket and a soft plastic dinosaur. They look to `-Z`.

mod dinosaur;
mod robot;
mod rocket;

pub use dinosaur::dinosaur;
pub use robot::robot;
pub use rocket::{ROCKET_HEIGHT, rocket};

use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn at(x: f32, y: f32, z: f32) -> Transform {
    Transform::from_xyz(x, y, z)
}

fn plastic(color: [u8; 3]) -> Surface {
    Surface::tinted(SurfaceKind::ColorPlastic, color)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::MeshData;
    use crate::piece::Detail;
    use crate::toys::geom::analyze;
    use crate::toys::toy::Toy;

    fn check(name: &str, toy: &Toy, height: f32, most: usize) {
        let mut all = MeshData::default();
        for part in &toy.piece.parts {
            let report = analyze(&part.mesh);
            println!("  {name} {}: {} triangles", part.name, report.triangles);
            assert_eq!(report.bad_numbers, 0, "{name} {}: {report:?}", part.name);
            assert!(
                report.flipped * 200 < report.triangles.max(600),
                "{name} {}: {report:?}",
                part.name
            );
            all.append(&part.mesh, part.transform);
        }
        let report = analyze(&all);
        println!(
            "{name}: {} triangles, {:.1}",
            report.triangles,
            report.size()
        );
        assert!(report.triangles < most, "{name}: {}", report.triangles);
        // Slivers along the border of two colours can count as open.
        let slivers = report.triangles / 1000;
        assert!(report.open_edges <= slivers, "{name}: {report:?}");
        assert!(
            report.min.y > -0.05 && report.min.y < 0.1,
            "{name}: {report:?}"
        );
        assert!((report.max.y - height).abs() < 1.5, "{name}: {report:?}");
    }

    #[test]
    fn figures_are_sound_and_stand_on_the_floor() {
        check("robot", &robot(1, Detail::Full), 18.0, 30_000);
        check(
            "rocket",
            &rocket(1, Detail::Full),
            ROCKET_HEIGHT + 0.9,
            18_000,
        );
        check("dinosaur", &dinosaur(1, Detail::Full), 15.0, 34_000);
    }
}
