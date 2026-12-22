//! Simple pictures for wooden blocks, coins and boxes, drawn as stencils: loose shapes that never touch.
//! All fit into a square from -1 to 1.

use super::geom::Shape2;
use super::geom::glyph::fit;
use super::geom::poly::{arc, circle, ellipse, rounded_rect, star};
use super::geom::rounded_corners;
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// What a block can show. The first letter of the name is the letter that goes with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    Apple,
    Boat,
    Cat,
    Drop,
    Egg,
    Fish,
    Ghost,
    House,
    IceCream,
    Key,
    Leaf,
    Moon,
    Note,
    Owl,
    Pear,
    Queen,
    Rocket,
    Star,
    Tree,
    Umbrella,
    Van,
    Whale,
    Zigzag,
    /// These two go with any letter.
    Sun,
    Heart,
}

impl Picture {
    pub const ALL: [Self; 25] = [
        Self::Apple,
        Self::Boat,
        Self::Cat,
        Self::Drop,
        Self::Egg,
        Self::Fish,
        Self::Ghost,
        Self::House,
        Self::IceCream,
        Self::Key,
        Self::Leaf,
        Self::Moon,
        Self::Note,
        Self::Owl,
        Self::Pear,
        Self::Queen,
        Self::Rocket,
        Self::Star,
        Self::Tree,
        Self::Umbrella,
        Self::Van,
        Self::Whale,
        Self::Zigzag,
        Self::Sun,
        Self::Heart,
    ];

    /// The picture whose name starts with a letter.
    pub fn for_letter(letter: char) -> Self {
        let letter = letter.to_ascii_uppercase();
        Self::ALL
            .into_iter()
            .take(23)
            .find(|p| format!("{p:?}").starts_with(letter))
            .unwrap_or(if (letter as u32).is_multiple_of(2) {
                Self::Sun
            } else {
                Self::Heart
            })
    }

    pub fn shapes(self) -> Vec<Shape2> {
        fit(&self.draw(), 1.0)
    }

    fn draw(self) -> Vec<Shape2> {
        match self {
            Self::Apple => apple(),
            Self::Boat => boat(),
            Self::Cat => cat(),
            Self::Drop => vec![solid(drop_outline(1.0, 1.5))],
            Self::Egg => egg(),
            Self::Fish => fish(),
            Self::Ghost => ghost(),
            Self::House => house(),
            Self::IceCream => ice_cream(),
            Self::Key => key(),
            Self::Leaf => leaf(),
            Self::Moon => moon(),
            Self::Note => note(),
            Self::Owl => owl(),
            Self::Pear => pear(),
            Self::Queen => crown(),
            Self::Rocket => rocket(),
            Self::Star => vec![solid(soft(&star(5, 1.0, 0.46), 0.08))],
            Self::Tree => tree(),
            Self::Umbrella => umbrella(),
            Self::Van => van(),
            Self::Whale => whale(),
            Self::Zigzag => zigzag(),
            Self::Sun => sun(),
            Self::Heart => vec![solid(heart(1.0))],
        }
    }
}

fn v(x: f32, y: f32) -> Vec2 {
    Vec2::new(x, y)
}

fn solid(outer: Vec<Vec2>) -> Shape2 {
    Shape2::solid(outer)
}

/// Rounds every corner of a ring by the same radius.
fn soft(ring: &[Vec2], radius: f32) -> Vec<Vec2> {
    let mut corners: Vec<(Vec2, f32)> = ring.iter().map(|p| (*p, radius)).collect();
    corners.dedup_by(|a, b| a.0.distance(b.0) < 1e-3);
    rounded_corners(&corners, true, 3)
}

fn polygon(points: &[(f32, f32)], radius: f32) -> Shape2 {
    let ring: Vec<Vec2> = points.iter().map(|(x, y)| v(*x, *y)).collect();
    solid(soft(&ring, radius))
}

/// A closed curve given as a radius for every angle.
fn polar(center: Vec2, steps: u32, radius: impl Fn(f32) -> f32) -> Vec<Vec2> {
    (0..steps)
        .map(|i| {
            let a = i as f32 / steps as f32 * TAU;
            center + Vec2::from_angle(a) * radius(a)
        })
        .collect()
}

fn heart(size: f32) -> Vec<Vec2> {
    (0..40)
        .map(|i| {
            let t = i as f32 / 40.0 * TAU;
            let x = 16.0 * t.sin().powi(3);
            let y =
                13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos();
            v(x, y) * size / 16.0
        })
        .collect()
}

fn drop_outline(radius: f32, tip: f32) -> Vec<Vec2> {
    let mut ring = arc(v(0.0, 0.0), radius, PI + 0.5, TAU - 0.5 + 1.0, 20);
    ring.push(v(radius * 0.28, tip * 0.95));
    ring.push(v(0.0, tip * 1.25));
    ring.push(v(-radius * 0.28, tip * 0.95));
    soft(&ring, 0.06)
}

fn apple() -> Vec<Shape2> {
    let body = polar(Vec2::ZERO, 44, |a| {
        // Two humps on top, a shallow dent below.
        let top = (-((a - FRAC_PI_2) / 0.34).powi(2)).exp() * 0.26;
        let bottom = (-((a - 3.0 * FRAC_PI_2) / 0.26).powi(2)).exp() * 0.12;
        0.92 - top - bottom + 0.06 * (2.0 * a).cos()
    });
    let leaf = lens(v(0.08, 0.92), v(0.72, 1.32), 0.17);
    vec![solid(body), solid(leaf)]
}

/// Two arcs that meet in points: leaves, eyes, fish.
fn lens(a: Vec2, b: Vec2, bulge: f32) -> Vec<Vec2> {
    let side = (b - a).perp().normalize_or_zero();
    let along = |t: f32, sign: f32| a.lerp(b, t) + side * (sign * bulge * (t * PI).sin());
    let n = 10;
    (0..n)
        .map(|i| along(i as f32 / n as f32, -1.0))
        .chain((0..n).map(|i| along(1.0 - i as f32 / n as f32, 1.0)))
        .collect()
}

fn boat() -> Vec<Shape2> {
    vec![
        polygon(
            &[(-1.0, -0.42), (1.0, -0.42), (0.62, -1.0), (-0.62, -1.0)],
            0.10,
        ),
        polygon(&[(0.08, -0.26), (0.92, -0.26), (0.08, 1.0)], 0.06),
        polygon(&[(-0.08, -0.26), (-0.08, 0.72), (-0.68, -0.26)], 0.06),
    ]
}

fn cat() -> Vec<Shape2> {
    let mut head = vec![v(-0.86, 1.0), v(-0.38, 0.66), v(0.38, 0.66), v(0.86, 1.0)];
    head.reverse();
    head.extend(arc(v(0.0, -0.08), 0.92, PI - 0.55, TAU + 0.55, 24));
    let nose = soft(&[v(-0.13, -0.18), v(0.13, -0.18), v(0.0, -0.36)], 0.03);
    vec![Shape2::with_holes(
        soft(&head, 0.05),
        vec![
            ellipse(v(-0.36, 0.14), v(0.13, 0.19), 14),
            ellipse(v(0.36, 0.14), v(0.13, 0.19), 14),
            nose,
        ],
    )]
}

fn egg() -> Vec<Shape2> {
    // Cracked open: two halves with matching teeth.
    let teeth: Vec<Vec2> = (0..=8)
        .map(|i| {
            let x = -0.76 + 1.52 * i as f32 / 8.0;
            v(x, if i % 2 == 0 { 0.0 } else { 0.22 })
        })
        .collect();
    let gap = v(0.0, 0.09);
    let mut upper: Vec<Vec2> = teeth.iter().map(|p| *p + gap).collect();
    upper.extend((1..12).map(|i| {
        let a = PI * i as f32 / 12.0;
        v(0.76 * a.cos(), 0.09 + 1.05 * a.sin())
    }));
    let mut lower: Vec<Vec2> = teeth.iter().rev().map(|p| *p - gap).collect();
    lower.extend((1..12).map(|i| {
        let a = PI + PI * i as f32 / 12.0;
        v(0.76 * a.cos(), -0.09 + 0.78 * a.sin())
    }));
    vec![solid(upper), solid(lower)]
}

fn fish() -> Vec<Shape2> {
    let body = lens(v(-1.0, 0.0), v(0.52, 0.0), 0.52);
    vec![
        Shape2::with_holes(body, vec![circle(v(-0.62, 0.10), 0.085, 12)]),
        polygon(
            &[(0.52, 0.0), (1.02, 0.50), (0.88, 0.0), (1.02, -0.50)],
            0.05,
        ),
        solid(circle(v(-0.92, 0.62), 0.10, 14)),
        solid(circle(v(-0.72, 0.86), 0.07, 12)),
    ]
}

fn ghost() -> Vec<Shape2> {
    let mut ring = arc(v(0.0, 0.25), 0.72, 0.0, PI, 18);
    ring.push(v(-0.72, -0.92));
    for i in 0..3 {
        let x = -0.72 + 0.48 * i as f32;
        ring.extend([v(x + 0.24, -0.66), v(x + 0.48, -0.92)]);
    }
    let eye = |x| ellipse(v(x, 0.32), v(0.12, 0.18), 14);
    vec![Shape2::with_holes(
        soft(&ring, 0.06),
        vec![
            eye(-0.27),
            eye(0.27),
            ellipse(v(0.0, -0.08), v(0.12, 0.09), 12),
        ],
    )]
}

fn house() -> Vec<Shape2> {
    vec![
        polygon(&[(-1.0, 0.16), (1.0, 0.16), (0.0, 1.0)], 0.06),
        Shape2::with_holes(
            soft(
                &[v(-0.76, -1.0), v(0.76, -1.0), v(0.76, 0.0), v(-0.76, 0.0)],
                0.05,
            ),
            vec![
                soft(
                    &[
                        v(-0.52, -0.92),
                        v(-0.12, -0.92),
                        v(-0.12, -0.28),
                        v(-0.52, -0.28),
                    ],
                    0.04,
                ),
                soft(
                    &[
                        v(0.18, -0.62),
                        v(0.56, -0.62),
                        v(0.56, -0.24),
                        v(0.18, -0.24),
                    ],
                    0.04,
                ),
            ],
        ),
    ]
}

fn ice_cream() -> Vec<Shape2> {
    let mut scoop = arc(v(0.0, 0.38), 0.56, -0.35, PI + 0.35, 20);
    scoop.extend([v(-0.26, 0.05), v(0.0, 0.17), v(0.26, 0.05)]);
    vec![
        solid(soft(&scoop, 0.05)),
        polygon(
            &[
                (-0.48, -0.02),
                (-0.24, -0.08),
                (0.0, 0.03),
                (0.24, -0.08),
                (0.48, -0.02),
                (0.0, -1.1),
            ],
            0.05,
        ),
        solid(circle(v(0.0, 1.10), 0.13, 14)),
    ]
}

fn key() -> Vec<Shape2> {
    let mut ring = arc(
        v(0.0, 0.55),
        0.45,
        -FRAC_PI_2 + 0.28,
        TAU - FRAC_PI_2 - 0.28,
        24,
    );
    ring.extend([
        v(-0.12, -1.0),
        v(0.12, -1.0),
        v(0.12, -0.92),
        v(0.44, -0.92),
        v(0.44, -0.70),
        v(0.12, -0.70),
        v(0.12, -0.54),
        v(0.34, -0.54),
        v(0.34, -0.32),
        v(0.12, -0.32),
    ]);
    vec![Shape2::with_holes(
        soft(&ring, 0.03),
        vec![circle(v(0.0, 0.60), 0.20, 16)],
    )]
}

fn leaf() -> Vec<Shape2> {
    // Two halves with the rib between them.
    let half = |side: f32| {
        let ring: Vec<Vec2> = (0..=12)
            .map(|i| {
                let t = i as f32 / 12.0;
                let bulge = 0.62 * (t * PI).sin().max(0.0).powf(0.8);
                v((0.045 + bulge) * side, -0.72 + 1.72 * t)
            })
            .collect();
        solid(soft(&ring, 0.02))
    };
    vec![
        half(1.0),
        half(-1.0),
        polygon(
            &[(-0.05, -1.0), (0.05, -1.0), (0.05, -0.78), (-0.05, -0.78)],
            0.02,
        ),
    ]
}

fn moon() -> Vec<Shape2> {
    let mut ring = arc(Vec2::ZERO, 1.0, 0.95, TAU - 0.95, 30);
    let (from, to) = (ring[ring.len() - 1], ring[0]);
    let center = v(0.52, 0.0);
    let radius = center.distance(from);
    let (a, b) = ((from - center).to_angle(), (to - center).to_angle());
    ring.extend(
        arc(center, radius, a + TAU, b, 20)
            .into_iter()
            .skip(1)
            .take(19),
    );
    vec![
        solid(ring),
        solid(
            star(5, 0.24, 0.10)
                .into_iter()
                .map(|p| p + v(0.62, 0.16))
                .collect(),
        ),
    ]
}

fn note() -> Vec<Shape2> {
    let mut ring = arc(v(-0.56, -0.68), 0.32, 0.4, TAU - 0.1, 18);
    ring.truncate(18);
    let left = solid(ellipse(v(-0.60, -0.70), v(0.36, 0.27), 20));
    let right = solid(ellipse(v(0.52, -0.52), v(0.36, 0.27), 20));
    vec![
        left,
        right,
        polygon(
            &[
                (-0.38, -0.36),
                (-0.24, -0.36),
                (-0.24, 0.50),
                (0.74, 0.70),
                (0.74, -0.18),
                (0.88, -0.18),
                (0.88, 1.05),
                (-0.38, 0.80),
            ],
            0.03,
        ),
    ]
}

fn owl() -> Vec<Shape2> {
    let mut ring = vec![v(0.62, 1.0), v(0.30, 0.80), v(-0.30, 0.80), v(-0.62, 1.0)];
    ring.extend(
        arc(Vec2::ZERO, 1.0, PI - 0.6, TAU + 0.6, 26)
            .into_iter()
            .map(|p| v(p.x * 0.78, p.y * 0.95 - 0.05)),
    );
    let eye = |x: f32| circle(v(x, 0.30), 0.27, 20);
    let beak = soft(&[v(-0.10, 0.02), v(0.10, 0.02), v(0.0, -0.20)], 0.02);
    vec![
        Shape2::with_holes(soft(&ring, 0.05), vec![eye(-0.33), eye(0.33), beak]),
        solid(circle(v(-0.30, 0.28), 0.12, 14)),
        solid(circle(v(0.30, 0.28), 0.12, 14)),
    ]
}

fn pear() -> Vec<Shape2> {
    let body = polar(v(0.0, -0.3), 44, |a| {
        let up = (a - FRAC_PI_2).cos();
        0.68 + 0.42 * up.max(0.0).powi(3) - 0.10 * (1.0 - up.abs()).powi(2) * up.max(0.0)
    });
    vec![
        solid(body),
        polygon(
            &[(-0.05, 0.86), (0.06, 0.84), (0.16, 1.16), (0.04, 1.18)],
            0.02,
        ),
        solid(lens(v(0.18, 0.98), v(0.72, 1.12), 0.12)),
    ]
}

fn crown() -> Vec<Shape2> {
    let mut out = vec![
        polygon(
            &[
                (-0.82, -0.34),
                (0.82, -0.34),
                (1.0, 0.56),
                (0.48, 0.12),
                (0.0, 0.82),
                (-0.48, 0.12),
                (-1.0, 0.56),
            ],
            0.04,
        ),
        polygon(
            &[(-0.82, -0.78), (0.82, -0.78), (0.82, -0.48), (-0.82, -0.48)],
            0.05,
        ),
    ];
    for (x, y) in [(-1.02, 0.76), (0.0, 1.02), (1.02, 0.76)] {
        out.push(solid(circle(v(x, y), 0.12, 14)));
    }
    out
}

fn rocket() -> Vec<Shape2> {
    let mut hull = Vec::new();
    for i in 0..=10 {
        let t = i as f32 / 10.0;
        hull.push(v(0.34 * (1.0 - t.powi(2)), 0.10 + 0.95 * t));
    }
    let mut ring = vec![v(-0.34, -0.55), v(0.34, -0.55)];
    ring.extend(hull.iter().copied());
    ring.extend(hull.iter().rev().skip(1).map(|p| v(-p.x, p.y)));
    let fin = |side: f32| {
        let ring: Vec<Vec2> = [(0.42, -0.02), (0.42, -0.55), (0.80, -0.82), (0.72, -0.38)]
            .map(|(x, y)| v(x * side, y))
            .to_vec();
        solid(soft(&ring, 0.04))
    };
    vec![
        Shape2::with_holes(soft(&ring, 0.03), vec![circle(v(0.0, 0.26), 0.15, 16)]),
        fin(1.0),
        fin(-1.0),
        polygon(&[(-0.20, -0.66), (0.20, -0.66), (0.0, -1.12)], 0.04),
    ]
}

fn sun() -> Vec<Shape2> {
    let mut out = vec![solid(circle(Vec2::ZERO, 0.50, 28))];
    for i in 0..8 {
        let turn = Vec2::from_angle(i as f32 / 8.0 * TAU);
        let ray = [v(0.62, -0.12), v(1.0, -0.05), v(1.0, 0.05), v(0.62, 0.12)];
        out.push(solid(soft(&ray.map(|p| turn.rotate(p)), 0.03)));
    }
    out
}

fn tree() -> Vec<Shape2> {
    vec![
        polygon(&[(-0.50, 0.34), (0.50, 0.34), (0.0, 1.0)], 0.05),
        polygon(
            &[(-0.68, -0.20), (0.68, -0.20), (0.30, 0.26), (-0.30, 0.26)],
            0.05,
        ),
        polygon(
            &[(-0.86, -0.74), (0.86, -0.74), (0.46, -0.28), (-0.46, -0.28)],
            0.05,
        ),
        polygon(
            &[(-0.14, -1.06), (0.14, -1.06), (0.14, -0.82), (-0.14, -0.82)],
            0.03,
        ),
    ]
}

fn umbrella() -> Vec<Shape2> {
    let mut top = arc(v(0.0, 0.0), 0.96, 0.0, PI, 26);
    for i in 0..4 {
        let x = -0.96 + 0.48 * i as f32;
        top.extend(
            arc(v(x + 0.24, -0.02), 0.24, PI, 0.0, 6)
                .into_iter()
                .skip(1)
                .take(5)
                .map(|p| v(p.x, p.y * 0.6)),
        );
        if i < 3 {
            top.push(v(x + 0.48, -0.03));
        }
    }
    let mut stick = vec![v(-0.05, -0.14), v(-0.05, -0.80)];
    stick.extend(arc(v(-0.24, -0.80), 0.19, 0.0, -PI, 8));
    stick.push(v(-0.53, -0.80));
    stick.extend(arc(v(-0.24, -0.80), 0.29, -PI, 0.0, 10));
    stick.push(v(0.05, -0.14));
    vec![solid(top), solid(stick)]
}

fn van() -> Vec<Shape2> {
    let body = rounded_corners(
        &[
            (v(-1.0, -0.42), 0.06),
            (v(1.0, -0.42), 0.10),
            (v(1.0, 0.02), 0.16),
            (v(0.66, 0.52), 0.14),
            (v(-1.0, 0.52), 0.14),
        ],
        true,
        3,
    );
    let window = |x0: f32, x1: f32| rounded_rect(v(x0, 0.06), v(x1, 0.36), 0.05, 2);
    let front = soft(
        &[v(0.42, 0.06), v(0.80, 0.06), v(0.60, 0.36), v(0.42, 0.36)],
        0.04,
    );
    vec![
        Shape2::with_holes(body, vec![window(-0.84, -0.34), window(-0.22, 0.28), front]),
        solid(circle(v(-0.52, -0.66), 0.20, 20)),
        solid(circle(v(0.52, -0.66), 0.20, 20)),
    ]
}

fn whale() -> Vec<Shape2> {
    let mut body = arc(v(-0.18, -0.12), 0.66, PI * 0.98, PI * 0.10, 18);
    body.extend([
        v(0.72, 0.18),
        v(0.60, 0.52),
        v(0.80, 0.46),
        v(1.0, 0.58),
        v(0.92, 0.12),
        v(0.72, -0.22),
    ]);
    body.extend(
        arc(v(-0.10, -0.12), 0.72, -0.5, -PI * 0.98, 14)
            .into_iter()
            .map(|p| v(p.x, -0.12 + (p.y + 0.12) * 0.72)),
    );
    vec![
        Shape2::with_holes(soft(&body, 0.05), vec![circle(v(-0.50, -0.04), 0.075, 12)]),
        solid(lens(v(-0.18, 0.62), v(-0.52, 0.98), 0.09)),
        solid(lens(v(-0.10, 0.62), v(0.24, 0.98), 0.09)),
    ]
}

fn zigzag() -> Vec<Shape2> {
    [0.46, -0.16, -0.78]
        .into_iter()
        .map(|y| {
            let top: Vec<Vec2> = (0..=6)
                .map(|i| {
                    v(
                        -1.0 + i as f32 / 3.0,
                        y + if i % 2 == 0 { 0.0 } else { 0.32 },
                    )
                })
                .collect();
            let ring: Vec<Vec2> = top
                .iter()
                .copied()
                .chain(top.iter().rev().map(|p| *p + v(0.0, 0.26)))
                .collect();
            solid(soft(&ring, 0.02))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toys::geom::analyze;
    use crate::toys::geom::carve::carve;
    use crate::toys::geom::poly::signed_area;

    #[test]
    fn every_letter_has_a_picture_and_most_have_their_own() {
        let own = ('A'..='Z')
            .filter(|c| !matches!(Picture::for_letter(*c), Picture::Sun | Picture::Heart))
            .count();
        assert!(own >= 22, "{own}");
        assert_eq!(Picture::for_letter('r'), Picture::Rocket);
    }

    #[test]
    fn pictures_can_be_carved_without_gaps() {
        let panel = rounded_rect(Vec2::splat(-1.4), Vec2::splat(1.4), 0.1, 2);
        for picture in Picture::ALL {
            let shapes = picture.shapes();
            assert!(
                shapes.iter().all(|s| signed_area(&s.outer) > 0.001),
                "{picture:?}"
            );
            let carved = carve(&panel, &shapes, 0.0, 0.06, 0.2);
            let mut all = carved.panel.clone();
            all.append(&carved.cut, Transform::IDENTITY);
            let report = analyze(&all);
            assert_eq!(report.open_edges, panel.len(), "{picture:?} {report:?}");
            assert_eq!(report.flipped, 0, "{picture:?} {report:?}");
            assert!(report.triangles < 1800, "{picture:?} {}", report.triangles);
        }
    }
}
