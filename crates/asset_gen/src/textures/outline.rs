//! Outlines as plain polygons, and distances to them.

use super::text::Font;
use tiny_skia::{Path, PathSegment, Point};

/// Closed loops of points. Loops that run the other way round are holes.
pub type Loops = Vec<Vec<[f32; 2]>>;

/// How many straight pieces a curve is cut into.
const CURVE_STEPS: usize = 10;

/// Replaces the curves of a path by short straight pieces.
pub fn flatten(path: &Path) -> Loops {
    let mut loops: Loops = Vec::new();
    let mut last = Point::from_xy(0.0, 0.0);
    let push = |loops: &mut Loops, p: Point| {
        if let Some(l) = loops.last_mut() {
            l.push([p.x, p.y]);
        }
    };
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                loops.push(vec![[p.x, p.y]]);
                last = p;
            }
            PathSegment::LineTo(p) => {
                push(&mut loops, p);
                last = p;
            }
            PathSegment::QuadTo(a, p) => {
                for i in 1..=CURVE_STEPS {
                    let t = i as f32 / CURVE_STEPS as f32;
                    let (u, v) = ((1.0 - t) * (1.0 - t), 2.0 * t * (1.0 - t));
                    let at = |l: f32, a: f32, p: f32| u * l + v * a + t * t * p;
                    push(
                        &mut loops,
                        Point::from_xy(at(last.x, a.x, p.x), at(last.y, a.y, p.y)),
                    );
                }
                last = p;
            }
            PathSegment::CubicTo(a, b, p) => {
                for i in 1..=CURVE_STEPS {
                    let t = i as f32 / CURVE_STEPS as f32;
                    let s = 1.0 - t;
                    let at = |l: f32, a: f32, b: f32, p: f32| {
                        s * s * s * l + 3.0 * s * s * t * a + 3.0 * s * t * t * b + t * t * t * p
                    };
                    push(
                        &mut loops,
                        Point::from_xy(at(last.x, a.x, b.x, p.x), at(last.y, a.y, b.y, p.y)),
                    );
                }
                last = p;
            }
            PathSegment::Close => {}
        }
    }
    for l in &mut loops {
        // The last point is the first one again.
        if l.len() > 1 {
            let (first, end) = (l[0], l[l.len() - 1]);
            if (first[0] - end[0]).abs() + (first[1] - end[1]).abs() < 1e-5 {
                l.pop();
            }
        }
    }
    loops.retain(|l| l.len() > 2);
    loops
}

/// A letter as polygons for extruding or engraving: y up, foot on the origin, capital letters 1 high.
/// The second value is the width the letter takes up in a line.
pub fn letter(font: Font, letter: char) -> (Loops, f32) {
    let size = 1.0 / font.capital_height();
    let Some(line) = font.line(&letter.to_string(), 0.0) else {
        return (Vec::new(), 0.35);
    };
    let mut loops = flatten(&line.path);
    for p in loops.iter_mut().flatten() {
        *p = [p[0] * size, -p[1] * size];
    }
    (loops, line.width * size)
}

/// Distance from a point to the edge of a shape, positive inside.
pub fn distance(loops: &Loops, x: f32, y: f32) -> f32 {
    let mut nearest = f32::MAX;
    let mut turns = 0;
    for l in loops {
        for i in 0..l.len() {
            let ([ax, ay], [bx, by]) = (l[i], l[(i + 1) % l.len()]);
            let (dx, dy, px, py) = (bx - ax, by - ay, x - ax, y - ay);
            let t = ((px * dx + py * dy) / (dx * dx + dy * dy).max(1e-12)).clamp(0.0, 1.0);
            let (ex, ey) = (px - dx * t, py - dy * t);
            nearest = nearest.min(ex * ex + ey * ey);
            // Count how often the outline goes around the point.
            let side = dx * py - dy * px;
            if ay <= y && by > y && side > 0.0 {
                turns += 1;
            } else if ay > y && by <= y && side < 0.0 {
                turns -= 1;
            }
        }
    }
    if turns == 0 {
        -nearest.sqrt()
    } else {
        nearest.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::textures::canvas::shape;

    #[test]
    fn distance_to_a_square() {
        let square = flatten(&shape::rect(1.0, 1.0, 4.0, 4.0));
        assert!((distance(&square, 3.0, 3.0) - 2.0).abs() < 1e-4);
        assert!((distance(&square, 0.0, 3.0) + 1.0).abs() < 1e-4);
        assert!((distance(&square, 0.0, 0.0) + 2f32.sqrt()).abs() < 1e-4);
    }

    #[test]
    fn letters_have_holes() {
        let (o, width) = letter(Font::Bold, 'O');
        assert_eq!(o.len(), 2);
        assert!(distance(&o, width / 2.0, 0.5) < 0.0);
        assert!(distance(&o, width / 2.0, 0.05) > 0.0);
        assert_eq!(letter(Font::Bold, 'B').0.len(), 3);
        assert!(letter(Font::Bold, ' ').0.is_empty());
    }
}
