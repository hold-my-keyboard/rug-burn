//! What an electrician screwed to the walls: outlets, light switch, air vent and the ceiling lamp.
//! Everything on a wall has its origin in the middle of its back and looks toward `-Z`.

use crate::furniture::hardware::{BRASS, STEEL, screw};
use crate::furniture::kit::Build;
use crate::furniture::shapes::{
    ball, circle, cylinder, rounded_rect, shifted, smooth, torus, tube,
};
use crate::piece::{Detail, Piece};
use crate::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;

const IVORY: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [236, 229, 208]);
const DARK: Surface = Surface::new(SurfaceKind::InteriorDark);
const GRILLE: Surface = Surface::tinted(SurfaceKind::EnamelMetal, [226, 222, 208]);
const PAPER: Surface = Surface::tinted(SurfaceKind::PaperSheet, [255, 250, 238]);
const RING: Surface = Surface::tinted(SurfaceKind::ColorPlastic, [238, 178, 84]);
const CORD: Surface = Surface::tinted(SurfaceKind::BlackPlastic, [255, 255, 255]);

const PLATE: Vec2 = Vec2::new(3.9, 6.1);
/// How far the plates stand out from the wall.
const PLATE_THICK: f32 = 0.55;
/// Middle of each socket of an outlet over and under the middle of its plate.
pub const SOCKET: f32 = 2.15;

/// A double wall outlet, 7.8 wide and 12.2 high, with real slots.
pub fn outlet(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0071_0E70);
    if b.visuals() {
        let face = Transform::from_xyz(0.0, 0.0, 0.1 - PLATE_THICK / 2.0);
        let sockets: Vec<Vec<Vec2>> = [-SOCKET, SOCKET]
            .iter()
            .map(|y| shifted(&socket_outline(0.06), Vec2::new(0.0, *y)))
            .collect();
        let plate = rounded_rect(PLATE, 0.6, 4);
        b.sawn(
            "outlets",
            IVORY,
            &plate,
            &sockets,
            PLATE_THICK,
            0.2,
            1,
            face,
        );
        b.board(
            "outlet_holes",
            DARK,
            Vec3::new(-2.6, -4.6, -0.12),
            Vec3::new(2.6, 4.6, 0.02),
            0.0,
        );
        for y in [-SOCKET, SOCKET] {
            socket(&mut b, "outlets", IVORY, Transform::from_xyz(0.0, y, -0.3));
        }
        let middle = Transform::from_xyz(0.0, 0.0, 0.1 - PLATE_THICK);
        screw(&mut b, "steel", STEEL, middle, 0.32);
    }
    plate_solid(&mut b);
    b.finish()
}

/// The face of one socket with its three slots, 0.62 thick around `at`, looking toward `-Z`.
pub(in crate::furniture) fn socket(
    b: &mut Build,
    name: &'static str,
    surface: Surface,
    at: Transform,
) {
    let slots = [
        rounded_rect(Vec2::new(0.11, 0.48), 0.04, 1),
        rounded_rect(Vec2::new(0.11, 0.38), 0.04, 1),
        circle(Vec2::ZERO, 0.26, 10),
    ];
    let places = [
        Vec2::new(-0.68, 0.32),
        Vec2::new(0.68, 0.32),
        Vec2::new(0.0, -0.75),
    ];
    let holes: Vec<_> = slots
        .iter()
        .zip(places)
        .map(|(slot, at)| shifted(slot, at))
        .collect();
    b.sawn(
        name,
        surface,
        &socket_outline(0.0),
        &holes,
        0.62,
        0.1,
        1,
        at,
    );
}

/// The outline of a socket: a circle with flat top and bottom, grown by `by`.
pub(in crate::furniture) fn socket_outline(by: f32) -> Vec<Vec2> {
    let flat = 1.42 + by;
    circle(Vec2::ZERO, 1.72 + by, 32)
        .into_iter()
        .map(|p| Vec2::new(p.x, p.y.clamp(-flat, flat)))
        .collect()
}

fn plate_solid(b: &mut Build) {
    b.solid(
        Vec3::new(-PLATE.x, -PLATE.y, 0.1 - PLATE_THICK),
        Vec3::new(PLATE.x, PLATE.y, 0.5),
        GroundSurface::HardPlastic,
    );
}

/// A light switch with a toggle, switched on.
pub fn light_switch(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0511_7C80);
    if b.visuals() {
        let face = Transform::from_xyz(0.0, 0.0, 0.1 - PLATE_THICK / 2.0);
        let slot = rounded_rect(Vec2::new(0.55, 1.25), 0.1, 2);
        let plate = rounded_rect(PLATE, 0.6, 4);
        b.sawn("outlets", IVORY, &plate, &[slot], PLATE_THICK, 0.2, 1, face);
        b.board(
            "outlet_holes",
            DARK,
            Vec3::new(-0.9, -1.6, -0.12),
            Vec3::new(0.9, 1.6, 0.02),
            0.0,
        );
        let lever = [
            Vec2::new(-0.45, 0.0),
            Vec2::new(0.45, 0.0),
            Vec2::new(0.36, 1.7),
            Vec2::new(0.0, 1.95),
            Vec2::new(-0.36, 1.7),
        ];
        let up = Transform::from_xyz(0.0, 0.1, 0.0)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2 + 0.5));
        b.sawn("outlets", IVORY, &lever, &[], 0.72, 0.16, 1, up);
        for y in [-4.4f32, 4.4] {
            let at = Transform::from_xyz(0.0, y, 0.1 - PLATE_THICK);
            screw(&mut b, "steel", STEEL, at, 0.32);
        }
    }
    plate_solid(&mut b);
    b.finish()
}

/// An air vent with tilted louvres and a lever, `size` wide and high.
pub fn vent(size: Vec2, detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x7E47);
    let half = size / 2.0;
    let thick = 0.9;
    if b.visuals() {
        let border = 2.0;
        let clear = half - Vec2::splat(border);
        let frame = rounded_rect(half, 0.5, 3);
        let bar = 0.7;
        let left = [
            Vec2::new(-clear.x, -clear.y),
            Vec2::new(-bar / 2.0, -clear.y),
            Vec2::new(-bar / 2.0, clear.y),
            Vec2::new(-clear.x, clear.y),
        ];
        let right = left.map(|p| Vec2::new(-p.x, p.y));
        let face = Transform::from_xyz(0.0, 0.0, 0.1 - thick / 2.0);
        b.sawn(
            "vent",
            GRILLE,
            &frame,
            &[left.to_vec(), right.to_vec()],
            thick,
            0.28,
            0,
            face,
        );
        b.board(
            "outlet_holes",
            DARK,
            Vec3::new(-clear.x - 0.5, -clear.y - 0.5, -0.02),
            Vec3::new(clear.x + 0.5, clear.y + 0.5, 0.08),
            0.0,
        );
        let louvres = 9;
        for k in 0..louvres {
            let y = clear.y * 2.0 * ((k as f32 + 0.5) / louvres as f32 - 0.5);
            let tilt = Quat::from_rotation_x(0.75 + b.dice.around_zero(0.03));
            let at = Transform::from_xyz(0.0, y, -0.4).with_rotation(tilt);
            b.within(at, |b| {
                let blade = Vec3::new(clear.x + 0.1, 0.06, 0.62);
                b.board("vent", GRILLE, -blade, blade, 0.04);
            });
        }
        for x in [-half.x + 1.0, half.x - 1.0] {
            let at = Transform::from_xyz(x, 0.0, 0.1 - thick);
            screw(&mut b, "steel", STEEL, at, 0.36);
        }
        // The lever that shuts it, sticking out between two louvres.
        let lever = Vec3::new(clear.x - 2.0, clear.y * 0.23, -0.6);
        b.board(
            "vent",
            GRILLE,
            lever + Vec3::new(-0.2, -0.9, -1.3),
            lever + Vec3::new(0.2, 0.9, 0.3),
            0.12,
        );
    }
    b.solid(
        Vec3::new(-half.x, -half.y, 0.1 - thick),
        Vec3::new(half.x, half.y, 0.5),
        GroundSurface::Metal,
    );
    b.finish()
}

/// A paper planet with a ring, hanging from the ceiling on a cord. The origin is at the ceiling, the
/// lamp hangs about 60 down.
pub fn ceiling_lamp(detail: Detail) -> Piece {
    let mut b = Build::new(detail, 0x0C31_1A3B);
    if !b.visuals() {
        return b.finish();
    }
    let rose = smooth(
        &[
            Vec2::new(0.0, -3.4),
            Vec2::new(1.0, -3.3),
            Vec2::new(1.6, -2.6),
            Vec2::new(4.6, -1.4),
            Vec2::new(5.6, -0.7),
            Vec2::new(5.8, 0.1),
        ],
        3,
    );
    b.turned("lamp_brass", BRASS, &rose, 32, Transform::IDENTITY);
    let cord = [Vec3::ZERO, Vec3::new(0.0, -26.0, 0.0)];
    b.wire("lamp_cord", CORD, &cord, 0.35, 8);
    let center = Vec3::new(0.0, -43.0, 0.0);
    // The globe is paper over wire hoops: a stack of shallow bulges.
    let radius = 17.0;
    let hoops = 13;
    let mut profile = Vec::new();
    for k in 0..=hoops * 4 {
        let angle = std::f32::consts::PI * (0.07 + 0.86 * k as f32 / (hoops * 4) as f32);
        let bulge = (k as f32 / 4.0 * std::f32::consts::PI).sin().abs();
        let r = radius * (0.982 + 0.022 * bulge);
        profile.push(Vec2::new(angle.sin() * r, -angle.cos() * r));
    }
    b.turned(
        "lamp_paper",
        PAPER,
        &profile,
        48,
        Transform::from_translation(center),
    );
    let cap = cylinder(3.9, 0.8, 0.2, 24);
    b.mesh(
        "lamp_brass",
        BRASS,
        &cap,
        Transform::from_translation(center + Vec3::Y * 15.8),
    );
    let socket = cylinder(1.7, 5.0, 0.3, 20);
    b.mesh(
        "lamp_cord",
        CORD,
        &socket,
        Transform::from_translation(center + Vec3::Y * 16.4),
    );
    // The ring around the planet, a flat band held by four rods.
    let tilt = Quat::from_rotation_z(0.42) * Quat::from_rotation_x(0.2);
    b.within(
        Transform::from_translation(center).with_rotation(tilt),
        |b| {
            let mut band = torus(26.0, 2.6, 10, 72);
            for (p, n) in band.positions.iter_mut().zip(&mut band.normals) {
                p.y *= 0.16;
                *n = Vec3::new(n.x * 0.16, n.y, n.z * 0.16).normalize_or(Vec3::Y);
            }
            b.mesh("lamp_ring", RING, &band, Transform::IDENTITY);
            for k in 0..4 {
                let out =
                    Quat::from_rotation_y(0.6 + k as f32 * std::f32::consts::FRAC_PI_2) * Vec3::X;
                let rod = tube(&[out * 16.0, out * 24.2], &[0.18], 6, true);
                b.mesh("lamp_brass", BRASS, &rod, Transform::IDENTITY);
            }
        },
    );
    let bulb = ball(3.2, 16, 10);
    b.mesh(
        "lamp_paper",
        PAPER,
        &bulb,
        Transform::from_translation(center + Vec3::Y * 9.0),
    );
    b.finish()
}
