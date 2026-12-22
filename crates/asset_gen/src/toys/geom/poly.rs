//! Flat shapes: outlines, arcs, offsets and the triangulation of outlines with holes.

use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

/// Twice the area is the usual cross product sum; positive for counter-clockwise rings.
pub fn signed_area(ring: &[Vec2]) -> f32 {
    let n = ring.len();
    (0..n)
        .map(|i| ring[i].perp_dot(ring[(i + 1) % n]))
        .sum::<f32>()
        * 0.5
}

/// The ring turned counter-clockwise if it is not already.
pub fn ccw(mut ring: Vec<Vec2>) -> Vec<Vec2> {
    if signed_area(&ring) < 0.0 {
        ring.reverse();
    }
    ring
}

/// The ring turned clockwise (the way holes are listed).
pub fn cw(mut ring: Vec<Vec2>) -> Vec<Vec2> {
    if signed_area(&ring) > 0.0 {
        ring.reverse();
    }
    ring
}

pub fn contains(ring: &[Vec2], p: Vec2) -> bool {
    let mut inside = false;
    let n = ring.len();
    let mut j = n - 1;
    for i in 0..n {
        let (a, b) = (ring[i], ring[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Points on an arc, both ends included. Angles in radians, counter-clockwise from `+X`.
pub fn arc(center: Vec2, radius: f32, from: f32, to: f32, segments: u32) -> Vec<Vec2> {
    let n = segments.max(1);
    (0..=n)
        .map(|i| {
            let a = from + (to - from) * i as f32 / n as f32;
            center + Vec2::from_angle(a) * radius
        })
        .collect()
}

/// A counter-clockwise circle without the closing point.
pub fn circle(center: Vec2, radius: f32, segments: u32) -> Vec<Vec2> {
    ellipse(center, Vec2::splat(radius), segments)
}

pub fn ellipse(center: Vec2, radii: Vec2, segments: u32) -> Vec<Vec2> {
    (0..segments)
        .map(|i| center + Vec2::from_angle(i as f32 / segments as f32 * TAU) * radii)
        .collect()
}

/// A counter-clockwise rectangle with rounded corners, `segments` per quarter turn.
pub fn rounded_rect(min: Vec2, max: Vec2, radius: f32, segments: u32) -> Vec<Vec2> {
    let r = radius.clamp(0.0, ((max - min).min_element()) * 0.5 - 1e-4);
    if r <= 1e-4 {
        return vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)];
    }
    let mut out = Vec::new();
    let corners = [
        (Vec2::new(max.x - r, min.y + r), -PI / 2.0),
        (Vec2::new(max.x - r, max.y - r), 0.0),
        (Vec2::new(min.x + r, max.y - r), PI / 2.0),
        (Vec2::new(min.x + r, min.y + r), PI),
    ];
    for (center, start) in corners {
        out.extend(arc(center, r, start, start + PI / 2.0, segments));
    }
    // Where two arcs meet there is only one point: a tiny edge would turn over as soon as it is moved inward.
    out.dedup_by(|a, b| a.distance(*b) < 1e-3);
    if out[0].distance(out[out.len() - 1]) < 1e-3 {
        out.pop();
    }
    out
}

/// A rectangle with the ends of its long sides rounded off completely.
pub fn stadium(half_length: f32, half_width: f32, segments: u32) -> Vec<Vec2> {
    rounded_rect(
        Vec2::new(-half_length, -half_width),
        Vec2::new(half_length, half_width),
        half_width,
        segments,
    )
}

/// A star with `points` tips, counter-clockwise, first tip up.
pub fn star(points: u32, outer: f32, inner: f32) -> Vec<Vec2> {
    (0..points * 2)
        .map(|i| {
            let a = PI / 2.0 + i as f32 / (points * 2) as f32 * TAU;
            Vec2::from_angle(a) * if i % 2 == 0 { outer } else { inner }
        })
        .collect()
}

/// Moves every corner towards the side the ring's left hand points to (into the material for
/// counter-clockwise outlines and clockwise holes). Negative distances move the other way.
/// Corners are mitred, so keep the distance small compared with the features of the shape.
pub fn offset_left(ring: &[Vec2], distance: f32) -> Vec<Vec2> {
    let n = ring.len();
    (0..n)
        .map(|i| {
            let prev = ring[(i + n - 1) % n];
            let next = ring[(i + 1) % n];
            let n0 = left_normal(ring[i] - prev);
            let n1 = left_normal(next - ring[i]);
            let denominator = (1.0 + n0.dot(n1)).max(0.25);
            ring[i] + (n0 + n1) / denominator * distance
        })
        .collect()
}

fn left_normal(direction: Vec2) -> Vec2 {
    let d = direction.normalize_or_zero();
    Vec2::new(-d.y, d.x)
}

/// Removes points that lie within `tolerance` of the line between their neighbours
/// (Douglas and Peucker), for a closed ring.
pub fn simplify_ring(ring: &[Vec2], tolerance: f32) -> Vec<Vec2> {
    let n = ring.len();
    if n < 8 {
        return ring.to_vec();
    }
    // Split at two far apart points so both halves are open lines.
    let a = 0;
    let b = (0..n)
        .max_by(|&i, &j| {
            ring[i]
                .distance_squared(ring[a])
                .total_cmp(&ring[j].distance_squared(ring[a]))
        })
        .unwrap_or(n / 2);
    let mut keep = vec![false; n];
    keep[a] = true;
    keep[b] = true;
    let first: Vec<usize> = (a..=b).collect();
    let second: Vec<usize> = (b..n).chain(0..=a).collect();
    for half in [first, second] {
        simplify_line(ring, &half, tolerance, &mut keep);
    }
    ring.iter()
        .zip(&keep)
        .filter(|(_, k)| **k)
        .map(|(p, _)| *p)
        .collect()
}

fn simplify_line(ring: &[Vec2], indices: &[usize], tolerance: f32, keep: &mut [bool]) {
    if indices.len() < 3 {
        return;
    }
    let (first, last) = (ring[indices[0]], ring[indices[indices.len() - 1]]);
    let line = last - first;
    let length = line.length().max(1e-9);
    let (mut worst, mut worst_at) = (0.0, 0);
    for (k, &i) in indices.iter().enumerate().skip(1).take(indices.len() - 2) {
        let d = (ring[i] - first).perp_dot(line).abs() / length;
        if d > worst {
            (worst, worst_at) = (d, k);
        }
    }
    if worst > tolerance {
        keep[indices[worst_at]] = true;
        simplify_line(ring, &indices[..=worst_at], tolerance, keep);
        simplify_line(ring, &indices[worst_at..], tolerance, keep);
    }
}

/// Splits an outline with holes into triangles. `rings[0]` is the outline, counter-clockwise; the
/// others are holes, clockwise. The result indexes the rings joined one after the other, and
/// every triangle is counter-clockwise.
pub fn triangulate(rings: &[&[Vec2]]) -> Vec<[u32; 3]> {
    let mut cut = Earcut::default();
    let Some((outer, holes)) = rings.split_first() else {
        return Vec::new();
    };
    let Some(mut outer_node) = cut.linked_list(outer, 0, true) else {
        return Vec::new();
    };
    if cut.nodes[outer_node].next == cut.nodes[outer_node].prev {
        return Vec::new();
    }
    let mut starts = Vec::new();
    let mut base = outer.len() as u32;
    for hole in holes {
        if let Some(list) = cut.linked_list(hole, base, false) {
            if cut.nodes[list].next == list {
                cut.nodes[list].steiner = true;
            }
            starts.push(cut.leftmost(list));
        }
        base += hole.len() as u32;
    }
    starts.sort_by(|&a, &b| cut.compare(a, b));
    for hole in starts {
        outer_node = cut.eliminate_hole(hole, outer_node);
    }
    cut.earcut_linked(outer_node, 0);
    let mut triangles = cut.triangles;
    use_every_point(rings, &mut triangles);
    triangles
}

/// Ear clipping drops points that lie on a straight line between their neighbours. Whatever is joined to the
/// outline still has them, so tiny cracks would open there: put them back by splitting the triangles whose edges
/// run over them.
fn use_every_point(rings: &[&[Vec2]], triangles: &mut Vec<[u32; 3]>) {
    let points: Vec<Vec2> = rings.iter().copied().flatten().copied().collect();
    let edges: std::collections::HashSet<(u32, u32)> = triangles
        .iter()
        .flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])])
        .collect();
    let mut base = 0;
    let mut missed: Vec<u32> = Vec::new();
    for ring in rings {
        let n = ring.len() as u32;
        for i in 0..n {
            let (a, b) = (base + i, base + (i + 1) % n);
            if !edges.contains(&(a, b)) {
                missed.extend([a, b]);
            }
        }
        base += n;
    }
    missed.sort_unstable();
    missed.dedup();
    for p in missed {
        let at = points[p as usize];
        let mut i = 0;
        while i < triangles.len() {
            let t = triangles[i];
            let over = (0..3).find(|&k| {
                let (a, b) = (points[t[k] as usize], points[t[(k + 1) % 3] as usize]);
                let edge = b - a;
                let length = edge.length();
                let along = (at - a).dot(edge) / length.max(1e-9);
                !t.contains(&p)
                    && along > 1e-4
                    && along < length - 1e-4
                    && (at - a).perp_dot(edge).abs() < 2e-5 * length.max(1.0)
            });
            if let Some(k) = over {
                let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
                triangles[i] = [a, p, c];
                triangles.push([p, b, c]);
            }
            i += 1;
        }
    }
}

/// The ear clipping method of the `earcut` library, with its repairs for touching and
/// self-touching outlines, on index based lists.
#[derive(Default)]
struct Earcut {
    nodes: Vec<Node>,
    triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Copy)]
struct Node {
    i: u32,
    x: f64,
    y: f64,
    prev: usize,
    next: usize,
    steiner: bool,
}

impl Earcut {
    fn node(&mut self, i: u32, p: Vec2) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            i,
            x: f64::from(p.x),
            y: f64::from(p.y),
            prev: id,
            next: id,
            steiner: false,
        });
        id
    }

    fn insert(&mut self, i: u32, p: Vec2, last: Option<usize>) -> usize {
        let id = self.node(i, p);
        if let Some(last) = last {
            let next = self.nodes[last].next;
            self.nodes[id].next = next;
            self.nodes[id].prev = last;
            self.nodes[next].prev = id;
            self.nodes[last].next = id;
        }
        id
    }

    fn remove(&mut self, p: usize) {
        let (prev, next) = (self.nodes[p].prev, self.nodes[p].next);
        self.nodes[next].prev = prev;
        self.nodes[prev].next = next;
    }

    /// A ring as a circular list, turned the way asked for.
    fn linked_list(&mut self, ring: &[Vec2], base: u32, want_ccw: bool) -> Option<usize> {
        if ring.is_empty() {
            return None;
        }
        let is_ccw = signed_area(ring) > 0.0;
        let mut last = None;
        if is_ccw == want_ccw {
            for (k, p) in ring.iter().enumerate() {
                last = Some(self.insert(base + k as u32, *p, last));
            }
        } else {
            for (k, p) in ring.iter().enumerate().rev() {
                last = Some(self.insert(base + k as u32, *p, last));
            }
        }
        let mut last = last?;
        if self.same(last, self.nodes[last].next) {
            self.remove(last);
            last = self.nodes[last].next;
        }
        Some(last)
    }

    fn area(&self, p: usize, q: usize, r: usize) -> f64 {
        let (p, q, r) = (&self.nodes[p], &self.nodes[q], &self.nodes[r]);
        (q.y - p.y) * (r.x - q.x) - (q.x - p.x) * (r.y - q.y)
    }

    fn same(&self, a: usize, b: usize) -> bool {
        self.nodes[a].x == self.nodes[b].x && self.nodes[a].y == self.nodes[b].y
    }

    /// Drops duplicate and collinear points.
    fn filter_points(&mut self, start: usize, end: Option<usize>) -> usize {
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            let mut again = false;
            let next = self.nodes[p].next;
            let prev = self.nodes[p].prev;
            if !self.nodes[p].steiner && (self.same(p, next) || self.area(prev, p, next) == 0.0) {
                self.remove(p);
                p = prev;
                end = prev;
                if p == self.nodes[p].next {
                    return end;
                }
                again = true;
            } else {
                p = next;
            }
            if !again && p == end {
                return end;
            }
        }
    }

    fn earcut_linked(&mut self, ear: usize, pass: u8) {
        let mut ear = ear;
        let mut stop = ear;
        while self.nodes[ear].prev != self.nodes[ear].next {
            let prev = self.nodes[ear].prev;
            let next = self.nodes[ear].next;
            if self.is_ear(ear) {
                self.triangles
                    .push([self.nodes[prev].i, self.nodes[ear].i, self.nodes[next].i]);
                self.remove(ear);
                // Skipping the next point leads to fewer slivers.
                ear = self.nodes[next].next;
                stop = ear;
                continue;
            }
            ear = next;
            if ear == stop {
                match pass {
                    0 => {
                        let filtered = self.filter_points(ear, None);
                        self.earcut_linked(filtered, 1);
                    }
                    1 => {
                        let filtered = self.filter_points(ear, None);
                        let cured = self.cure_local_intersections(filtered);
                        self.earcut_linked(cured, 2);
                    }
                    _ => self.split_earcut(ear),
                }
                return;
            }
        }
    }

    fn is_ear(&self, ear: usize) -> bool {
        let (a, b, c) = (self.nodes[ear].prev, ear, self.nodes[ear].next);
        if self.area(a, b, c) >= 0.0 {
            return false;
        }
        let (na, nb, nc) = (self.nodes[a], self.nodes[b], self.nodes[c]);
        let (x0, x1) = (na.x.min(nb.x).min(nc.x), na.x.max(nb.x).max(nc.x));
        let (y0, y1) = (na.y.min(nb.y).min(nc.y), na.y.max(nb.y).max(nc.y));
        let mut p = nc.next;
        while p != a {
            let np = self.nodes[p];
            if np.x >= x0
                && np.x <= x1
                && np.y >= y0
                && np.y <= y1
                && !(na.x == np.x && na.y == np.y)
                && point_in_triangle(&na, &nb, &nc, &np)
                && self.area(np.prev, p, np.next) >= 0.0
            {
                return false;
            }
            p = np.next;
        }
        true
    }

    fn cure_local_intersections(&mut self, start: usize) -> usize {
        let mut start = start;
        let mut p = start;
        loop {
            let a = self.nodes[p].prev;
            let pn = self.nodes[p].next;
            let b = self.nodes[pn].next;
            if !self.same(a, b)
                && self.intersects(a, p, pn, b)
                && self.locally_inside(a, b)
                && self.locally_inside(b, a)
            {
                self.triangles
                    .push([self.nodes[a].i, self.nodes[p].i, self.nodes[b].i]);
                self.remove(p);
                self.remove(pn);
                start = b;
                p = b;
            }
            p = self.nodes[p].next;
            if p == start {
                break;
            }
        }
        self.filter_points(p, None)
    }

    fn split_earcut(&mut self, start: usize) {
        let mut a = start;
        loop {
            let mut b = self.nodes[self.nodes[a].next].next;
            while b != self.nodes[a].prev {
                if self.nodes[a].i != self.nodes[b].i && self.is_valid_diagonal(a, b) {
                    let c = self.split_polygon(a, b);
                    let a_next = self.nodes[a].next;
                    let a2 = self.filter_points(a, Some(a_next));
                    let c_next = self.nodes[c].next;
                    let c2 = self.filter_points(c, Some(c_next));
                    self.earcut_linked(a2, 0);
                    self.earcut_linked(c2, 0);
                    return;
                }
                b = self.nodes[b].next;
            }
            a = self.nodes[a].next;
            if a == start {
                return;
            }
        }
    }

    fn leftmost(&self, start: usize) -> usize {
        let mut p = start;
        let mut best = start;
        loop {
            let (np, nb) = (&self.nodes[p], &self.nodes[best]);
            if np.x < nb.x || (np.x == nb.x && np.y < nb.y) {
                best = p;
            }
            p = np.next;
            if p == start {
                return best;
            }
        }
    }

    fn compare(&self, a: usize, b: usize) -> std::cmp::Ordering {
        let (na, nb) = (&self.nodes[a], &self.nodes[b]);
        let mut result = na.x - nb.x;
        if result == 0.0 {
            result = na.y - nb.y;
            if result == 0.0 {
                let (an, bn) = (&self.nodes[na.next], &self.nodes[nb.next]);
                let a_slope = (an.y - na.y) / (an.x - na.x);
                let b_slope = (bn.y - nb.y) / (bn.x - nb.x);
                result = a_slope - b_slope;
            }
        }
        result.total_cmp(&0.0)
    }

    fn eliminate_hole(&mut self, hole: usize, outer: usize) -> usize {
        let Some(bridge) = self.find_hole_bridge(hole, outer) else {
            return outer;
        };
        let reverse = self.split_polygon(bridge, hole);
        let reverse_next = self.nodes[reverse].next;
        self.filter_points(reverse, Some(reverse_next));
        let bridge_next = self.nodes[bridge].next;
        self.filter_points(bridge, Some(bridge_next))
    }

    /// David Eberly's way of finding a point of the outline that sees the hole.
    fn find_hole_bridge(&self, hole: usize, outer: usize) -> Option<usize> {
        let (hx, hy) = (self.nodes[hole].x, self.nodes[hole].y);
        let mut p = outer;
        let mut qx = f64::NEG_INFINITY;
        let mut m: Option<usize> = None;
        if self.same(hole, p) {
            return Some(p);
        }
        loop {
            let next = self.nodes[p].next;
            if self.same(hole, next) {
                return Some(next);
            }
            let (np, nn) = (self.nodes[p], self.nodes[next]);
            if hy <= np.y && hy >= nn.y && nn.y != np.y {
                let x = np.x + (hy - np.y) * (nn.x - np.x) / (nn.y - np.y);
                if x <= hx && x > qx {
                    qx = x;
                    m = Some(if np.x < nn.x { p } else { next });
                    if x == hx {
                        return m;
                    }
                }
            }
            p = next;
            if p == outer {
                break;
            }
        }
        let mut m = m?;
        let stop = m;
        let (mx, my) = (self.nodes[m].x, self.nodes[m].y);
        let mut tan_min = f64::INFINITY;
        p = m;
        loop {
            let np = self.nodes[p];
            let (ax, bx) = if hy < my { (hx, qx) } else { (qx, hx) };
            let a = Node { x: ax, y: hy, ..np };
            let b = Node { x: mx, y: my, ..np };
            let c = Node { x: bx, y: hy, ..np };
            if hx >= np.x && np.x >= mx && hx != np.x && point_in_triangle(&a, &b, &c, &np) {
                let tan = (hy - np.y).abs() / (hx - np.x);
                if self.locally_inside(p, hole)
                    && (tan < tan_min
                        || (tan == tan_min
                            && (np.x > self.nodes[m].x
                                || (np.x == self.nodes[m].x && self.sector_contains(m, p)))))
                {
                    m = p;
                    tan_min = tan;
                }
            }
            p = np.next;
            if p == stop {
                break;
            }
        }
        Some(m)
    }

    fn sector_contains(&self, m: usize, p: usize) -> bool {
        self.area(self.nodes[m].prev, m, self.nodes[p].prev) < 0.0
            && self.area(self.nodes[p].next, m, self.nodes[m].next) < 0.0
    }

    fn is_valid_diagonal(&self, a: usize, b: usize) -> bool {
        let (na, nb) = (self.nodes[a], self.nodes[b]);
        self.nodes[na.next].i != nb.i
            && self.nodes[na.prev].i != nb.i
            && !self.intersects_polygon(a, b)
            && ((self.locally_inside(a, b)
                && self.locally_inside(b, a)
                && self.middle_inside(a, b)
                && (self.area(na.prev, a, nb.prev) != 0.0 || self.area(a, nb.prev, b) != 0.0))
                || (self.same(a, b)
                    && self.area(na.prev, a, na.next) > 0.0
                    && self.area(nb.prev, b, nb.next) > 0.0))
    }

    fn intersects(&self, p1: usize, q1: usize, p2: usize, q2: usize) -> bool {
        let sign = |v: f64| {
            if v > 0.0 {
                1
            } else if v < 0.0 {
                -1
            } else {
                0
            }
        };
        let o1 = sign(self.area(p1, q1, p2));
        let o2 = sign(self.area(p1, q1, q2));
        let o3 = sign(self.area(p2, q2, p1));
        let o4 = sign(self.area(p2, q2, q1));
        (o1 != o2 && o3 != o4)
            || (o1 == 0 && self.on_segment(p1, p2, q1))
            || (o2 == 0 && self.on_segment(p1, q2, q1))
            || (o3 == 0 && self.on_segment(p2, p1, q2))
            || (o4 == 0 && self.on_segment(p2, q1, q2))
    }

    fn on_segment(&self, p: usize, q: usize, r: usize) -> bool {
        let (p, q, r) = (&self.nodes[p], &self.nodes[q], &self.nodes[r]);
        q.x <= p.x.max(r.x) && q.x >= p.x.min(r.x) && q.y <= p.y.max(r.y) && q.y >= p.y.min(r.y)
    }

    fn intersects_polygon(&self, a: usize, b: usize) -> bool {
        let (ai, bi) = (self.nodes[a].i, self.nodes[b].i);
        let mut p = a;
        loop {
            let next = self.nodes[p].next;
            let (pi, ni) = (self.nodes[p].i, self.nodes[next].i);
            if pi != ai && ni != ai && pi != bi && ni != bi && self.intersects(p, next, a, b) {
                return true;
            }
            p = next;
            if p == a {
                return false;
            }
        }
    }

    fn locally_inside(&self, a: usize, b: usize) -> bool {
        let na = self.nodes[a];
        if self.area(na.prev, a, na.next) < 0.0 {
            self.area(a, b, na.next) >= 0.0 && self.area(a, na.prev, b) >= 0.0
        } else {
            self.area(a, b, na.prev) < 0.0 || self.area(a, na.next, b) < 0.0
        }
    }

    fn middle_inside(&self, a: usize, b: usize) -> bool {
        let (px, py) = (
            (self.nodes[a].x + self.nodes[b].x) / 2.0,
            (self.nodes[a].y + self.nodes[b].y) / 2.0,
        );
        let mut inside = false;
        let mut p = a;
        loop {
            let (np, nn) = (self.nodes[p], self.nodes[self.nodes[p].next]);
            if (np.y > py) != (nn.y > py)
                && nn.y != np.y
                && px < (nn.x - np.x) * (py - np.y) / (nn.y - np.y) + np.x
            {
                inside = !inside;
            }
            p = np.next;
            if p == a {
                return inside;
            }
        }
    }

    /// Joins two points of the same ring (splitting it) or of an outline and a hole (merging them).
    fn split_polygon(&mut self, a: usize, b: usize) -> usize {
        let (na, nb) = (self.nodes[a], self.nodes[b]);
        let a2 = self.nodes.len();
        self.nodes.push(Node {
            prev: a2,
            next: a2,
            ..na
        });
        let b2 = self.nodes.len();
        self.nodes.push(Node {
            prev: b2,
            next: b2,
            ..nb
        });
        let (an, bp) = (na.next, nb.prev);
        self.nodes[a].next = b;
        self.nodes[b].prev = a;
        self.nodes[a2].next = an;
        self.nodes[an].prev = a2;
        self.nodes[b2].next = a2;
        self.nodes[a2].prev = b2;
        self.nodes[bp].next = b2;
        self.nodes[b2].prev = bp;
        b2
    }
}

fn point_in_triangle(a: &Node, b: &Node, c: &Node, p: &Node) -> bool {
    (c.x - p.x) * (a.y - p.y) >= (a.x - p.x) * (c.y - p.y)
        && (a.x - p.x) * (b.y - p.y) >= (b.x - p.x) * (a.y - p.y)
        && (b.x - p.x) * (c.y - p.y) >= (c.x - p.x) * (b.y - p.y)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area_of(points: &[Vec2], triangles: &[[u32; 3]]) -> f32 {
        triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| points[i as usize]);
                (b - a).perp_dot(c - a) * 0.5
            })
            .sum()
    }

    #[test]
    fn a_square_with_a_round_hole_has_the_right_area() {
        let outer = rounded_rect(Vec2::splat(-2.0), Vec2::splat(2.0), 0.3, 4);
        let hole = cw(circle(Vec2::new(0.2, 0.1), 0.8, 24));
        let points: Vec<Vec2> = outer.iter().chain(&hole).copied().collect();
        let triangles = triangulate(&[&outer, &hole]);
        let expected = signed_area(&outer) + signed_area(&hole);
        assert!((area_of(&points, &triangles) - expected).abs() < 1e-3);
        assert!(triangles.iter().all(|t| {
            let [a, b, c] = t.map(|i| points[i as usize]);
            (b - a).perp_dot(c - a) > 0.0
        }));
    }

    #[test]
    fn several_holes_and_a_concave_outline() {
        // An L shape with two holes.
        let outer = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(6.0, 0.0),
            Vec2::new(6.0, 2.0),
            Vec2::new(2.0, 2.0),
            Vec2::new(2.0, 6.0),
            Vec2::new(0.0, 6.0),
        ];
        let h1 = cw(circle(Vec2::new(1.0, 1.0), 0.4, 12));
        let h2 = cw(circle(Vec2::new(4.0, 1.0), 0.5, 12));
        let h3 = cw(circle(Vec2::new(1.0, 4.0), 0.5, 12));
        let points: Vec<Vec2> = [&outer, &h1, &h2, &h3]
            .into_iter()
            .flatten()
            .copied()
            .collect();
        let triangles = triangulate(&[&outer, &h1, &h2, &h3]);
        let expected = signed_area(&outer) + signed_area(&h1) + signed_area(&h2) + signed_area(&h3);
        assert!((area_of(&points, &triangles) - expected).abs() < 1e-3);
    }

    #[test]
    fn offset_shrinks_a_square() {
        let square = vec![
            Vec2::new(0.0, 0.0),
            Vec2::new(4.0, 0.0),
            Vec2::new(4.0, 4.0),
            Vec2::new(0.0, 4.0),
        ];
        let inner = offset_left(&square, 0.5);
        assert!((signed_area(&inner) - 9.0).abs() < 1e-4);
    }

    #[test]
    fn simplify_keeps_the_shape() {
        let ring = circle(Vec2::ZERO, 5.0, 200);
        let simple = simplify_ring(&ring, 0.01);
        assert!(simple.len() < ring.len() && simple.len() > 20);
        assert!((signed_area(&simple) - signed_area(&ring)).abs() < 0.5);
    }
}
