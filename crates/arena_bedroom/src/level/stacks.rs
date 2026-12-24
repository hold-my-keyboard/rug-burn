//! Things piled up to an exact height, because a road leans on them or runs over them: books, folded
//! shirts, shoeboxes. For the physics each pile is one box.

use super::kit::{Kit, Road};
use super::route::Route;
use crate::plan::Span;
use asset_gen::pad::{Rim, pad, round_rectangle};
use asset_gen::prelude::*;
use asset_gen::toys::{books, cardboard};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::PI;

/// Pieces of the round end of a towel.
const ARC: u32 = 12;
/// Usual thickness of one book and of one folded shirt.
const BOOK: f32 = 3.2;
const SHIRT: f32 = 1.3;
/// Edge lengths of a folded shirt.
const FOLDED: Vec2 = Vec2::new(17.0, 25.0);
/// How far the lid of a shoebox stands over its sides.
const LID_OVERLAP: f32 = 0.32;
/// Height of a lid's rim, and the card on top of it.
const LID_RIM: f32 = 3.0;
const LID_CARD: f32 = 0.24;

const COLOURS: [[u8; 3]; 9] = [
    [196, 74, 62],
    [62, 104, 156],
    [226, 214, 190],
    [214, 164, 72],
    [96, 140, 118],
    [150, 92, 128],
    [222, 126, 98],
    [120, 158, 178],
    [74, 82, 104],
];

/// A small number between -1 and 1 that looks random and is always the same for the same place.
fn jitter(seed: u32, step: u32) -> f32 {
    let mut h = seed.wrapping_mul(0x9E37_79B1) ^ step.wrapping_mul(0x85EB_CA6B);
    h ^= h >> 15;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 13;
    (h % 2001) as f32 / 1000.0 - 1.0
}

/// Splits a height into layers of about `usual`, no two alike.
fn layers(height: f32, usual: f32, seed: u32) -> Vec<f32> {
    let count = (height / usual).round().max(1.0) as u32;
    let share: Vec<f32> = (0..count)
        .map(|i| 1.0 + 0.35 * jitter(seed, i + 71))
        .collect();
    let sum: f32 = share.iter().sum();
    share.into_iter().map(|s| s / sum * height).collect()
}

/// The lower side of something folded, for what reaches out over the thing below it.
fn underside(outline: &[Vec2]) -> MeshData {
    let mut mesh = MeshData::default();
    let middle = mesh.vertex(Vec3::ZERO, Vec3::NEG_Y, Vec2::ZERO);
    let ring: Vec<u32> = outline
        .iter()
        .map(|p| mesh.vertex(Vec3::new(p.x, 0.0, p.y), Vec3::NEG_Y, *p))
        .collect();
    for (i, corner) in ring.iter().enumerate() {
        mesh.triangle(middle, ring[(i + 1) % ring.len()], *corner);
    }
    mesh
}

impl Kit {
    /// A pile of books that fills a block of space exactly. The top one lies straight.
    pub fn books(&mut self, s: Span, seed: u32) {
        self.blocker(s, GroundSurface::Paper);
        if !self.detail.visuals() {
            return;
        }
        let (size, base) = (s.size(), s.base());
        // The spine runs along the longer side.
        let turned = size.x > size.z;
        let (deep, tall) = if turned {
            (size.z, size.x)
        } else {
            (size.x, size.z)
        };
        let thick = layers(size.y, BOOK, seed);
        let mut y = 0.0;
        for (i, t) in thick.iter().enumerate() {
            let step = i as u32;
            let top = i + 1 == thick.len();
            let shrink = if top {
                1.0
            } else {
                0.97 - 0.05 * jitter(seed, step).abs()
            };
            let lean = if top {
                0.0
            } else {
                0.05 * jitter(seed, step + 17)
            };
            let flip = if jitter(seed, step + 31) > 0.3 {
                std::f32::consts::PI
            } else {
                0.0
            };
            let quarter = if turned {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            };
            let size = Vec3::new(deep * shrink, t - 0.04, tall * shrink);
            let book = books::book(size, seed * 31 + step, self.detail);
            let at = Transform::from_translation(base + Vec3::Y * y)
                .with_rotation(Quat::from_rotation_y(lean + flip + quarter));
            self.decorate(book.piece, at);
            y += t;
        }
    }

    /// Books that carry a road between two distances, standing at height `base`.
    pub fn books_under(
        &mut self,
        route: &Route,
        road: &Road,
        (from, to): (f32, f32),
        base: f32,
        seed: u32,
    ) {
        if let Some(s) = below(route, road, from, to, base) {
            self.books(s, seed);
        }
    }

    /// Closed shoeboxes that carry a road, as many as fit on top of each other.
    pub fn boxes_under(
        &mut self,
        route: &Route,
        road: &Road,
        (from, to): (f32, f32),
        base: f32,
        seed: u32,
    ) {
        let Some(s) = below(route, road, from, to, base) else {
            return;
        };
        let mut y = s.min.y;
        for (i, h) in layers(s.size().y, 13.0, seed).into_iter().enumerate() {
            let one = Span::new(s.min.with_y(y), s.max.with_y(y + h));
            self.shoebox(one, seed + i as u32);
            y += h;
        }
    }

    /// A shoebox with its lid on.
    pub fn shoebox(&mut self, s: Span, seed: u32) {
        self.blocker(s, GroundSurface::Cardboard);
        if !self.detail.visuals() {
            return;
        }
        let size = s.size();
        let turned = size.z > size.x;
        let (long, deep) = if turned {
            (size.z, size.x)
        } else {
            (size.x, size.z)
        };
        let inner = Vec3::new(
            long - 2.0 * LID_OVERLAP,
            size.y - LID_CARD,
            deep - 2.0 * LID_OVERLAP,
        );
        let at =
            Transform::from_translation(s.base()).with_rotation(Quat::from_rotation_y(if turned {
                std::f32::consts::FRAC_PI_2
            } else {
                0.0
            }));
        let body = cardboard::shoebox(inner, seed, false, self.detail).piece;
        self.decorate(body, at);
        let lid = cardboard::shoebox_lid(inner, seed, self.detail).piece;
        self.decorate(lid, at * Transform::from_xyz(0.0, size.y - LID_RIM, 0.0));
    }

    /// Folded shirts side by side and on top of each other, filling a flat block of space.
    pub fn shirts(&mut self, s: Span, seed: u32) {
        self.shirts_over_rims(s, 0.0, seed);
    }

    /// The same for a block that begins between the side walls of a drawer and reaches out over them. The lowest
    /// layer goes down behind their rims, so it ends this much earlier, inside of the wood. When it ended about
    /// where the wood does, wedges of cloth came out of the wood and wedges of wood out of the cloth.
    pub fn shirts_over_rims(&mut self, s: Span, tuck: f32, seed: u32) {
        self.blocker(s, GroundSurface::Fabric);
        if !self.detail.visuals() {
            return;
        }
        let over_rims = tuck > 0.0;
        let size = s.size();
        let (nx, nz) = (
            (size.x / FOLDED.x).round().max(1.0),
            (size.z / FOLDED.y).round().max(1.0),
        );
        for i in 0..(nx * nz) as u32 {
            let (ix, iz) = ((i % nx as u32) as f32, (i / nx as u32) as f32);
            let mut y = 0.0;
            for (k, h) in layers(size.y, SHIRT, seed + i * 7).into_iter().enumerate() {
                let tuck = if k == 0 { tuck } else { 0.0 };
                let cell = Vec2::new(size.x / nx, (size.z - 2.0 * tuck) / nz);
                let middle = Vec3::new(
                    s.min.x + (ix + 0.5) * cell.x,
                    s.min.y,
                    s.min.z + tuck + (iz + 0.5) * cell.y,
                );
                let step = i * 11 + k as u32;
                let inset = 0.15 + 0.5 * jitter(seed, step).abs();
                let half = cell / 2.0 - Vec2::splat(inset);
                let outline = round_rectangle(half, 2.2);
                // Each layer goes down behind the next one's round edge.
                let mesh = pad(&outline, h + 0.3, 0.9, Rim::Round);
                let pick = (jitter(seed, i * 3 + 5).abs() * 97.0) as usize + k;
                let look = Surface::tinted(SurfaceKind::Knit, COLOURS[pick % COLOURS.len()]);
                let turn = Quat::from_rotation_y(0.02 * jitter(seed, step + 41));
                let at = Transform::from_translation(middle + Vec3::Y * (y - 0.3 + 0.02 * ix))
                    .with_rotation(turn);
                if k == 1 && over_rims {
                    self.piece.add_part("shirt", underside(&outline), look, at);
                }
                self.piece.add_part("shirt", mesh, look, at);
                y += h;
            }
        }
    }
}

impl Kit {
    /// A folded towel that fills a flat block of space. South of the block it goes on in half a circle, as
    /// wide as the block: it fits into the crook of a bend.
    pub fn towel(&mut self, s: Span, seed: u32) {
        let (half, height) = (s.size() / 2.0, s.size().y);
        // Counter-clockwise from above, around the middle of the block.
        let mut outline = vec![Vec2::new(half.x, -half.z), Vec2::new(-half.x, -half.z)];
        outline.extend((0..=ARC).map(|i| {
            let angle = PI * (1.0 + i as f32 / ARC as f32);
            Vec2::new(0.0, half.z) + Vec2::new(angle.cos(), -angle.sin()) * half.x
        }));
        let ring = |y: f32| {
            let middle = s.base() + Vec3::Y * y;
            outline
                .iter()
                .map(move |p| middle + Vec3::new(p.x, 0.0, p.y))
        };
        self.hull(
            ring(0.0).chain(ring(height)).collect(),
            GroundSurface::Fabric,
        );
        if self.detail.visuals() {
            // Its round edge begins below the block, like the shirts'.
            let mesh = pad(&outline, height + 0.3, 0.9, Rim::Round);
            let pick = (jitter(seed, 5).abs() * 97.0) as usize;
            let look = Surface::tinted(SurfaceKind::Knit, COLOURS[pick % COLOURS.len()]);
            let at = Transform::from_translation(s.base() - Vec3::Y * 0.3);
            self.piece.add_part("towel", mesh, look, at);
        }
    }
}

/// The free block below a road between two distances.
fn below(route: &Route, road: &Road, from: f32, to: f32, base: f32) -> Option<Span> {
    let half = road.width / 2.0 - 0.5;
    let (a, b) = (route.at(from), route.at(to));
    let corners = [
        a.pos - a.right() * half,
        a.pos + a.right() * half,
        b.pos - b.right() * half,
        b.pos + b.right() * half,
    ];
    let min = corners.into_iter().fold(Vec3::MAX, Vec3::min);
    let max = corners.into_iter().fold(Vec3::MIN, Vec3::max);
    let top = min.y - road.thickness - 0.15;
    (top > base + 0.8).then(|| Span::new(min.with_y(base), max.with_y(top)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_fill_the_height() {
        for height in [2.0, 9.0, 17.5, 35.0] {
            let parts = layers(height, BOOK, 5);
            assert!((parts.iter().sum::<f32>() - height).abs() < 1e-3);
            assert!(parts.iter().all(|h| *h > 0.6), "{parts:?}");
        }
    }

    /// From the wrong side it would not be there at all.
    #[test]
    fn an_underside_looks_down() {
        let mesh = underside(&round_rectangle(FOLDED / 2.0, 2.2));
        assert!(mesh.triangle_count() > 4);
        for t in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| mesh.positions[i as usize]);
            assert!((b - a).cross(c - a).y < 0.0);
        }
    }
}
