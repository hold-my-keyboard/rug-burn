//! The pen of the HUD: shapes, letters and icons in design pixels, all drawn with one draw call.
//!
//! Bevy's UI is built for menus: every number that changes runs through text shaping and layout.
//! A HUD changes nearly everything on every frame and never needs layout, so it is drawn like the
//! instruments of old arcade games: wipe the list, draw everything again. A list of some hundred
//! shapes costs a few microseconds to write and one instanced draw call, and nothing is ever laid
//! out. Shapes are signed distance fields, so they are sharp at 720p and on a pair of 4K monitors.
//!
//! `ink.pen(origin, scale, alpha)` gives a [`Pen`]; everything drawn with it is relative to the
//! origin, in design pixels (the window is 1080 high, Y points down).

mod atlas;
mod chart;
mod font;
mod icon;
mod paint;
mod render;
mod shape;

pub use atlas::Tile;
pub use chart::{Chart, Solid};
pub use font::Face;
pub use icon::Icon;
pub use paint::{Align, Cells, Paint};

use atlas::{Atlas, Cell};
use bevy::prelude::*;
use bytemuck::{Pod, Zeroable};
use std::f32::consts::{FRAC_1_SQRT_2, TAU};
use std::time::Instant;

const KIND_BOX: u32 = 0;
const KIND_ARC: u32 = 1;
const KIND_TILE: u32 = 2;
const KIND_MAP: u32 = 3;
/// Corners of ring segments are rounded a little, like everything in the kit.
const ARC_CORNER: f32 = 2.0;
/// Width of the cream edge of a plate.
const PLATE_EDGE: f32 = 3.0;

/// One shape as the shader reads it (`ink.wesl` has the same struct).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct Prim {
    center: [f32; 2],
    half: [f32; 2],
    /// Cosine and sine of the clockwise turn.
    turn: [f32; 2],
    /// How far the shape leans to the right per unit of height.
    lean: f32,
    /// Width of the rim around the shape.
    rim: f32,
    /// Box: corner radius, stripe width, stripe phase. Arc: radius, half width, start, sweep.
    /// Tile: size of a texel.
    shape: [f32; 4],
    /// Tile: place in the atlas. Arc: sweep the cells are cut from.
    uv: [f32; 4],
    fill: u32,
    end: u32,
    rim_color: u32,
    kind: u32,
    /// Number of cells the shape is cut into, gap between them, then for a box the share that is
    /// shown and for an arc the corner radius.
    extra: [f32; 4],
}

/// Everything drawn this frame.
#[derive(Resource)]
pub struct Ink {
    prims: Vec<Prim>,
    atlas: Atlas,
    /// A new map on its way to the graphics card, and the corner of the current one.
    chart: Option<Chart>,
    chart_corner: Vec2,
    wiped: Instant,
}

impl Ink {
    pub fn new() -> Self {
        Self {
            prims: Vec::with_capacity(1024),
            atlas: Atlas::new(),
            chart: None,
            chart_corner: Vec2::ZERO,
            wiped: Instant::now(),
        }
    }

    /// Wipes the sheet for a new frame.
    pub fn wipe(&mut self) {
        self.wiped = Instant::now();
        self.prims.clear();
        self.atlas.begin_frame();
    }

    /// Milliseconds since the last wipe: what drawing has cost so far.
    pub fn since_wipe(&self) -> f32 {
        self.wiped.elapsed().as_secs_f32() * 1000.0
    }

    pub fn pen(&mut self, origin: Vec2, scale: f32, alpha: f32) -> Pen<'_> {
        Pen {
            ink: self,
            origin,
            scale,
            alpha,
        }
    }

    /// Adds a drawing to the atlas that is only known at run time.
    pub fn keep(&mut self, tile: Tile) -> Stamp {
        Stamp(self.atlas.place(tile))
    }

    /// Replaces the map that [`Pen::map`] shows.
    pub fn set_chart(&mut self, chart: Chart) {
        self.chart_corner = chart.corner;
        self.chart = Some(chart);
    }
}

/// The part of the arena that [`Pen::map`] shows.
#[derive(Clone, Copy, Debug)]
pub struct MapView {
    /// The car in the middle.
    pub center: Vec3,
    /// Horizontal direction (X and Z) that points up on the map.
    pub ahead: Vec2,
    /// Units per design pixel.
    pub zoom: f32,
    /// Floors up to this height above the car belong to its level.
    pub headroom: f32,
    /// Middle (X and Z), radius and colour of the capture zone.
    pub zone: Option<(Vec2, f32, Color)>,
}

/// A drawing made at run time, for example the outline of a vehicle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp(Cell);

/// Draws relative to an origin.
pub struct Pen<'a> {
    ink: &'a mut Ink,
    origin: Vec2,
    scale: f32,
    alpha: f32,
}

impl Pen<'_> {
    /// The same pen with its origin moved.
    pub fn at(&mut self, origin: Vec2) -> Pen<'_> {
        Pen {
            origin: self.origin + origin * self.scale,
            scale: self.scale,
            alpha: self.alpha,
            ink: self.ink,
        }
    }

    /// A pen that draws bigger or smaller around its origin.
    pub fn sized(&mut self, factor: f32) -> Pen<'_> {
        Pen {
            origin: self.origin,
            scale: self.scale * factor,
            alpha: self.alpha,
            ink: self.ink,
        }
    }

    /// A pen with thinner ink.
    pub fn faded(&mut self, alpha: f32) -> Pen<'_> {
        Pen {
            origin: self.origin,
            scale: self.scale,
            alpha: self.alpha * alpha.clamp(0.0, 1.0),
            ink: self.ink,
        }
    }

    /// A box with rounded corners.
    pub fn slab(&mut self, area: Rect, round: f32, paint: Paint) {
        self.bar(area, round, 0.0, 1.0, Cells::default(), paint);
    }

    /// A box that leans to the right like the numbers do, cut into cells, of which the first
    /// `share` are shown.
    pub fn bar(
        &mut self,
        area: Rect,
        round: f32,
        lean: f32,
        share: f32,
        cells: Cells,
        paint: Paint,
    ) {
        if share <= 0.0 || area.is_empty() {
            return;
        }
        self.push(
            Prim {
                center: area.center().into(),
                half: area.half_size().into(),
                lean,
                shape: [round * self.scale, 0.0, 0.0, 0.0],
                extra: [cells.count as f32, cells.gap * self.scale, share, 0.0],
                kind: KIND_BOX,
                ..Self::upright()
            },
            paint,
        );
    }

    /// A box filled with slanted stripes of `width` in the paint's two colours. `phase` moves them.
    pub fn stripes(&mut self, area: Rect, round: f32, width: f32, phase: f32, paint: Paint) {
        self.push(
            Prim {
                center: area.center().into(),
                half: area.half_size().into(),
                shape: [round * self.scale, width * self.scale, phase, 0.0],
                extra: [0.0, 0.0, 1.0, 0.0],
                kind: KIND_BOX,
                ..Self::upright()
            },
            paint,
        );
    }

    pub fn disc(&mut self, at: Vec2, radius: f32, paint: Paint) {
        self.slab(
            Rect::from_center_half_size(at, Vec2::splat(radius)),
            radius,
            paint,
        );
    }

    /// A square standing on its corner, `radius` from the middle to every corner.
    pub fn diamond(&mut self, at: Vec2, radius: f32, paint: Paint) {
        let half = radius * FRAC_1_SQRT_2;
        self.push(
            Prim {
                center: at.into(),
                half: [half; 2],
                turn: [FRAC_1_SQRT_2; 2],
                shape: [half * 0.25 * self.scale, 0.0, 0.0, 0.0],
                extra: [0.0, 0.0, 1.0, 0.0],
                kind: KIND_BOX,
                ..default()
            },
            paint,
        );
    }

    /// The dark face of an instrument with the cream edge of a die-cut sticker. Nothing light lies
    /// below the face, or it would shine through while the plate fades.
    pub fn plate(&mut self, area: Rect, round: f32, lean: f32, face: Color) {
        use crate::ui::{color, edge};
        let ink = Paint::sticker(Color::NONE, edge::NORMAL);
        let outer = area.inflate(PLATE_EDGE);
        self.bar(outer, round + PLATE_EDGE, lean, 1.0, Cells::default(), ink);
        let face = Paint::flat(face).rim(PLATE_EDGE).rim_color(color::PAPER);
        self.bar(area, round, lean, 1.0, Cells::default(), face);
    }

    /// A line with round ends.
    pub fn line(&mut self, from: Vec2, to: Vec2, width: f32, paint: Paint) {
        let along = to - from;
        let half = Vec2::new((along.length() + width) / 2.0, width / 2.0);
        let turn = along.normalize_or(Vec2::X);
        self.push(
            Prim {
                center: ((from + to) / 2.0).into(),
                half: half.into(),
                turn: turn.into(),
                shape: [width / 2.0 * self.scale, 0.0, 0.0, 0.0],
                extra: [0.0, 0.0, 1.0, 0.0],
                kind: KIND_BOX,
                ..default()
            },
            paint,
        );
    }

    /// Part of a ring. Degrees, clockwise, 0 is up. `cells` are cut from `full`, so that a gauge
    /// and its background have the same cells.
    pub fn arc(
        &mut self,
        at: Vec2,
        radius: f32,
        width: f32,
        start: f32,
        sweep: f32,
        cells: Option<(Cells, f32)>,
        paint: Paint,
    ) {
        if sweep <= 0.0 || radius <= 0.0 {
            return;
        }
        let (cells, full) = cells.unwrap_or((Cells::default(), sweep));
        self.push(
            Prim {
                center: at.into(),
                half: [radius + width / 2.0; 2],
                shape: [
                    radius * self.scale,
                    width / 2.0 * self.scale,
                    start.to_radians(),
                    sweep.to_radians().min(TAU),
                ],
                uv: [full.to_radians(), 0.0, 0.0, 0.0],
                extra: [
                    cells.count as f32,
                    cells.gap * self.scale,
                    ARC_CORNER * self.scale,
                    0.0,
                ],
                kind: KIND_ARC,
                ..Self::upright()
            },
            paint,
        );
    }

    /// A round window on the arena, in the colours of the car's own level and of the floors below.
    pub fn map(&mut self, at: Vec2, radius: f32, view: MapView, own: Color, below: Color) {
        let corner = self.ink.chart_corner;
        let (spot, zone_radius, color) = view.zone.unwrap_or((Vec2::ZERO, 0.0, Color::NONE));
        let center = view.center;
        // Zoom is per design pixel of the window, whatever the scale of this pen is.
        let zoom = view.zoom / self.scale;
        self.push(
            Prim {
                center: at.into(),
                half: [radius; 2],
                turn: view.ahead.into(),
                shape: [center.x, center.z, zoom, radius * self.scale],
                uv: [center.y, center.y + view.headroom, corner.x, corner.y],
                extra: [spot.x, spot.y, zone_radius, 0.0],
                kind: KIND_MAP,
                ..default()
            },
            Paint::flat(own).to(below).rim_color(color),
        );
    }

    /// An icon, `size` pixels wide, turned clockwise by `turn` degrees.
    pub fn icon(&mut self, icon: Icon, at: Vec2, size: f32, turn: f32, paint: Paint) {
        let cell = self.ink.atlas.icon(icon);
        let texel = size / (cell.size.x - 2.0 * cell.spread).max(1.0);
        self.tile(cell, at, texel, turn, paint);
    }

    /// A drawing from [`Ink::keep`]. `texel` is the size of one of its texels in pixels.
    pub fn stamp(&mut self, stamp: Stamp, at: Vec2, texel: f32, turn: f32, paint: Paint) {
        self.tile(stamp.0, at, texel, turn, paint);
    }

    /// Writes one line and returns its width.
    pub fn text(
        &mut self,
        text: &str,
        at: Vec2,
        size: f32,
        face: Face,
        align: Align,
        paint: Paint,
    ) -> f32 {
        let width = self.width(text, size, face);
        let left = match align {
            Align::Left => 0.0,
            Align::Center => -width / 2.0,
            Align::Right => -width,
        };
        let baseline = at.y + self.ink.atlas.cap(face) * size / 2.0;
        // The thickness goes below the whole word first, or letters would cover their neighbours.
        if paint.drop > 0.0 {
            let below = Paint {
                fill: paint.rim_color,
                end: paint.rim_color,
                drop: 0.0,
                ..paint
            };
            let from = Vec2::new(at.x + left, baseline + paint.drop);
            self.letters(text, from, size, face, below);
        }
        if paint.rim > 0.0 {
            let rim = Paint {
                fill: paint.rim_color,
                end: paint.rim_color,
                drop: 0.0,
                ..paint
            };
            self.letters(text, Vec2::new(at.x + left, baseline), size, face, rim);
        }
        let face_paint = Paint {
            rim: 0.0,
            drop: 0.0,
            ..paint
        };
        self.letters(
            text,
            Vec2::new(at.x + left, baseline),
            size,
            face,
            face_paint,
        );
        width
    }

    /// Width of a line of text.
    pub fn width(&mut self, text: &str, size: f32, face: Face) -> f32 {
        let atlas = &mut self.ink.atlas;
        let mut previous = None;
        let mut em = 0.0;
        for letter in text.chars() {
            if let Some(left) = previous.replace(letter) {
                em += atlas.kern(face, left, letter);
            }
            em += atlas.glyph(face, letter).map_or(0.5, |g| g.advance);
        }
        em * size
    }

    fn letters(&mut self, text: &str, from: Vec2, size: f32, face: Face, paint: Paint) {
        let mut previous = None;
        let mut x = from.x;
        for letter in text.chars() {
            if let Some(left) = previous.replace(letter) {
                x += self.ink.atlas.kern(face, left, letter) * size;
            }
            let Some(glyph) = self.ink.atlas.glyph(face, letter) else {
                x += 0.5 * size;
                continue;
            };
            if glyph.cell.size.x > 0.0 {
                let at = Vec2::new(x, from.y) + glyph.middle * size;
                self.tile(glyph.cell, at, size / font::EM, 0.0, paint);
            }
            x += glyph.advance * size;
        }
    }

    fn tile(&mut self, cell: Cell, at: Vec2, texel: f32, turn: f32, paint: Paint) {
        if cell.size.x <= 0.0 {
            return;
        }
        let turn = Vec2::from_angle(turn.to_radians());
        // The field ends at the margin of the tile, so a rim cannot be wider than that. What the
        // rim does not need is cut off to save pixels.
        let rim = paint.rim.min((cell.spread - 1.5) * texel);
        let reach = rim / texel + 1.5;
        let cut = (cell.spread - reach).max(0.0);
        let (min, max) = (cell.min + cut, cell.min + cell.size - cut);
        let paint = Paint { rim, ..paint };
        self.push(
            Prim {
                center: at.into(),
                half: ((max - min) * texel / 2.0).into(),
                turn: turn.into(),
                shape: [texel * self.scale, 0.0, 0.0, 0.0],
                uv: [min.x, min.y, max.x, max.y],
                extra: [0.0, 0.0, 1.0, 0.0],
                kind: KIND_TILE,
                ..default()
            },
            paint,
        );
    }

    fn upright() -> Prim {
        Prim {
            turn: [1.0, 0.0],
            ..default()
        }
    }

    /// Moves a shape from the pen's coordinates to the sheet and adds the paint.
    fn push(&mut self, prim: Prim, paint: Paint) {
        if self.alpha <= 0.002 {
            return;
        }
        let place = |p: [f32; 2]| self.origin + Vec2::from(p) * self.scale;
        let prim = Prim {
            center: place(prim.center).into(),
            half: (Vec2::from(prim.half) * self.scale).into(),
            rim: paint.rim * self.scale,
            fill: pack(paint.fill, self.alpha),
            end: pack(paint.end, self.alpha),
            rim_color: pack(paint.rim_color, self.alpha),
            ..prim
        };
        if paint.drop > 0.0 {
            let mut below = prim;
            below.center[1] += paint.drop * self.scale;
            below.fill = prim.rim_color;
            below.end = prim.rim_color;
            self.ink.prims.push(below);
        }
        self.ink.prims.push(prim);
    }
}

fn pack(color: Color, alpha: f32) -> u32 {
    let color = color.to_srgba();
    u32::from_le_bytes(color.with_alpha(color.alpha * alpha).to_u8_array())
}

pub fn plugin(app: &mut App) {
    app.insert_resource(Ink::new()).add_plugins(render::plugin);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_is_placed_by_its_alignment() {
        let mut ink = Ink::new();
        let mut spans = Vec::new();
        for align in [Align::Left, Align::Center, Align::Right] {
            ink.wipe();
            let mut pen = ink.pen(Vec2::ZERO, 1.0, 1.0);
            let width = pen.text(
                "142",
                Vec2::new(500.0, 300.0),
                40.0,
                Face::Display,
                align,
                Paint::flat(Color::WHITE),
            );
            assert!((40.0..90.0).contains(&width), "{width}");
            let xs: Vec<f32> = ink.prims.iter().map(|p| p.center[0]).collect();
            assert_eq!(xs.len(), 3);
            spans.push(xs.iter().sum::<f32>() / 3.0);
        }
        assert!(spans[0] > 505.0 && (spans[1] - 500.0).abs() < 4.0 && spans[2] < 495.0);
    }

    #[test]
    fn pens_nest() {
        let mut ink = Ink::new();
        let mut pen = ink.pen(Vec2::new(100.0, 100.0), 2.0, 0.5);
        pen.at(Vec2::new(10.0, 0.0)).sized(0.5).disc(
            Vec2::new(4.0, 0.0),
            3.0,
            Paint::flat(Color::WHITE),
        );
        assert_eq!(ink.prims[0].center, [124.0, 100.0]);
        assert_eq!(ink.prims[0].half, [3.0, 3.0]);
        assert_eq!(ink.prims[0].fill >> 24, 128);
    }

    #[test]
    fn the_shader_struct_has_no_padding() {
        assert_eq!(size_of::<Prim>(), 96);
    }
}
