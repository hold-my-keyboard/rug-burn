//! Relief: panels with letters cut into them, letters standing on them, and outlines wrapped with a
//! moulding. Everything is drawn in the `XY` plane and faces `+Z`.

use super::glyph::Shape2;
use super::poly::{contains, offset_left, triangulate};
use super::profile::{CREASE, Profile};
use crate::mesh::MeshData;
use bevy::prelude::*;

/// A flat face with holes at height `z`.
pub fn face(out: &mut MeshData, outer: &[Vec2], holes: &[Vec<Vec2>], z: f32, up: bool) {
    let mut rings: Vec<&[Vec2]> = vec![outer];
    rings.extend(holes.iter().map(Vec::as_slice));
    let base = out.positions.len() as u32;
    let normal = if up { Vec3::Z } else { Vec3::NEG_Z };
    for p in rings.iter().copied().flatten() {
        out.vertex(p.extend(z), normal, *p);
    }
    for t in triangulate(&rings) {
        let [a, b, c] = t.map(|i| base + i);
        if up {
            out.triangle(a, b, c);
        } else {
            out.triangle(a, c, b);
        }
    }
}

/// Runs a cross-section around a closed outline. In the section `x` is the distance outward from the
/// outline and `y` the height; it is listed the way [`Profile::line`] wants it (the surface faces to the right
/// of the way it runs). Counter-clockwise outlines have their outside outside; for clockwise ones it is
/// inside, which is what holes need.
pub fn wrap(out: &mut MeshData, outline: &[Vec2], section: &Profile) {
    // A corner that is listed twice has no direction.
    let mut outline = outline.to_vec();
    outline.dedup();
    if outline.first() == outline.last() {
        outline.pop();
    }
    let n = outline.len();
    if n < 3 || section.points.len() < 2 {
        return;
    }
    let outward = |i: usize| {
        let t = (outline[(i + 1) % n] - outline[i]).normalize_or_zero();
        Vec2::new(t.y, -t.x)
    };
    let shifted = offset_left(&outline, -1.0);
    // One column of vertices per corner, two where the outline has a sharp one.
    let mut columns: Vec<(usize, Vec2, f32)> = Vec::new();
    let mut along = 0.0;
    for i in 0..n {
        if i > 0 {
            along += outline[i].distance(outline[i - 1]);
        }
        let (before, after) = (outward((i + n - 1) % n), outward(i));
        if before.dot(after) < CREASE.cos() {
            columns.push((i, before, along));
            columns.push((i, after, along));
        } else {
            columns.push((i, (before + after).normalize_or(after), along));
        }
    }
    along += outline[0].distance(outline[n - 1]);
    let first = columns[0];
    columns.push((first.0, first.1, along));

    let rows = section.points.len() as u32;
    let base = out.positions.len() as u32;
    for &(i, normal, u) in &columns {
        let step = shifted[i] - outline[i];
        for point in &section.points {
            out.vertex(
                (outline[i] + step * point.p.x).extend(point.p.y),
                (normal * point.n.x).extend(point.n.y).normalize_or_zero(),
                Vec2::new(u, point.u),
            );
        }
    }
    for c in 0..columns.len() as u32 - 1 {
        if columns[c as usize].0 == columns[c as usize + 1].0 {
            continue;
        }
        for r in 0..rows - 1 {
            let a = base + c * rows + r;
            let (b, c2, d) = (a + 1, a + rows + 1, a + rows);
            for t in [[a, d, c2], [a, c2, b]] {
                let [p, q, r] = t.map(|k| out.positions[k as usize]);
                if (q - p).cross(r - p).length_squared() > 1e-13 {
                    out.triangle(t[0], t[1], t[2]);
                }
            }
        }
    }
}

/// Merges points that are closer together than `shortest`, so that a rim fits round the corners.
fn without_short_edges(ring: &[Vec2], shortest: f32) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::with_capacity(ring.len());
    for p in ring {
        match out.last_mut() {
            Some(last) if last.distance(*p) < shortest => *last = (*last + *p) / 2.0,
            _ => out.push(*p),
        }
    }
    while out.len() > 3 && out[0].distance(out[out.len() - 1]) < shortest {
        out.pop();
    }
    out
}

/// The widest rim up to `wanted` that fits into the narrowest stroke, and the shape made ready for it.
fn fit_rim(shape: &Shape2, wanted: f32) -> (Shape2, f32) {
    let clean = |ring: &Vec<Vec2>| without_short_edges(ring, wanted * 0.5);
    let shape = Shape2 {
        outer: clean(&shape.outer),
        holes: shape.holes.iter().map(clean).collect(),
    };
    let rings = || std::iter::once(&shape.outer).chain(&shape.holes);
    // Moved corners must stay clear of every old edge, or the two sides of a stroke run into each other.
    // They are tested with some reserve.
    let fits = |width: f32| {
        rings().all(|ring| {
            offset_left(ring, width * 1.25)
                .iter()
                .all(|p| rings().all(|other| ring_distance(other, *p) > width))
        })
    };
    let mut width = wanted;
    for _ in 0..7 {
        if fits(width) {
            return (shape, width);
        }
        width *= 0.65;
    }
    (shape, 0.0)
}

/// Distance from a point to the nearest edge of a ring.
fn ring_distance(ring: &[Vec2], p: Vec2) -> f32 {
    (0..ring.len())
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
            let along = (p - a).dot(b - a) / (b - a).length_squared().max(1e-12);
            p.distance_squared(a.lerp(b, along.clamp(0.0, 1.0)))
        })
        .fold(f32::MAX, f32::min)
        .sqrt()
}

/// Shapes that stand on a surface: from `z0` (sink it a little) up to `z1` with a rounded rim.
pub fn raised(shapes: &[Shape2], z0: f32, z1: f32, bevel: f32) -> MeshData {
    let mut out = MeshData::default();
    for shape in shapes {
        let (shape, bevel) = fit_rim(shape, bevel.min((z1 - z0) * 0.9));
        let section = Profile::line_with(&rim(z0, z1, bevel.max(1e-3)), 0.9);
        for ring in std::iter::once(&shape.outer).chain(&shape.holes) {
            wrap(&mut out, ring, &section);
        }
        let top = offset_left(&shape.outer, bevel);
        let holes: Vec<Vec<Vec2>> = shape.holes.iter().map(|h| offset_left(h, bevel)).collect();
        face(&mut out, &top, &holes, z1, true);
        face(&mut out, &shape.outer, &shape.holes, z0, false);
    }
    out
}

/// Foil, ink or a label on a surface: like [`raised`], but too thin for a rounded rim and without its hidden
/// underside.
pub fn stamped(shapes: &[Shape2], z0: f32, z1: f32) -> MeshData {
    let mut out = MeshData::default();
    let section = Profile::line(&[Vec2::new(0.0, z0), Vec2::new(0.0, z1)]);
    for shape in shapes {
        for ring in std::iter::once(&shape.outer).chain(&shape.holes) {
            wrap(&mut out, ring, &section);
        }
        face(&mut out, &shape.outer, &shape.holes, z1, true);
    }
    out
}

/// Wall from `z0` to `z1` with a rounded upper edge.
fn rim(z0: f32, z1: f32, bevel: f32) -> Vec<Vec2> {
    let mut line = vec![Vec2::new(0.0, z0)];
    for k in 0..=2 {
        let a = std::f32::consts::FRAC_PI_2 * k as f32 / 2.0;
        line.push(Vec2::new(
            bevel * (a.cos() - 1.0),
            z1 - bevel + bevel * a.sin(),
        ));
    }
    line
}

/// Prints shapes on a panel without any thickness: the panel gets holes that the shapes fill exactly, so
/// nothing flickers and the edges stay sharp from any distance. Shapes may lie inside the holes of others.
pub fn inlay(panel: &[Vec2], shapes: &[Shape2], z: f32) -> Carved {
    carve(panel, shapes, z, 0.0, 0.0)
}

/// A panel with shapes cut into it.
pub struct Carved {
    /// The panel around the shapes, and the islands inside them.
    pub panel: MeshData,
    /// Walls and floor of the cuts, usually painted.
    pub cut: MeshData,
}

/// Cuts shapes into a panel whose surface is at `z`. The walls lean by `draft` (distance per depth) and
/// have a small rounding at the top that belongs to the cut. Shapes may lie inside the holes of others.
pub fn carve(panel: &[Vec2], shapes: &[Shape2], z: f32, depth: f32, draft: f32) -> Carved {
    let mut out = Carved {
        panel: MeshData::default(),
        cut: MeshData::default(),
    };
    let fitted: Vec<(Shape2, f32)> = shapes.iter().map(|s| fit_rim(s, depth * draft)).collect();
    // What stays of the surface: the panel, and an island in every hole of a shape.
    let islands: Vec<Vec<Vec2>> = fitted
        .iter()
        .flat_map(|(s, _)| s.holes.iter().map(|h| super::poly::ccw(h.clone())))
        .collect();
    let mut cuts: Vec<Vec<Vec<Vec2>>> = vec![Vec::new(); islands.len() + 1];
    for (shape, lean) in &fitted {
        let outer = super::poly::cw(shape.outer.clone());
        let home = islands
            .iter()
            .position(|i| contains(i, shape.outer[0]))
            .map_or(0, |i| i + 1);
        // Seen from the hole the wall faces inward: a clockwise ring with the section going down.
        let wall = Profile::line_with(
            &[
                Vec2::new(*lean, z - depth),
                Vec2::new(lean * 0.25, z - depth * 0.12),
                Vec2::new(0.0, z),
            ],
            1.2,
        );
        if depth > 0.0 {
            wrap(&mut out.cut, &outer, &wall);
            for hole in &shape.holes {
                wrap(&mut out.cut, &super::poly::ccw(hole.clone()), &wall);
            }
        }
        let floor = offset_left(&shape.outer, *lean);
        let floor_holes: Vec<Vec<Vec2>> =
            shape.holes.iter().map(|h| offset_left(h, *lean)).collect();
        face(&mut out.cut, &floor, &floor_holes, z - depth, true);
        cuts[home].push(outer);
    }
    let mut cuts = cuts.into_iter();
    face(
        &mut out.panel,
        panel,
        &cuts.next().unwrap_or_default(),
        z,
        true,
    );
    for (island, cuts) in islands.iter().zip(cuts) {
        face(&mut out.panel, island, &cuts, z, true);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::geom::glyph::{Face, text};
    use crate::toys::geom::poly::rounded_rect;

    #[test]
    fn raised_letters_are_closed() {
        for c in "ABEGKMQRSW0348".chars() {
            let shapes = text(&c.to_string(), Face::Serif, 5.0);
            let mesh = raised(&shapes, -0.02, 0.25, 0.05);
            let report = analyze(&mesh);
            assert_eq!(report.open_edges, 0, "{c} {report:?}");
            assert!(report.volume > 1.0, "{c} {report:?}");
            assert!(report.triangles < 1600, "{c} {}", report.triangles);
        }
    }

    #[test]
    fn a_carved_panel_has_no_gaps_between_panel_and_cut() {
        let panel = rounded_rect(Vec2::splat(-3.0), Vec2::splat(3.0), 0.4, 3);
        for c in "ABGRS8".chars() {
            let shapes = text(&c.to_string(), Face::Serif, 4.0);
            let shapes: Vec<Shape2> = shapes
                .iter()
                .map(|s| s.map(|p| p - Vec2::new(0.0, 2.0)))
                .collect();
            let carved = carve(&panel, &shapes, 0.0, 0.2, 0.4);
            let mut all = carved.panel.clone();
            all.append(&carved.cut, Transform::IDENTITY);
            let report = analyze(&all);
            // Only the outer border of the panel is open.
            assert_eq!(report.open_edges, panel.len(), "{c} {report:?}");
            assert_eq!(report.flipped, 0, "{c} {report:?}");
        }
    }
}
