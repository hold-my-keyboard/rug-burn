//! Books: hardcovers with a rounded spine, hinge grooves and head bands, paperbacks, notebooks with a wire
//! binding, stacks, and an open book lying on its face as a ramp.

mod open;

pub use open::{notebook, open_book};

use super::geom::bend::slice;
use super::geom::carve::stamped;
use super::geom::glyph::{bounds, fit};
use super::geom::poly::{arc, circle, rounded_rect};
use super::geom::shapes::extrude;
use super::geom::{Face, Rng, Shape2, rounded_corners, text};
use super::pictures::Picture;
use super::stationery::wire;
use super::toy::{Group, Toy, density};
use crate::mesh::MeshData;
use crate::piece::Detail;
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::arena::PropKind;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI};

/// How far boards stick out over the pages.
const OVERHANG: f32 = 0.32;
/// Height of stamped titles above the cover.
const FOIL: f32 = 0.03;
/// Books thinner than this are paperbacks.
const THIN: f32 = 1.8;

/// Cover colour, colour of the print, colour of the second print.
const COVERS: [[[u8; 3]; 3]; 10] = [
    [[138, 32, 36], [232, 190, 96], [246, 238, 214]],
    [[28, 58, 104], [236, 198, 92], [214, 226, 236]],
    [[34, 88, 62], [240, 214, 130], [232, 240, 224]],
    [[230, 170, 44], [60, 34, 24], [168, 44, 30]],
    [[58, 44, 84], [220, 206, 240], [240, 150, 90]],
    [[214, 96, 52], [252, 238, 206], [56, 36, 40]],
    [[44, 46, 54], [226, 226, 220], [214, 62, 48]],
    [[92, 154, 170], [250, 246, 230], [28, 60, 86]],
    [[232, 224, 204], [150, 42, 38], [44, 74, 96]],
    [[176, 72, 104], [252, 232, 222], [70, 26, 48]],
];

/// Invented titles, with the picture that goes with them.
const TITLES: [(&str, &str, Picture); 16] = [
    ("MOON", "FARM", Picture::Moon),
    ("THE OWL", "CLOCK", Picture::Owl),
    ("CAPTAIN", "TOAST", Picture::Boat),
    ("ROCKET", "PICNIC", Picture::Rocket),
    ("GIANT", "PEARS", Picture::Pear),
    ("LOST", "KEYS", Picture::Key),
    ("WHALE", "SONGS", Picture::Whale),
    ("GHOST", "SOUP", Picture::Ghost),
    ("KING OF", "KITES", Picture::Queen),
    ("RAINY", "DAYS", Picture::Umbrella),
    ("CATS OF", "THE SEA", Picture::Cat),
    ("STAR", "ATLAS", Picture::Star),
    ("TREE", "HOUSES", Picture::Tree),
    ("ONE BIG", "FISH", Picture::Fish),
    ("LITTLE", "TUNES", Picture::Note),
    ("ICE FOR", "LUNCH", Picture::IceCream),
];

/// A closed book lying on its back. `size` is from the spine (at `-X`) to the open edge, thickness, and the
/// height of its pages (top towards `-Z`). The seed picks title, colours and binding.
pub fn book(size: Vec3, seed: u32, detail: Detail) -> Toy {
    bound(size, seed, true, detail)
}

/// Like [`book`], for a place between others: the same book, but nothing is printed on its front.
pub fn shelved_book(size: Vec3, seed: u32, detail: Detail) -> Toy {
    bound(size, seed, false, detail)
}

fn bound(size: Vec3, seed: u32, front: bool, detail: Detail) -> Toy {
    let mut toy = Toy::new(PropKind::Book, size.element_product() * density::PAPER).tough(0.0);
    toy.standing_box(size, GroundSurface::Paper);
    if !detail.visuals() {
        return toy;
    }
    let mut rng = Rng::new(seed ^ 0xB00C);
    let [cover, print, second] = COVERS[rng.below(COVERS.len() as u32) as usize];
    let title = TITLES[rng.below(TITLES.len() as u32) as usize];
    let hard = size.y >= THIN;
    let case = Case::new(size, hard);

    toy.part(
        "cover",
        case.cover(),
        Surface::tinted(SurfaceKind::BookCover, cover).seeded(rng.below(3) as u8),
    );
    toy.part("pages", case.pages(), SurfaceKind::PaperEdge);
    if hard {
        toy.part(
            "head_band",
            case.head_bands(),
            Surface::tinted(SurfaceKind::BookCover, second),
        );
        if rng.chance(0.4) {
            toy.part(
                "ribbon",
                case.ribbon(),
                Surface::tinted(SurfaceKind::BookCover, [176, 28, 36]),
            );
        }
    }
    let layout = rng.below(4);
    let (first_ink, second_ink) = case.print(title, front.then_some(layout));
    let ink = |color| Surface::tinted(SurfaceKind::BookCover, color);
    for (mesh, color) in [(first_ink, print), (second_ink, second)] {
        if !mesh.is_empty() {
            toy.part("print", mesh, ink(color));
        }
    }
    toy
}

/// The cross-section of a book and everything that is made from it.
struct Case {
    size: Vec3,
    hard: bool,
    /// Thickness of a board.
    board: f32,
    /// How far the spine bulges.
    bulge: f32,
}

impl Case {
    fn new(size: Vec3, hard: bool) -> Self {
        Self {
            size,
            hard,
            board: if hard {
                (size.y * 0.11).clamp(0.2, 0.34)
            } else {
                (size.y * 0.08).clamp(0.05, 0.09)
            },
            bulge: if hard { size.y * 0.13 } else { size.y * 0.015 },
        }
    }

    /// Circle that the outside of the spine lies on: its middle and radius.
    fn spine(&self) -> (Vec2, f32) {
        let half = self.size.y / 2.0;
        let radius = (half * half + self.bulge * self.bulge) / (2.0 * self.bulge);
        let left = -self.size.x / 2.0;
        (Vec2::new(left + radius, half), radius)
    }

    /// Points on the spine `inside` of its outer surface, from the bottom to the top.
    fn spine_arc(&self, inside: f32, segments: u32) -> Vec<Vec2> {
        let (center, radius) = self.spine();
        let r = radius - inside;
        let reach = ((self.size.y / 2.0 - inside) / r).clamp(-1.0, 1.0).asin();
        arc(center, r, PI + reach, PI - reach, segments)
    }

    /// Both boards, the hinges and the spine as one bent sheet, seen along `Z`.
    fn cover(&self) -> MeshData {
        let v = Vec2::new;
        let (right, top, t) = (self.size.x / 2.0, self.size.y, self.board);
        let shoulder = self.spine_arc(0.0, 1)[0].x;
        // The groove in which the board swings.
        let (hinge, dip) = if self.hard {
            (0.85, t * 0.62)
        } else {
            (0.5, t * 0.35)
        };
        let r = t * 0.32;
        let mut ring: Vec<(Vec2, f32)> = Vec::new();
        let groove = |ring: &mut Vec<(Vec2, f32)>, y: f32, way: f32, from_right: bool| {
            let mut points = vec![
                (v(shoulder + hinge + 0.22, y), 0.1),
                (v(shoulder + hinge - 0.12, y + way * dip), 0.12),
                (v(shoulder + 0.26, y + way * dip), 0.12),
                (v(shoulder + 0.02, y), 0.1),
            ];
            if !from_right {
                points.reverse();
            }
            ring.extend(points);
        };
        // Outside: along the top to the left, round the spine, back along the bottom.
        ring.push((v(right, top), r));
        groove(&mut ring, top, -1.0, true);
        let mut outer = self.spine_arc(0.0, 14);
        outer.reverse();
        ring.extend(outer.iter().skip(1).take(13).map(|p| (*p, 0.0)));
        groove(&mut ring, 0.0, 1.0, false);
        ring.push((v(right, 0.0), r));
        // Inside, the other way round.
        ring.push((v(right, t), r));
        ring.push((v(shoulder + 0.35, t + dip * 0.4), 0.15));
        let inner = self.spine_arc(t, 10);
        ring.extend(inner.iter().skip(1).take(9).map(|p| (*p, 0.0)));
        ring.push((v(shoulder + 0.35, top - t - dip * 0.4), 0.15));
        ring.push((v(right, top - t), r));
        let outline = rounded_corners(&ring, true, 2);
        let half = self.size.z / 2.0;
        let bevel = (t * 0.3).min(0.07);
        let mut mesh = extrude(&outline, &[], -half, half, bevel, bevel, 2);
        for uv in &mut mesh.uvs {
            *uv += Vec2::new(0.0, half);
        }
        mesh
    }

    /// The block of pages, hollow at the open edge as the spine is round.
    fn pages(&self) -> MeshData {
        let gap = if self.hard {
            self.board + 0.015
        } else {
            self.board * 0.9
        };
        let overhang = if self.hard { OVERHANG } else { 0.02 };
        let (low, high) = (gap, self.size.y - gap);
        let left = -self.size.x / 2.0 + self.board + self.bulge * 0.7 + 0.06;
        let right = self.size.x / 2.0 - overhang;
        let hollow = self.bulge * 0.8;
        let mut ring = vec![Vec2::new(left, high), Vec2::new(left, low)];
        for k in 0..=10 {
            let t = k as f32 / 10.0;
            let inward = hollow * (t * PI).sin();
            ring.push(Vec2::new(right - inward, low + (high - low) * t));
        }
        let half = self.size.z / 2.0 - overhang;
        let mut mesh = extrude(&ring, &[], -half, half, 0.0, 0.0, 1);
        paper_uvs(&mut mesh);
        mesh
    }

    /// Two striped cords at the ends of the spine.
    fn head_bands(&self) -> MeshData {
        let mut out = MeshData::default();
        for end in [-1.0, 1.0] {
            let z = end * (self.size.z / 2.0 - OVERHANG + 0.06);
            let points: Vec<Vec3> = self
                .spine_arc(self.board + 0.10, 8)
                .iter()
                .skip(1)
                .take(7)
                .map(|p| p.extend(z))
                .collect();
            out.append(&wire(&points, 0.10, 8), Transform::IDENTITY);
        }
        out
    }

    /// A bookmark that hangs out at the lower edge.
    fn ribbon(&self) -> MeshData {
        let outline = rounded_corners(
            &[
                (Vec2::new(-0.3, -1.6), 0.0),
                (Vec2::new(0.0, -1.35), 0.0),
                (Vec2::new(0.3, -1.6), 0.0),
                (Vec2::new(0.3, 1.0), 0.0),
                (Vec2::new(-0.3, 1.0), 0.0),
            ],
            true,
            1,
        );
        let flat = extrude(&outline, &[], 0.0, 0.05, 0.0, 0.0, 1);
        let end = self.size.z / 2.0 - OVERHANG;
        let y = self.size.y * 0.62;
        // Lies between the pages, then hangs down.
        let lying =
            Transform::from_xyz(0.4, y, end).with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
        super::geom::bend::along_z(&flat.transformed(lying), 0.2, |z| {
            let over = (z - end - OVERHANG).max(0.0);
            (-0.8 * over * over, -1.6 * over)
        })
    }

    /// What is stamped on the front and the spine, in two colours. Without a `layout` the front stays empty.
    fn print(&self, title: (&str, &str, Picture), layout: Option<u32>) -> (MeshData, MeshData) {
        let (mut one, mut two) = (MeshData::default(), MeshData::default());
        let left = -self.size.x / 2.0 + self.bulge + 1.3;
        let right = self.size.x / 2.0;
        // The front, seen from above: `x` to the right, `y` to the top of the page.
        let half = Vec2::new((right - left) / 2.0, self.size.z / 2.0);
        let front = Transform::from_xyz((left + right) / 2.0, self.size.y, 0.0)
            .with_rotation(Quat::from_rotation_x(-FRAC_PI_2));
        let stamp = |out: &mut MeshData, shapes: &[Shape2]| {
            out.append(&stamped(shapes, -0.03, FOIL), front);
        };
        let line = |words: &str, y: f32, height: f32, width: f32| -> Vec<Shape2> {
            let shapes = text(words, Face::Serif, height);
            let (lo, hi) = bounds(&shapes);
            let squeeze = (width / (hi.x - lo.x).max(0.01)).min(1.0);
            shapes
                .iter()
                .map(|s| {
                    s.map(|p| Vec2::new((p.x - (lo.x + hi.x) / 2.0) * squeeze, p.y * squeeze + y))
                })
                .collect()
        };
        let frame = |inset: f32, width: f32| {
            let (a, b) = (half - Vec2::splat(inset), half - Vec2::splat(inset + width));
            Shape2::with_holes(
                rounded_rect(-a, a, width * 1.5, 3),
                vec![rounded_rect(-b, b, width, 3)],
            )
        };
        let picture = |at: Vec2, size: f32| -> Vec<Shape2> {
            fit(&title.2.shapes(), size)
                .iter()
                .map(|s| s.map(|p| p + at))
                .collect()
        };
        let (w, h) = (half.x * 1.62, half.y);
        let letter = (half.x * 0.42).min(h * 0.22);
        match layout {
            None => {}
            Some(0) => {
                stamp(&mut one, &[frame(0.7, 0.14), frame(1.0, 0.07)]);
                stamp(&mut one, &line(title.0, h * 0.52, letter, w));
                stamp(
                    &mut one,
                    &line(title.1, h * 0.52 - letter * 1.35, letter, w),
                );
                stamp(&mut two, &picture(Vec2::new(0.0, -h * 0.34), half.x * 0.44));
            }
            Some(1) => {
                // A band across the cover.
                let (y0, y1) = (h * 0.16, h * 0.16 + letter * 3.1);
                let band = [
                    Shape2::solid(rounded_rect(
                        Vec2::new(-half.x + 0.25, y1 + 0.2),
                        Vec2::new(half.x - 0.25, y1 + 0.45),
                        0.05,
                        2,
                    )),
                    Shape2::solid(rounded_rect(
                        Vec2::new(-half.x + 0.25, y0 - 0.45),
                        Vec2::new(half.x - 0.25, y0 - 0.2),
                        0.05,
                        2,
                    )),
                ];
                stamp(&mut two, &band);
                stamp(&mut one, &line(title.0, y1 - letter * 1.3, letter, w));
                stamp(&mut one, &line(title.1, y1 - letter * 2.65, letter, w));
                stamp(&mut two, &picture(Vec2::new(0.0, -h * 0.42), half.x * 0.5));
            }
            Some(2) => {
                // Picture in a medal.
                let r = half.x * 0.68;
                let medal = Shape2::with_holes(
                    circle(Vec2::ZERO, r, 56),
                    vec![circle(Vec2::ZERO, r * 0.93, 56)],
                );
                stamp(&mut one, &[medal]);
                stamp(&mut two, &picture(Vec2::ZERO, r * 0.6));
                stamp(&mut one, &line(title.0, h * 0.70, letter * 0.8, w));
                stamp(
                    &mut one,
                    &line(title.1, -h * 0.70 - letter * 0.8, letter * 0.8, w),
                );
            }
            Some(_) => {
                stamp(&mut two, &picture(Vec2::new(0.0, h * 0.28), half.x * 0.62));
                stamp(&mut one, &line(title.0, -h * 0.40, letter, w));
                stamp(
                    &mut one,
                    &line(title.1, -h * 0.40 - letter * 1.35, letter, w),
                );
            }
        }
        if self.size.y > 1.2 {
            self.spine_print(title, &mut one, &mut two);
        }
        (one, two)
    }

    /// Title along the spine and two bands across it.
    fn spine_print(&self, title: (&str, &str, Picture), one: &mut MeshData, two: &mut MeshData) {
        let (center, radius) = self.spine();
        // Drawn flat, `x` down the spine and `y` across it, then laid round the spine.
        let around = |shapes: &[Shape2]| {
            let flat = stamped(shapes, -0.04, FOIL);
            let mut out = slice(&flat, Vec3::Y, 0.5);
            for (p, n) in out.positions.iter_mut().zip(&mut out.normals) {
                let angle = PI - p.y / radius;
                let away = Vec2::from_angle(angle);
                let place = center + away * (radius + p.z);
                let (across, along) = (Vec3::new(away.y, -away.x, 0.0), Vec3::Z);
                let normal = along * n.x + across * n.y + away.extend(0.0) * n.z;
                *p = place.extend(p.x);
                *n = normal.normalize_or(Vec3::X);
            }
            out
        };
        let height = (self.size.y * 0.42).min(2.2);
        let words = format!("{} {}", title.0, title.1);
        let shapes = text(&words, Face::Serif, height);
        let (lo, hi) = bounds(&shapes);
        let squeeze = (self.size.z * 0.62 / (hi.x - lo.x)).min(1.0);
        let middle = (lo + hi) / 2.0;
        // Read from the top: the text runs down, its feet towards the back cover.
        let shapes: Vec<Shape2> = shapes
            .iter()
            .map(|s| s.map(|p| (p - middle) * Vec2::splat(squeeze)))
            .collect();
        one.append(&around(&shapes), Transform::IDENTITY);
        let reach = self.size.y * 0.40;
        for at in [-0.42, 0.42] {
            let x = self.size.z * at;
            let bands: Vec<Shape2> = [x - 0.22, x + 0.22]
                .iter()
                .map(|x| {
                    Shape2::solid(rounded_rect(
                        Vec2::new(x - 0.07, -reach),
                        Vec2::new(x + 0.07, reach),
                        0.03,
                        1,
                    ))
                })
                .collect();
            two.append(&around(&bands), Transform::IDENTITY);
        }
    }
}

/// Sheets run along `U` and lie on top of each other along `V`.
fn paper_uvs(mesh: &mut MeshData) {
    for ((uv, p), n) in mesh.uvs.iter_mut().zip(&mesh.positions).zip(&mesh.normals) {
        *uv = if n.z.abs() > 0.7 {
            Vec2::new(p.x, p.y)
        } else {
            Vec2::new(p.z, p.y)
        };
    }
}

/// Books on top of each other, each turned and shifted a little. The largest lies at the bottom.
pub fn book_stack(count: u32, largest: Vec2, seed: u32, detail: Detail) -> Group {
    let mut rng = Rng::new(seed ^ 0x57AC);
    let mut group = Group::default();
    let mut y = 0.0;
    for i in 0..count {
        let shrink = 1.0 - 0.28 * i as f32 / count.max(1) as f32 * rng.range(0.6, 1.3);
        let size = Vec3::new(
            largest.x * shrink * rng.range(0.92, 1.0),
            rng.range(1.4, 4.2),
            largest.y * shrink * rng.range(0.92, 1.0),
        );
        let toy = group.add(book(
            size,
            seed.wrapping_mul(17).wrapping_add(i * 5 + 1),
            detail,
        ));
        let turn =
            Quat::from_rotation_y(rng.bell(1.0) * 0.22 + if rng.chance(0.3) { PI } else { 0.0 });
        let shift = Vec3::new(rng.bell(1.0), 0.0, rng.bell(1.0)) * 0.7;
        group.places.push((
            toy,
            Transform::from_translation(shift + Vec3::Y * y).with_rotation(turn),
        ));
        y += size.y + FOIL + 0.005;
    }
    group
}

/// Books standing upright side by side like on a shelf, backs towards `+Z`, `length` in total along `x`. The last
/// one leans against the others.
pub fn book_row(length: f32, height: f32, seed: u32, detail: Detail) -> Group {
    let mut rng = Rng::new(seed ^ 0x40F3);
    let mut group = Group::default();
    let mut x = -length / 2.0;
    let mut i = 0;
    while x < length / 2.0 - 1.5 {
        let thick = rng.range(1.5, 4.4).min(length / 2.0 - x);
        let size = Vec3::new(
            height * rng.range(0.62, 0.74),
            thick,
            height * rng.range(0.82, 1.0),
        );
        // Only the last front can be seen.
        let last = x + thick >= length / 2.0 - 1.5;
        let seed = seed.wrapping_mul(29).wrapping_add(i * 3 + 2);
        let toy = group.add(bound(size, seed, last, detail));
        // Up on the lower edge, spine to the front.
        let stand = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y));
        let at = Vec3::new(x, size.z / 2.0, rng.range(-0.4, 0.2) - size.x / 2.0);
        group
            .places
            .push((toy, Transform::from_translation(at).with_rotation(stand)));
        x += thick + FOIL * 2.0;
        i += 1;
    }
    group
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::piece::SolidShape;
    use crate::toys::geom::analyze;

    fn check(name: &str, toy: &Toy, size: Vec3, most: usize) {
        let mut all = MeshData::default();
        for part in &toy.piece.parts {
            let report = analyze(&part.mesh);
            assert_eq!(report.bad_numbers, 0, "{name} {}: {report:?}", part.name);
            assert!(report.volume > 0.0, "{name} {}: {report:?}", part.name);
            assert!(report.flipped <= 6, "{name} {}: {report:?}", part.name);
            // Print has no underside.
            let printed = part.name == "print";
            assert!(
                printed || report.open_edges == 0,
                "{name} {}: {report:?}",
                part.name
            );
            all.append(&part.mesh, part.transform);
        }
        let report = analyze(&all);
        println!(
            "{name}: {} triangles, mass {:.1}, {:?}",
            report.triangles,
            toy.mass,
            report.size()
        );
        assert!(report.triangles < most, "{name}: {}", report.triangles);
        assert!(
            (report.size() - size).abs().max_element() < 1.9,
            "{name}: {report:?}"
        );
        assert!(report.min.y > -0.35, "{name}: {report:?}");
    }

    #[test]
    fn books_are_sound() {
        for seed in 0..10 {
            let size = Vec3::new(17.0, 1.2 + seed as f32 * 0.5, 24.0);
            check("book", &book(size, seed, Detail::Full), size, 12_000);
        }
        let size = Vec3::new(22.0, 5.0, 32.0);
        check(
            "open book",
            &open_book(22.0, 16.0, 5.0, 3, Detail::Full),
            size,
            9_000,
        );
        let size = Vec3::new(15.0, 1.0, 21.0);
        check("notebook", &notebook(size, 3, Detail::Full), size, 14_000);
    }

    #[test]
    fn a_stack_does_not_overlap() {
        let stack = book_stack(6, Vec2::new(17.0, 24.0), 5, Detail::SolidsOnly);
        for pair in stack.places.windows(2) {
            let height = pair[1].1.translation.y - pair[0].1.translation.y;
            let SolidShape::Box { half } = stack.toys[pair[0].0].piece.solids[0].shape else {
                panic!("books are boxes");
            };
            assert!(height >= half.y * 2.0);
        }
    }
}
