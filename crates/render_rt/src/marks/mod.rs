//! Marks on the solid world: skids, tyre tracks, scorch, chips, splashes.
//!
//! A mark is a flat patch that tints what lies under it. It multiplies the finished picture of the
//! solid things, which comes out the same as a different surface colour, so neither materials nor any
//! lighting mode need to know about it. Order does not matter either: multiplying commutes. The patch
//! is compared with the depth of the picture, so it hangs neither over edges nor on things that
//! stand in front of it.
//!
//! ```ignore
//! fn crash(mut marks: ResMut<Marks>) {
//!     marks.add(Mark::round(MarkKind::Scorch, point, normal, 6.0, 0.3));
//! }
//! ```
//!
//! Marks live in a ring of fixed size; the oldest give way.

mod draw;

use bevy::prelude::*;
use bytemuck::{Pod, Zeroable};

/// The most marks that exist at once.
pub const MAX_MARKS: usize = 16_384;
/// The clock of the marks starts over after this many seconds, so that 32 bits stay exact.
/// `CLOCK_WRAP` in the shader is the same.
const CLOCK_WRAP: f64 = 4096.0;

/// When marks are drawn, inside Bevy's `Core3d` schedule: after the lighting of the solid world is
/// done, before anything see-through and before the upscaler remembers the picture.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MarkSystems;

/// The pattern of a [`Mark`]. All but the last four are strips.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u32)]
pub enum MarkKind {
    /// Rubber that a sliding tyre left on a hard floor, in the pattern of its tread.
    #[default]
    Skid = 0,
    /// Pile pressed down by a tyre.
    Press = 1,
    /// The same from the bars of a tank belt.
    Cleat = 2,
    /// A wet track that dries up.
    Wet = 3,
    /// The black star an explosion leaves.
    Scorch = 4,
    /// A small dent with a bright broken rim.
    Chip = 5,
    /// A soft smudge of soot.
    Soot = 6,
    /// A splash of liquid with drops around it.
    Splat = 7,
}

/// One patch: a quad from one line to another.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub kind: MarkKind,
    /// Middle of the first and of the last line across the patch.
    pub ends: [Vec3; 2],
    /// Half of those lines. Neighbours in a strip share them, so that there is no seam. A strip leaves
    /// and arrives at right angles to them: it is a curve, not a straight piece.
    pub sides: [Vec3; 2],
    /// How strong it is at both ends, 0 to 1.
    pub strength: [f32; 2],
    /// Distance along the strip at both ends, for the pattern.
    pub along: [f32; 2],
    pub normal: Vec3,
    /// How far above the patch the surface really is, for pile and bumps.
    pub lift: f32,
    /// How far the surface may be away from there.
    pub reach: f32,
    /// What the surface colour is multiplied with at full strength.
    pub tint: LinearRgba,
    /// Seconds until it has faded away.
    pub life: f32,
}

impl Mark {
    /// A round patch, turned at random by `turn` radians.
    pub fn round(kind: MarkKind, at: Vec3, normal: Vec3, radius: f32, turn: f32) -> Self {
        let normal = normal.normalize_or(Vec3::Y);
        let (u, v) = normal.any_orthonormal_pair();
        let (s, c) = turn.sin_cos();
        let (side, ahead) = (u * c + v * s, v * c - u * s);
        Self {
            kind,
            ends: [at - ahead * radius, at + ahead * radius],
            sides: [side * radius; 2],
            normal,
            ..default()
        }
    }
}

impl Default for Mark {
    fn default() -> Self {
        Self {
            kind: MarkKind::Skid,
            ends: [Vec3::ZERO; 2],
            sides: [Vec3::X; 2],
            strength: [1.0; 2],
            along: [0.0, 1.0],
            normal: Vec3::Y,
            lift: 0.02,
            reach: 0.12,
            tint: LinearRgba::rgb(0.20, 0.19, 0.18),
            life: 40.0,
        }
    }
}

/// Mirrors `Mark` in `marks.wesl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct GpuMark {
    from: [f32; 3],
    birth: f32,
    to: [f32; 3],
    life: f32,
    side_from: [f32; 3],
    strength_from: f32,
    side_to: [f32; 3],
    strength_to: f32,
    normal: [f32; 3],
    reach: f32,
    tint: [f32; 3],
    lift: f32,
    along: [f32; 2],
    kind: u32,
    seed: u32,
}

/// Names a mark, to let it grow. Outlives the mark without harm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkId(u64);

/// Everything that has left a mark.
#[derive(Resource)]
pub struct Marks {
    /// Number of marks ever made.
    made: u64,
    /// Seconds on the clock, which stops while the game is paused.
    now: f64,
    births: Vec<f32>,
    /// Marks the renderer has not seen yet, with their slots.
    changed: Vec<(u32, GpuMark)>,
}

impl Default for Marks {
    fn default() -> Self {
        Self {
            made: 0,
            now: 0.0,
            births: vec![0.0; MAX_MARKS],
            changed: Vec::new(),
        }
    }
}

impl Marks {
    pub fn add(&mut self, mark: Mark) -> MarkId {
        let id = MarkId(self.made);
        self.made += 1;
        let birth = (self.now % CLOCK_WRAP) as f32;
        self.births[slot(id)] = birth;
        self.write(id, mark, birth);
        id
    }

    /// Replaces a mark but not its age: a strip grows with its wheel. False if it is long gone.
    pub fn change(&mut self, id: MarkId, mark: Mark) -> bool {
        let there = id.0 < self.made && self.made - id.0 <= MAX_MARKS as u64;
        if there {
            self.write(id, mark, self.births[slot(id)]);
        }
        there
    }

    fn write(&mut self, id: MarkId, mark: Mark, birth: f32) {
        // Mixes the number so that neighbours look different; strips must not, their seed is fixed.
        let strip = (mark.kind as u32) < MarkKind::Scorch as u32;
        let seed = if strip {
            7
        } else {
            (id.0 as u32).wrapping_mul(0x9E37_79B9) >> 16
        };
        self.changed.push((
            slot(id) as u32,
            GpuMark {
                from: mark.ends[0].to_array(),
                birth,
                to: mark.ends[1].to_array(),
                life: mark.life,
                side_from: mark.sides[0].to_array(),
                strength_from: mark.strength[0],
                side_to: mark.sides[1].to_array(),
                strength_to: mark.strength[1],
                normal: mark.normal.to_array(),
                reach: mark.reach,
                tint: [mark.tint.red, mark.tint.green, mark.tint.blue],
                lift: mark.lift,
                along: mark.along,
                kind: mark.kind as u32,
                seed,
            },
        ));
    }
}

fn slot(id: MarkId) -> usize {
    (id.0 % MAX_MARKS as u64) as usize
}

fn tick(time: Res<Time<Virtual>>, mut marks: ResMut<Marks>) {
    marks.now = time.elapsed_secs_f64();
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<Marks>()
        .add_systems(First, tick.after(bevy::time::TimeSystems));
    draw::plugin(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_strip_grows_until_its_place_is_taken() {
        let mut marks = Marks::default();
        let first = marks.add(Mark::default());
        assert!(marks.change(first, Mark::default()));
        for _ in 1..MAX_MARKS {
            marks.add(Mark::default());
        }
        assert!(marks.change(first, Mark::default()));
        marks.add(Mark::default());
        assert!(!marks.change(first, Mark::default()));
    }

    #[test]
    fn round_marks_lie_flat() {
        let normal = Vec3::new(0.3, 0.8, -0.2).normalize();
        let mark = Mark::round(MarkKind::Scorch, Vec3::ONE, normal, 3.0, 1.1);
        let ahead = mark.ends[1] - mark.ends[0];
        assert!(ahead.dot(normal).abs() < 1e-4);
        assert!(mark.sides[0].dot(normal).abs() < 1e-4);
        assert!(mark.sides[0].dot(ahead).abs() < 1e-3);
        assert!((ahead.length() - 6.0).abs() < 1e-3);
    }
}
