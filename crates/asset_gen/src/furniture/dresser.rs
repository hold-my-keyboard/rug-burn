//! The dresser: an oak carcass on bun feet over a scalloped plinth, drawers that can stand open at any
//! pull, brass bail handles. Open drawers are driven in and through.

use super::drawer::{Drawer, FRONT_THICK, Notch, add_drawer};
use super::hardware::{on_surface, plug, screw};
use super::kit::{Build, Facing};
use super::shapes::{NY, arc};
use super::turnery::bun_foot;
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::FRAC_PI_2;

const OAK: Surface = Surface::new(SurfaceKind::OakVarnish);
/// End grain and plugs drink more varnish and come out darker.
const OAK_END: Surface = Surface::tinted(SurfaceKind::OakVarnish, [206, 190, 176]);
const PINE: Surface = Surface::tinted(SurfaceKind::PineRaw, [236, 224, 206]);
/// The boards behind the arches of the plinth, stained dark.
const OAK_SHADE: Surface = Surface::tinted(SurfaceKind::OakVarnish, [92, 74, 60]);

/// Thickness of the top board.
const TOP: f32 = 2.6;
/// Height of the base under the drawers: feet, plinth and the bottom board.
const BASE: f32 = 9.0;
/// Thickness of the side boards and of the dividers.
const SIDE: f32 = 2.0;
/// How far the top overhangs the sides and the front.
const SIDE_OVERHANG: f32 = 1.2;
const FRONT_OVERHANG: f32 = 1.4;
/// Frame between two rows of drawers.
const RAIL: f32 = 1.6;
/// Space between the back panel and the rear edge.
const BACK_SETBACK: f32 = 0.5;
const BACK_THICK: f32 = 0.8;
/// Gap around a drawer front in its opening.
const REVEAL: f32 = 0.22;
/// Width of the square blocks over the feet.
const FOOT: f32 = 5.4;
/// Height of the turned part of a foot.
const FOOT_TURNED: f32 = 4.2;

/// An opening in the side wall of one drawer, for the cardboard tunnel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawerCut {
    /// Row from the bottom.
    pub row: usize,
    /// Column from the left as seen from the front.
    pub column: usize,
    /// Which wall of the drawer: `true` is the left one as seen from the front.
    pub left: bool,
    /// Distance from the inside of the drawer's front to the start of the opening.
    pub from: f32,
    pub width: f32,
}

/// Everything the layout decides about a dresser.
#[derive(Clone, Debug)]
pub struct DresserSpec {
    /// Size along the world axes, like the plan's span: the carcass with its top, without the drawers
    /// that stand out.
    pub size: Vec3,
    /// The way the drawers pull out.
    pub facing: Facing,
    pub rows: usize,
    pub columns: usize,
    /// How far each drawer is pulled out, row by row from the bottom, left to right as seen from the
    /// front. Any value from 0 to [`DresserSpec::longest_pull`].
    pub pulls: Vec<f32>,
    pub cuts: Vec<DrawerCut>,
}

impl Default for DresserSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(46.0, 84.0, 120.0),
            facing: Facing::West,
            rows: 4,
            columns: 2,
            // A cardboard tunnel runs through both bottom drawers: all four side walls are open.
            pulls: vec![38.0, 28.0, 0.0, 0.0, 0.0, 28.0, 0.0, 0.0],
            cuts: [(0, 17.2), (1, 7.2)]
                .into_iter()
                .flat_map(|(column, from)| {
                    [true, false].map(|left| DrawerCut {
                        row: 0,
                        column,
                        left,
                        from,
                        width: 13.0,
                    })
                })
                .collect(),
        }
    }
}

impl DresserSpec {
    /// How far a drawer comes out before it would fall.
    pub fn longest_pull(&self) -> f32 {
        Frame::new(self).drawer_length() - 2.0
    }

    /// Middle of the drivable floor of a drawer and its half size, in the frame of the piece.
    pub fn drawer_floor(&self, row: usize, column: usize) -> (Vec3, Vec2) {
        let f = Frame::new(self);
        let d = f.drawer(self, row, column);
        let length = f.drawer_length();
        let z = f.z_front - self.pull(row, column) + FRONT_THICK + length / 2.0;
        let local = Vec3::new(
            f.column_center(column),
            f.row_floor(row) + REVEAL + d.floor(),
            z,
        );
        let half = Vec3::new(
            d.box_half_width() - super::drawer::WALL,
            0.0,
            length / 2.0 - super::drawer::WALL,
        );
        (self.facing.point(local), self.facing.local(half).xz())
    }

    fn pull(&self, row: usize, column: usize) -> f32 {
        let pull = self.pulls.get(row * self.columns + column);
        pull.copied().unwrap_or(0.0).clamp(0.0, self.longest_pull())
    }
}

/// The measurements everything else hangs on, in the frame of the piece (front toward `-Z`).
struct Frame {
    size: Vec3,
    /// Front plane of the carcass.
    z_front: f32,
    /// Inside of the back panel.
    z_back: f32,
    /// Half width between the side boards.
    inner: f32,
    /// Height and width of one opening.
    opening: f32,
    column_width: f32,
}

impl Frame {
    fn new(spec: &DresserSpec) -> Self {
        let size = spec.facing.local(spec.size);
        let inner = size.x / 2.0 - SIDE_OVERHANG - SIDE;
        let (rows, columns) = (spec.rows.max(1) as f32, spec.columns.max(1) as f32);
        Self {
            size,
            z_front: -size.z / 2.0 + FRONT_OVERHANG,
            z_back: size.z / 2.0 - BACK_SETBACK - BACK_THICK,
            inner,
            opening: (size.y - TOP - BASE - (rows - 1.0) * RAIL) / rows,
            column_width: (2.0 * inner - (columns - 1.0) * SIDE) / columns,
        }
    }

    fn row_floor(&self, row: usize) -> f32 {
        BASE + row as f32 * (self.opening + RAIL)
    }

    /// Columns count from the left as seen from the front, which is `+X`.
    fn column_center(&self, column: usize) -> f32 {
        self.inner - self.column_width / 2.0 - column as f32 * (self.column_width + SIDE)
    }

    fn drawer_length(&self) -> f32 {
        self.z_back - self.z_front - FRONT_THICK - 1.0
    }

    /// Outer half width of the carcass and its rear edge.
    fn outer(&self) -> (f32, f32) {
        (
            self.size.x / 2.0 - SIDE_OVERHANG,
            self.size.z / 2.0 - BACK_SETBACK,
        )
    }

    fn drawer(&self, spec: &DresserSpec, row: usize, column: usize) -> Drawer {
        let cut = |left: bool| {
            let mut cuts = spec.cuts.iter();
            let cut = cuts.find(|c| (c.row, c.column, c.left) == (row, column, left));
            cut.map(|c| Notch {
                from: c.from,
                width: c.width,
            })
        };
        Drawer {
            front: Vec2::new(self.column_width, self.opening) - Vec2::splat(2.0 * REVEAL),
            length: self.drawer_length(),
            notches: [cut(true), cut(false)],
            closed: spec.pull(row, column) < 0.3,
        }
    }
}

pub fn dresser(spec: &DresserSpec, detail: Detail) -> Piece {
    let frame = Frame::new(spec);
    let mut b = Build::new(detail, 0xD4E5_5E40);
    carcass(&mut b, spec, &frame);
    base(&mut b, &frame);
    for row in 0..spec.rows {
        for column in 0..spec.columns {
            let pull = spec.pull(row, column);
            let drawer = frame.drawer(spec, row, column);
            let (x, floor) = (frame.column_center(column), frame.row_floor(row));
            let at = Transform::from_xyz(x, floor + REVEAL, frame.z_front - pull);
            b.within(at, |b| add_drawer(b, &drawer));
            runners(&mut b, &frame, &drawer, Vec2::new(x, floor));
        }
    }
    spec.facing.apply(b.finish())
}

fn carcass(b: &mut Build, spec: &DresserSpec, f: &Frame) {
    let ground = GroundSurface::Hardwood;
    let v = Vec3::new;
    let half = f.size / 2.0;
    let h = f.size.y;
    // The top is glued up from boards of slightly different oak, with a hairline where they meet.
    let boards = 5;
    let width = f.size.z / boards as f32;
    for k in 0..boards {
        let z = -half.z + width * k as f32;
        let shade = b.shade(OAK);
        let grip = if k == 0 || k == boards - 1 {
            0.55
        } else {
            0.02
        };
        let overlap = if k + 1 < boards { 0.006 } else { 0.0 };
        if grip > 0.1 {
            // The outer boards carry the round edge; a moulding below hides their inner side.
            b.board(
                "oak_top",
                shade,
                v(-half.x, h - TOP, z),
                v(half.x, h, z + width),
                0.55,
            );
        } else {
            b.board_with(
                "oak_top",
                shade,
                v(-half.x + 0.01, h - TOP + 0.01, z - 0.3),
                v(half.x - 0.01, h - overlap, z + width + 0.3),
                0.3,
                0,
                0,
            );
        }
    }
    b.solid(v(-half.x, h - TOP, -half.z), v(half.x, h, half.z), ground);

    let (outer, rear) = f.outer();
    for side in [-1.0f32, 1.0] {
        let (x0, x1) = if side > 0.0 {
            (outer - SIDE, outer)
        } else {
            (-outer, SIDE - outer)
        };
        let (min, max) = (v(x0, BASE - 2.2, f.z_front), v(x1, h - TOP + 0.3, rear));
        b.board_with("oak_carcass", OAK, min, max, 0.25, 1, 0);
        b.solid(min, max, ground);
        // Plugs over the screws that hold the rails.
        for row in 0..=spec.rows {
            let y = f.row_floor(row) - RAIL / 2.0;
            if row == spec.rows || y > h - TOP - 1.0 {
                continue;
            }
            for z in [f.z_front + 3.5, rear - 4.0] {
                let at = on_surface(v(side * outer, y, z), Vec3::X * side);
                plug(b, "oak_plugs", OAK_END, at, 0.5);
            }
        }
    }
    b.block(
        "pine_inside",
        PINE,
        v(-f.inner - 0.3, BASE, f.z_back),
        v(f.inner + 0.3, h - TOP + 0.2, f.z_back + BACK_THICK - 0.02),
        0.03,
        ground,
    );
    for k in 1..spec.columns {
        let x = f.column_center(k - 1) - f.column_width / 2.0 - SIDE / 2.0;
        let (min, max) = (
            v(x - SIDE / 2.0, BASE - 0.2, f.z_front + 0.05),
            v(x + SIDE / 2.0, h - TOP + 0.3, f.z_back + 0.3),
        );
        b.board_with("oak_carcass", OAK, min, max, 0.2, 1, 0);
        b.solid(min, max, ground);
    }
    // Between the rows: an oak rail in front and a dust board of pine behind it.
    for row in 1..spec.rows {
        let y1 = f.row_floor(row);
        let y0 = y1 - RAIL;
        let deep = f.z_front + 3.2;
        b.board(
            "oak_carcass",
            OAK,
            v(-f.inner - 0.3, y0, f.z_front + 0.1),
            v(f.inner + 0.3, y1, deep),
            0.2,
        );
        b.board(
            "pine_inside",
            PINE,
            v(-f.inner - 0.3, y0 + 0.4, deep - 0.2),
            v(f.inner + 0.3, y1 - 0.02, f.z_back + 0.2),
            0.03,
        );
        b.solid(v(-f.inner, y0, f.z_front), v(f.inner, y1, f.z_back), ground);
    }
    b.block(
        "oak_carcass",
        OAK,
        v(-outer + 0.05, BASE - 2.0, f.z_front + 0.05),
        v(outer - 0.05, BASE, rear),
        0.2,
        ground,
    );
    // A small moulding under the overhang, returning along the sides.
    let profile = [
        Vec2::new(-0.2, 0.0),
        Vec2::new(0.25, 0.0),
        Vec2::new(0.35, 0.25),
        Vec2::new(0.62, 0.42),
        Vec2::new(0.8, 0.75),
        Vec2::new(0.95, 1.1),
        Vec2::new(0.95, 1.25),
        Vec2::new(-0.2, 1.25),
    ];
    let y = h - TOP - 1.2;
    let around = [
        v(outer, y, rear),
        v(outer, y, f.z_front),
        v(-outer, y, f.z_front),
        v(-outer, y, rear),
    ];
    // The path runs with the outside on its right, so the profile is mirrored to point outwards.
    let mirrored: Vec<Vec2> = profile.iter().map(|p| Vec2::new(-p.x, p.y)).collect();
    b.trim("oak_carcass", OAK, &mirrored, &around, Vec3::Y, false);
}

/// Feet, plinth and the shadow behind it: what the carcass stands on.
fn base(b: &mut Build, f: &Frame) {
    let (outer, rear) = f.outer();
    let front = f.z_front;
    let v = Vec3::new;
    let blocks = BASE - 2.0;
    for x in [-outer + FOOT / 2.0 + 0.2, outer - FOOT / 2.0 - 0.2] {
        for z in [front + FOOT / 2.0 + 0.2, rear - FOOT / 2.0 - 0.2] {
            let profile = bun_foot(FOOT_TURNED + 0.1, 2.5);
            b.turned(
                "oak_base",
                OAK,
                &profile,
                28,
                Transform::from_xyz(x, 0.0, z),
            );
            let half = FOOT / 2.0;
            b.board_with(
                "oak_base",
                OAK,
                v(x - half, FOOT_TURNED, z - half),
                v(x + half, blocks + 0.1, z + half),
                0.3,
                1,
                0,
            );
        }
    }
    // Plinth boards between the blocks, sawn in arches along their lower edge.
    let (low, thick) = (2.4, 1.6);
    let height = blocks + 0.1 - low;
    let span = 2.0 * (outer - FOOT) + 0.4;
    let place = Transform::from_xyz(0.0, low, front + 0.9 + thick / 2.0);
    b.sawn(
        "oak_base",
        OAK,
        &scalloped(span, height, 7),
        &[],
        thick,
        0.18,
        0,
        place,
    );
    let span = rear - front - 2.0 * FOOT + 0.4;
    for side in [-1.0f32, 1.0] {
        let x = side * (outer - 0.9 - thick / 2.0);
        let place = Transform::from_xyz(x, low, (front + rear) / 2.0)
            .with_rotation(Quat::from_rotation_y(FRAC_PI_2));
        b.sawn(
            "oak_base",
            OAK,
            &scalloped(span, height, 3),
            &[],
            thick,
            0.18,
            0,
            place,
        );
    }
    b.board(
        "oak_base",
        OAK,
        v(-outer + FOOT - 0.3, low, rear - 2.6),
        v(outer - FOOT + 0.3, blocks + 0.1, rear - 1.0),
        0.15,
    );
    // The arches are only cut into the plinth. Dark boards right behind them, from foot to foot, close
    // the base: what stops a car has to be seen, and the arches look wide enough for one.
    let (x, near, far) = (outer - 2.4, front + 0.85 + thick, rear - 2.5);
    for (min, max) in [
        (v(-x, 0.0, near), v(x, blocks, near + 0.45)),
        (v(-x, 0.0, far - 0.45), v(x, blocks, far)),
        (v(-x, 0.0, near), v(0.45 - x, blocks, far)),
        (v(x - 0.45, 0.0, near), v(x, blocks, far)),
    ] {
        b.board("oak_shade", OAK_SHADE, min, max, 0.05);
    }
    // One box for the whole base, as closed as it looks.
    b.solid(
        v(-outer, 0.0, front + 0.4),
        v(outer, blocks, rear),
        GroundSurface::Hardwood,
    );
}

/// Outline of a plinth board, centred on `x = 0`, with `count` arches and a point between them.
fn scalloped(length: f32, height: f32, count: usize) -> Vec<Vec2> {
    let pitch = length / count as f32;
    let rise = (height * 0.62).min(pitch * 0.45);
    let mut out = vec![Vec2::new(-length / 2.0, 0.0)];
    for k in 0..count {
        let middle = -length / 2.0 + pitch * (k as f32 + 0.5);
        let half = pitch * 0.42;
        // A flat arc through both feet of the arch and its crown.
        let radius = (half * half + rise * rise) / (2.0 * rise);
        let sweep = (half / radius).asin();
        let center = Vec2::new(middle, rise - radius);
        out.extend(arc(
            center,
            radius,
            FRAC_PI_2 + sweep,
            FRAC_PI_2 - sweep,
            10,
        ));
    }
    out.push(Vec2::new(length / 2.0, 0.0));
    out.push(Vec2::new(length / 2.0, height));
    out.push(Vec2::new(-length / 2.0, height));
    out
}

/// Two strips under the drawer's sides, and a stop screw behind it.
fn runners(b: &mut Build, f: &Frame, d: &Drawer, at: Vec2) {
    if d.closed || !b.visuals() {
        return;
    }
    let lift = REVEAL + 0.5 + 0.02;
    for side in [-1.0f32, 1.0] {
        let x = at.x + side * (d.box_half_width() - 0.9);
        b.board_with(
            "pine_inside",
            PINE,
            Vec3::new(x - 0.7, at.y - 0.05, f.z_front + 2.2),
            Vec3::new(x + 0.7, at.y + lift, f.z_back - 0.2),
            0.08,
            2,
            NY,
        );
    }
    let stop = on_surface(Vec3::new(at.x, at.y + 6.0, f.z_back), Vec3::NEG_Z);
    screw(b, "steel", super::hardware::STEEL, stop, 0.4);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::check::piece_is_sound;
    use crate::furniture::kit::bounds;

    #[test]
    fn drawers_stand_open_as_asked() {
        let spec = DresserSpec::default();
        let piece = dresser(&spec, Detail::Full);
        piece_is_sound(&piece).unwrap();
        let (lo, hi) = bounds(&piece).unwrap();
        // Facing west: the furthest drawer stands out by its pull, and its handles a little more.
        assert!(
            (hi.x - 23.0).abs() < 0.1 && (hi.y - 84.0).abs() < 0.1,
            "{lo} {hi}"
        );
        let longest = spec.pulls.iter().copied().fold(0.0, f32::max);
        let front = -23.0 + FRONT_OVERHANG - longest;
        assert!((front - 4.0..front).contains(&lo.x), "{lo}");
        assert!((hi.z - 60.0).abs() < 0.1 && (lo.z + 60.0).abs() < 0.1);
    }

    #[test]
    fn the_floor_of_a_drawer_is_where_the_spec_says() {
        let spec = DresserSpec::default();
        let piece = dresser(&spec, Detail::SolidsOnly);
        for (row, column) in [(0, 0), (0, 1), (2, 1)] {
            let (middle, half) = spec.drawer_floor(row, column);
            assert!(half.min_element() > 15.0, "{half}");
            let found = piece.solids.iter().any(|s| {
                let crate::piece::SolidShape::Box { half } = s.shape else {
                    return false;
                };
                let local = s.transform.rotation.inverse() * (middle - s.transform.translation);
                let inside = local.x.abs() < half.x && local.z.abs() < half.z;
                inside && (local.y - half.y).abs() < 0.01
            });
            assert!(found, "no floor under drawer {row} {column} at {middle}");
        }
    }

    /// The tunnel stands at x 174.5 to 187.5 in the room; the dresser's middle is at x 215.
    #[test]
    fn the_tunnel_fits_through_both_bottom_drawers() {
        let spec = DresserSpec::default();
        let frame = Frame::new(&spec);
        for column in 0..2 {
            let drawer = frame.drawer(&spec, 0, column);
            let front = 215.0 + frame.z_front - spec.pull(0, column);
            for notch in drawer.notches {
                let notch = notch.expect("both walls are open");
                let from = front + FRONT_THICK + notch.from;
                assert!((from - 174.5).abs() < 0.05, "opening starts at {from}");
                assert_eq!(notch.width, 13.0);
            }
        }
    }
}
