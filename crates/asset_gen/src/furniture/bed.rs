//! The bed frame: turned walnut posts on casters, head and foot boards with spindles, side rails, and
//! the slats you see from the cavern below. Mattress and bedding come from `soft.rs`; they lie
//! between the rails on the slats.

use super::hardware::{BRASS, on_surface, plug, screw};
use super::kit::{Build, Facing};
use super::shapes::{cylinder, cylinder_along, smooth};
use super::turnery::{post_foot, post_top, spindle};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const WALNUT: Surface = Surface::new(SurfaceKind::WalnutDark);
/// End grain and plugs drink more varnish and come out darker.
const WALNUT_END: Surface = Surface::tinted(SurfaceKind::WalnutDark, [196, 180, 170]);
const SLAT_WOOD: Surface = Surface::new(SurfaceKind::PineRaw);
const TYRE: Surface = Surface::new(SurfaceKind::BlackPlastic);

/// Height of the casters under the posts.
const CASTER: f32 = 4.4;
/// Width of the turned foot at the height of a car, as a share of the block's.
const FOOT_WIDTH: f32 = 0.72;
/// The square block of a post, where rails and boards join it.
const BLOCK: (f32, f32) = (20.0, 36.0);
/// How far the rails sit behind the outer face of the posts.
const RAIL_SETBACK: f32 = 0.8;
const RAIL_THICK: f32 = 2.6;
const RAIL_BOTTOM: f32 = 22.0;
const SLATS: usize = 15;
const SLAT_WIDTH: f32 = 7.0;
const SLAT_THICK: f32 = 1.4;
const BOARD_THICK: f32 = 3.0;
const SPINDLES: usize = 11;

#[derive(Clone, Copy, Debug)]
pub struct BedSpec {
    /// Along the world axes, like the plan: the frame with its tallest posts.
    pub size: Vec3,
    /// The way the foot of the bed points.
    pub facing: Facing,
    /// Edge of the square posts.
    pub post: f32,
    /// Height of the posts at the foot.
    pub foot_height: f32,
    /// Highest point of the board between them. Below the mattress, so cars can jump over it.
    pub foot_board: f32,
    /// Top of the side rails.
    pub rail_top: f32,
    /// Top of the slats, where the mattress lies.
    pub slat_top: f32,
}

impl Default for BedSpec {
    fn default() -> Self {
        Self {
            size: Vec3::new(110.0, 96.0, 212.0),
            facing: Facing::South,
            post: 7.0,
            foot_height: 66.0,
            foot_board: 50.0,
            rail_top: 30.0,
            slat_top: 27.4,
        }
    }
}

/// A single bed without bedding. The space below the slats stays open on all sides.
pub fn bed(spec: &BedSpec, detail: Detail) -> Piece {
    let size = spec.facing.local(spec.size);
    let mut b = Build::new(detail, 0x0BED_51DE);
    let corner = Vec2::new(size.x - spec.post, size.z - spec.post) / 2.0;
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0f32)] {
        let height = if sz > 0.0 { size.y } else { spec.foot_height };
        let at = Transform::from_xyz(sx * corner.x, 0.0, sz * corner.y);
        b.within(at, |b| post(b, spec, height, Vec2::new(sx, sz)));
    }
    side_rails(&mut b, spec, size);
    slats(&mut b, spec, size);
    let span = size.x - 2.0 * spec.post;
    let foot = Transform::from_xyz(0.0, 0.0, -corner.y);
    b.within(foot, |b| end_board(b, spec, span, spec.foot_board));
    let head = Transform::from_xyz(0.0, 0.0, corner.y);
    b.within(head, |b| end_board(b, spec, span, size.y - 5.0));
    spec.facing.apply(b.finish())
}

/// One post with its caster. `outside` points away from the middle of the bed.
fn post(b: &mut Build, spec: &BedSpec, height: f32, outside: Vec2) {
    let half = spec.post / 2.0;
    caster(b, outside);
    let up = |y: f32| Transform::from_xyz(0.0, y, 0.0);
    b.turned(
        "posts",
        WALNUT,
        &post_foot(BLOCK.0 - CASTER + 0.1, half * 0.98),
        26,
        up(CASTER),
    );
    let (low, high) = (
        Vec3::new(-half, BLOCK.0, -half),
        Vec3::new(half, BLOCK.1, half),
    );
    b.board("posts", WALNUT, low, high, 0.45);
    let top = post_top(height - BLOCK.1 + 0.1, half * 0.98);
    b.turned("posts", WALNUT, &top, 26, up(BLOCK.1 - 0.1));
    // Brass caps over the bolts that hold the rails.
    for y in [23.8, 28.2] {
        let face = Vec3::new(0.0, y, outside.y * half);
        let out = on_surface(face, Vec3::Z * outside.y);
        bolt_cover(b, out);
        let face = Vec3::new(outside.x * half, y, 0.0);
        bolt_cover(b, on_surface(face, Vec3::X * outside.x));
    }
    // Cars drive close to the turned foot, which is much slimmer than the block above it.
    let wood = GroundSurface::Hardwood;
    let foot = half * FOOT_WIDTH;
    b.solid(
        Vec3::new(-foot, 0.0, -foot),
        Vec3::new(foot, BLOCK.0, foot),
        wood,
    );
    b.solid(low, Vec3::new(half, height - 3.0, half), wood);
}

fn bolt_cover(b: &mut Build, at: Transform) {
    if b.visuals() {
        let dome = smooth(
            &[
                Vec2::ZERO,
                Vec2::new(0.95, 0.0),
                Vec2::new(0.95, 0.0),
                Vec2::new(0.92, 0.12),
                Vec2::new(0.6, 0.36),
                Vec2::new(0.0, 0.46),
            ],
            2,
        );
        let mesh = super::shapes::turned(&dome, 18);
        b.mesh("brass", BRASS, &mesh, at * super::hardware::out_of_front());
    }
}

/// A brass caster with a rubber wheel, turned to wherever the bed was last pushed.
fn caster(b: &mut Build, outside: Vec2) {
    if !b.visuals() {
        return;
    }
    let turn = b.dice.range(-0.7, 0.7) + outside.x * 0.4;
    let swivel = Transform::from_rotation(Quat::from_rotation_y(turn));
    let cup = cylinder(2.3, 0.7, 0.15, 24);
    b.mesh(
        "brass",
        BRASS,
        &cup,
        Transform::from_xyz(0.0, CASTER - 0.55, 0.0),
    );
    let stem = cylinder(0.75, 0.7, 0.1, 14);
    b.mesh(
        "brass",
        BRASS,
        &stem,
        Transform::from_xyz(0.0, CASTER - 1.1, 0.0),
    );
    b.within(swivel, |b| {
        // The fork: two cheeks that lean back to the axle.
        let axle = Vec3::new(0.0, 1.55, 0.7);
        for side in [-1.0f32, 1.0] {
            let cheek = [
                Vec2::new(-1.0, 3.45),
                Vec2::new(-0.2, 1.1),
                Vec2::new(0.35, 0.75),
                Vec2::new(1.05, 0.8),
                Vec2::new(1.35, 1.35),
                Vec2::new(1.3, 2.2),
                Vec2::new(1.0, 3.45),
            ];
            // Outline x is the bed's z.
            let at = Transform::from_xyz(side * 0.98, 0.0, 0.0)
                .with_rotation(Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2));
            b.sawn("brass", BRASS, &cheek, &[], 0.22, 0.06, 1, at);
        }
        let bridge = Vec3::new(1.05, 0.14, 1.0);
        b.board(
            "brass",
            BRASS,
            Vec3::Y * 3.4 - bridge,
            Vec3::Y * 3.4 + bridge,
            0.08,
        );
        let wheel = cylinder_along(0, 1.5, 1.35, 0.28, 28);
        b.mesh(
            "caster_wheels",
            TYRE,
            &wheel,
            Transform::from_translation(axle),
        );
        let pin = cylinder_along(0, 0.42, 2.5, 0.08, 12);
        b.mesh("brass", BRASS, &pin, Transform::from_translation(axle));
    });
}

fn side_rails(b: &mut Build, spec: &BedSpec, size: Vec3) {
    let half = size.x / 2.0;
    let end = size.z / 2.0 - spec.post;
    for side in [-1.0f32, 1.0] {
        let outer = half - RAIL_SETBACK;
        let inner = outer - RAIL_THICK;
        let between = |a: f32, c: f32| (side * a).min(side * c)..(side * a).max(side * c);
        let x = between(inner, outer);
        b.block(
            "rails",
            WALNUT,
            Vec3::new(x.start, RAIL_BOTTOM, -end - 0.4),
            Vec3::new(x.end, spec.rail_top, end + 0.4),
            0.35,
            GroundSurface::Hardwood,
        );
        for z in [-end + 2.2, end - 2.2] {
            for y in [23.8, 28.2] {
                let at = on_surface(Vec3::new(side * outer, y, z), Vec3::X * side);
                plug(b, "plugs", WALNUT_END, at, 0.55);
            }
        }
        // The cleat the slats lie on, screwed to the inside.
        let x = between(inner - 2.0, inner + 0.05);
        let top = spec.slat_top - SLAT_THICK;
        b.board(
            "rails",
            WALNUT,
            Vec3::new(x.start, top - 2.2, -end + 1.0),
            Vec3::new(x.end, top, end - 1.0),
            0.15,
        );
        for k in 0..9 {
            let z = (k as f32 / 8.0 - 0.5) * 2.0 * (end - 8.0);
            let face = Vec3::new(side * (inner - 2.0), top - 1.1, z);
            screw(
                b,
                "steel",
                super::hardware::STEEL,
                on_surface(face, Vec3::X * -side),
                0.36,
            );
        }
    }
}

fn slats(b: &mut Build, spec: &BedSpec, size: Vec3) {
    let reach = size.x / 2.0 - RAIL_SETBACK - RAIL_THICK - 0.25;
    let end = size.z / 2.0 - spec.post;
    let (low, high) = (spec.slat_top - SLAT_THICK, spec.slat_top);
    let pitch = (2.0 * end - 4.0) / SLATS as f32;
    for k in 0..SLATS {
        if !b.visuals() {
            break;
        }
        let z = -end + 2.0 + pitch * (k as f32 + 0.5) + b.dice.around_zero(0.35);
        let skew = b.dice.around_zero(0.006);
        let shade = b.shade(SLAT_WOOD);
        let half = Vec3::new(reach, SLAT_THICK / 2.0, SLAT_WIDTH / 2.0);
        let at = Transform::from_xyz(0.0, (low + high) / 2.0, z)
            .with_rotation(Quat::from_rotation_y(skew));
        b.within(at, |b| b.board("slats", shade, -half, half, 0.28));
        // Screwed down at both ends.
        for x in [-reach + 1.1, reach - 1.1] {
            let at = on_surface(Vec3::new(x, high, z), Vec3::Y);
            screw(b, "steel", super::hardware::STEEL, at, 0.34);
        }
    }
    b.solid(
        Vec3::new(-reach, low, -end),
        Vec3::new(reach, high, end),
        GroundSurface::Hardwood,
    );
}

/// A head or foot board between two posts: a lower rail, spindles, and a rail with a gentle arch.
/// `top` is the highest point of the arch.
fn end_board(b: &mut Build, spec: &BedSpec, span: f32, top: f32) {
    let half = Vec2::new(span / 2.0 + 0.4, BOARD_THICK / 2.0);
    b.board(
        "rails",
        WALNUT,
        Vec3::new(-half.x, RAIL_BOTTOM, -half.y),
        Vec3::new(half.x, spec.rail_top + 1.0, half.y),
        0.4,
    );
    // The arch: from the sides it rises along a sine, so it meets the posts level.
    let (side_height, crown) = (6.0, 4.0);
    let rail = top - side_height - crown;
    let steps = 24;
    let mut outline = vec![Vec2::new(-half.x, 0.0), Vec2::new(half.x, 0.0)];
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let lift = 0.5 - 0.5 * (t * std::f32::consts::TAU).cos();
        outline.push(Vec2::new(
            half.x - t * 2.0 * half.x,
            side_height + crown * lift,
        ));
    }
    let up = Transform::from_xyz(0.0, rail, 0.0);
    b.sawn("rails", WALNUT, &outline, &[], BOARD_THICK, 0.5, 0, up);
    let foot = spec.rail_top + 0.8;
    let profile = spindle(rail - foot + 0.4, 1.15);
    for k in 0..SPINDLES {
        let x = span * ((k as f32 + 0.5) / SPINDLES as f32 - 0.5);
        b.turned(
            "spindles",
            WALNUT,
            &profile,
            14,
            Transform::from_xyz(x, foot, 0.0),
        );
    }
    // One wall for the cars: the spindles stand closer together than any of them is wide. The top is
    // cut into five boxes that follow the arch.
    let ground = GroundSurface::Hardwood;
    let full = span / 2.0;
    b.solid(
        Vec3::new(-full, RAIL_BOTTOM, -half.y),
        Vec3::new(full, rail + side_height - 1.0, half.y),
        ground,
    );
    let mut points = Vec::new();
    for i in 0..=steps {
        let t = i as f32 / steps as f32 * 2.0 - 1.0;
        let flat = 0.5 + 0.5 * (t * std::f32::consts::PI).cos();
        // The arch is hollow near the posts; the hull only wraps its round middle.
        if t.abs() <= 0.5 {
            let y = rail + side_height + crown * flat;
            points.extend([-half.y, half.y].map(|z| Vec3::new(t * full, y, z)));
        }
    }
    let low = rail + 2.0;
    for x in [-full, full] {
        for z in [-half.y, half.y] {
            points.push(Vec3::new(x, low, z));
            points.push(Vec3::new(x, rail + side_height, z));
        }
    }
    b.hull(points, ground);
}

/// Outline of the space the mattress may use, for whoever makes the bedding: middle and half size.
pub fn mattress_space(spec: &BedSpec) -> (Vec3, Vec3) {
    let size = spec.facing.local(spec.size);
    let half = Vec3::new(
        size.x / 2.0 - RAIL_SETBACK - RAIL_THICK,
        10.0,
        size.z / 2.0 - spec.post,
    );
    (Vec3::Y * (spec.slat_top + half.y), half)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::furniture::check::piece_is_sound;

    #[test]
    fn the_cavern_below_is_open_and_the_mattress_fits() {
        let spec = BedSpec::default();
        let piece = bed(&spec, Detail::Full);
        piece_is_sound(&piece).unwrap();
        // The bedding is 99 wide and 197 long.
        let (_, half) = mattress_space(&spec);
        assert!(half.x >= 50.0 && half.z >= 99.0, "{half}");
    }
}
