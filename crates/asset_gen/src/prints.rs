//! Paper with something on it, ready to be placed: posters and pages that hang on a wall or lie around,
//! and the board game "Detour". What is printed on them comes from [`textures::prints`](crate::textures::prints).
//!
//! ```
//! use asset_gen::prelude::*;
//! use asset_gen::prints::{self, Bend};
//! use bevy::math::Vec2;
//!
//! // Hangs like `furniture::poster`: the middle of its back at the origin, looking along -Z.
//! let poster = prints::hanging(prints::poster(2), Vec2::new(50.0, 70.0), Bend::LOOSE, Detail::Full);
//! // Lies face up on y = 0, flat enough to drive over, its upper edge towards -Z.
//! let drawing = prints::lying(prints::paper(0), prints::A4, Bend::folded(0.8), Detail::Full);
//! assert!(!poster.parts.is_empty() && !drawing.parts.is_empty());
//! ```

use crate::mesh::MeshData;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

pub use crate::textures::prints::*;

/// Size of a page in centimetres.
pub const A4: Vec2 = Vec2::new(21.0, 29.7);

const BACK: Surface = Surface::new(SurfaceKind::PaperSheet);
const TAPE: Surface = Surface::tinted(SurfaceKind::PaperSheet, [226, 206, 150]);
const PAPER_THICKNESS: f32 = 0.03;
/// The front of a sheet on the ground is this high, its back half of it. Wheels stand on the ground below and
/// go through everything higher, so curls and folds of a lying sheet are only in its shading.
const LIES: f32 = 0.014;

/// What has happened to a sheet of paper. One that hangs is bent like this, one that lies on the ground only
/// looks like it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bend {
    /// How far the corners stand off: upper left, upper right, lower left, lower right.
    pub corners: [f32; 4],
    /// It was folded once across the middle; its upper and lower edge still stand off this far.
    pub fold: f32,
}

impl Bend {
    pub const FLAT: Self = Self {
        corners: [0.0; 4],
        fold: 0.0,
    };
    /// Pinned at the top, free at the bottom.
    pub const LOOSE: Self = Self {
        corners: [0.1, 0.0, 1.1, 2.2],
        fold: 0.0,
    };

    pub const fn folded(fold: f32) -> Self {
        Self {
            corners: [0.0, 0.3, 0.2, 0.5],
            fold,
        }
    }

    /// Distance from the wall or the floor; `p` runs from -1 to 1, right and down.
    fn rise(&self, p: Vec2, half: Vec2) -> f32 {
        let at = p * half;
        let wave = 0.05 * (at.x * 0.31 + 0.6).sin() * (at.y * 0.17 + 0.2).cos();
        let mut z = 0.07 + wave + self.fold * p.y.abs();
        let reach = half.min_element() * 0.8;
        let corners = [[-1.0, -1.0], [1.0, -1.0], [-1.0, 1.0], [1.0, 1.0]];
        for (corner, curl) in corners.into_iter().zip(self.corners) {
            let away = (Vec2::from(corner) * half - at).abs();
            let into = (1.0 - (away.x + away.y) / reach).max(0.0);
            z += curl * into * into;
        }
        z
    }
}

/// A sheet lying face up: x to the right, z down the page, y off the ground.
fn page(size: Vec2, bend: Bend, lift: f32, front: Option<Print>) -> MeshData {
    let half = 0.5 * size;
    let columns = (size.x / 2.2).ceil().clamp(2.0, 24.0) as u32;
    // An even number of rows, so that there is an edge along the fold.
    let rows = 2 * (size.y / 4.4).ceil().clamp(1.0, 16.0) as u32;
    let at = |p: Vec2| {
        let q = p * half;
        Vec3::new(q.x, bend.rise(p, half) + lift, q.y)
    };
    let mut mesh = MeshData::default();
    for j in 0..=rows {
        for i in 0..=columns {
            let t = Vec2::new(i as f32 / columns as f32, j as f32 / rows as f32);
            let p = 2.0 * t - 1.0;
            let e = 0.02;
            let slope = |d: Vec2| at((p + d).min(Vec2::ONE)) - at((p - d).max(-Vec2::ONE));
            let up = slope(Vec2::new(0.0, e)).cross(slope(Vec2::new(e, 0.0)));
            let up = up.normalize_or(Vec3::Y);
            match front {
                Some(print) => mesh.vertex(at(p), up, print.uv(t.x, t.y)),
                None => mesh.vertex(at(p), -up, t * size),
            };
        }
    }
    let row = columns + 1;
    for j in 0..rows {
        for i in 0..columns {
            let a = j * row + i;
            let (b, c, d) = (a + 1, a + row + 1, a + row);
            if front.is_some() {
                mesh.triangle(a, d, c);
                mesh.triangle(a, c, b);
            } else {
                mesh.triangle(a, c, d);
                mesh.triangle(a, b, c);
            }
        }
    }
    mesh
}

/// Front and back of a sheet as it is bent, on its back on `y = 0`, its upper edge towards `-Z`.
fn bent_sheet(print: Print, size: Vec2, bend: Bend) -> Piece {
    let mut piece = Piece::default();
    let front = page(size, bend, PAPER_THICKNESS, Some(print));
    piece.add_part("print", front, print.surface(), Transform::IDENTITY);
    let back = page(size, bend, 0.0, None);
    piece.add_part("paper", back, BACK, Transform::IDENTITY);
    piece
}

/// A sheet of paper that lies on `y = 0`, face up, with its upper edge towards `-Z`. Cars drive over
/// it: it has no solid, and it is as flat as the ground.
pub fn lying(print: Print, size: Vec2, bend: Bend, detail: Detail) -> Piece {
    if !detail.visuals() {
        return Piece::default();
    }
    let mut piece = bent_sheet(print, size, bend);
    for (part, height) in piece.parts.iter_mut().zip([LIES, LIES / 2.0]) {
        for p in &mut part.mesh.positions {
            p.y = height;
        }
        // Half of the slopes stay in the light.
        for n in &mut part.mesh.normals {
            *n = (*n + Vec3::Y * n.y.signum()).normalize_or(Vec3::Y);
        }
    }
    piece
}

/// From lying to hanging: the front looks along `-Z`, the upper edge is up.
fn upright() -> Transform {
    // Right of the page is -X for the wall, because we look at it from the other side.
    let turn = Mat3::from_cols(Vec3::NEG_X, Vec3::NEG_Z, Vec3::NEG_Y);
    Transform::from_rotation(Quat::from_mat3(&turn))
}

/// A sheet of paper on a wall, held by two strips of tape. The middle of its back is the origin, and it
/// looks along `-Z`, like everything in `furniture` that hangs.
pub fn hanging(print: Print, size: Vec2, bend: Bend, detail: Detail) -> Piece {
    let mut piece = Piece::default();
    if !detail.visuals() {
        return piece;
    }
    piece.place(bent_sheet(print, size, bend), upright());
    let half = 0.5 * size;
    let strip = Vec2::new(4.4, 1.7) * (size.x / 40.0).clamp(0.7, 1.15);
    for (side, turn) in [(-1.0f32, 0.62f32), (1.0, -0.7)] {
        // Across the corner: half on the paper, half on the wall.
        let corner = Vec2::new(side * (half.x - 0.5), -(half.y - 0.5));
        let mut mesh = page(strip, Bend::FLAT, 0.03, None);
        for n in &mut mesh.normals {
            *n = -*n;
        }
        for t in mesh.indices.as_chunks_mut::<3>().0 {
            t.swap(1, 2);
        }
        let lift = bend.rise(Vec2::new(side, -1.0), half).min(0.4);
        let at = Transform::from_xyz(corner.x, lift, corner.y)
            .with_rotation(Quat::from_rotation_y(turn));
        piece.add_part("tape", mesh, TAPE, upright() * at);
    }
    piece
}

/// The board of "Detour", 40 x 40 and 0.35 thick, lying on `y = 0`. Cars drive over it.
pub fn detour(detail: Detail) -> Piece {
    let mut piece = Piece::default();
    let print = board();
    let half = Vec3::new(20.0, 0.175, 20.0);
    piece.add_board(
        detail,
        "board",
        Vec3::new(0.0, half.y, 0.0),
        half,
        SurfaceKind::Cardboard,
        GroundSurface::Cardboard,
    );
    if detail.visuals() {
        let inset = Vec2::new(39.7, 39.7);
        let face = page(inset, Bend::FLAT, 0.0, Some(print));
        // A board does not wave.
        let flat = MeshData {
            positions: face
                .positions
                .iter()
                .map(|p| p.with_y(2.0 * half.y + 0.012))
                .collect(),
            normals: vec![Vec3::Y; face.normals.len()],
            ..face
        };
        piece.add_part("print", flat, print.surface(), Transform::IDENTITY);
    }
    piece
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front(piece: &Piece) -> MeshData {
        let part = &piece.parts[0];
        part.mesh.transformed(part.transform)
    }

    #[test]
    fn a_page_lies_face_up_and_reads_from_the_front() {
        let print = paper(3);
        let mesh = front(&lying(print, A4, Bend::FLAT, Detail::Full));
        assert!(mesh.normals.iter().all(|n| n.y > 0.9));
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            assert!(
                (b - a).cross(c - a).y > 0.0,
                "winding agrees with the normal"
            );
        }
        // Left in the picture is left on the page, and its top is at -z.
        for (p, uv) in mesh.positions.iter().zip(&mesh.uvs) {
            let wanted = print.uv(p.x / A4.x + 0.5, p.z / A4.y + 0.5);
            assert!(uv.distance(wanted) < 0.01, "{p} shows {uv}, not {wanted}");
        }
    }

    #[test]
    fn a_poster_hangs_upright_and_looks_into_the_room() {
        let print = poster(0);
        let size = Vec2::new(50.0, 70.0);
        let mesh = front(&hanging(print, size, Bend::LOOSE, Detail::Full));
        for (p, (n, uv)) in mesh
            .positions
            .iter()
            .zip(mesh.normals.iter().zip(&mesh.uvs))
        {
            assert!(p.z < 0.0, "in front of the wall");
            assert!(n.z < -0.5);
            // Seen from -Z, the left edge is at +x.
            let wanted = print.uv(0.5 - p.x / size.x, 0.5 - p.y / size.y);
            assert!(uv.distance(wanted) < 0.01, "{p} shows {uv}, not {wanted}");
        }
    }

    #[test]
    fn a_lying_sheet_is_as_flat_as_the_ground_however_it_is_bent() {
        let bend = Bend {
            corners: [0.0, 1.0, 2.0, 3.0],
            fold: 1.0,
        };
        let piece = lying(sign(), sign().size, bend, Detail::Full);
        assert!(piece.solids.is_empty());
        for part in &piece.parts {
            let (lo, hi) = part.mesh.bounds().expect("there is something to see");
            assert!(lo.y > 0.0 && hi.y < 0.018, "{}: {lo} to {hi}", part.name);
            assert!(part.mesh.normals.iter().all(|n| n.y.abs() > 0.8));
        }
        let curled = hanging(sign(), sign().size, bend, Detail::Full);
        let (lo, _) = curled.parts[0]
            .mesh
            .transformed(curled.parts[0].transform)
            .bounds()
            .expect("there is something to see");
        assert!(lo.z < -2.0, "on a wall it still curls: {lo}");
        let solids = |detail| detour(detail).solids.len();
        assert_eq!(solids(Detail::Full), solids(Detail::SolidsOnly));
        assert!(
            hanging(sign(), sign().size, bend, Detail::SolidsOnly)
                .parts
                .is_empty()
        );
    }
}
