//! A long box to drive through.

use super::{INK, flat, fluted_board};
use crate::mesh::{MeshData, rounded_box};
use crate::piece::{Detail, Piece, Solid, SolidShape};
use crate::surface::{Surface, SurfaceKind};
use crate::toys::geom::carve::stamped;
use crate::toys::geom::poly::{circle, rounded_rect, star};
use crate::toys::geom::shapes::extrude;
use crate::toys::geom::{Face, Rng, Shape2, text};
use bevy::prelude::*;
use core_sim::surface::GroundSurface;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Inside width, height and length of a tunnel made from a long box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TunnelSpec {
    pub width: f32,
    pub height: f32,
    pub length: f32,
    pub thickness: f32,
}

impl Default for TunnelSpec {
    fn default() -> Self {
        Self {
            width: 13.0,
            height: 11.0,
            length: 116.0,
            thickness: 0.7,
        }
    }
}

/// How far the flaps in front of the entrances reach out.
pub const TUNNEL_RAMP: f32 = 6.5;

/// A long box without ends, lying along `Z` on the origin. The lower flaps are ramps into it, the others stand
/// open. Stars cut into the lid and round windows let light in.
pub fn cardboard_tunnel(spec: &TunnelSpec, seed: u32, detail: Detail) -> Piece {
    let mut piece = Piece::default();
    let ground = GroundSurface::Cardboard;
    let TunnelSpec {
        width,
        height,
        length,
        thickness: t,
    } = *spec;
    let (outer, tall) = (width + 2.0 * t, height + 2.0 * t);
    let half = length / 2.0;
    let wall = |y: f32, half: Vec3| (Vec3::new(0.0, y, 0.0), half);
    for (center, half) in [
        wall(t / 2.0, Vec3::new(outer / 2.0, t / 2.0, half)),
        wall(tall - t / 2.0, Vec3::new(outer / 2.0, t / 2.0, half)),
    ] {
        piece.add_box(center, half, ground);
    }
    for side in [-1.0, 1.0] {
        piece.add_box(
            Vec3::new(side * (outer - t) / 2.0, tall / 2.0, 0.0),
            Vec3::new(t / 2.0, tall / 2.0, half),
            ground,
        );
    }
    let mut rng = Rng::new(seed ^ 0x7033);
    // Flaps: how far each stands away from the axis of the tunnel.
    let mut flaps: Vec<(Transform, f32, f32)> = Vec::new();
    for end in [1.0, -1.0] {
        let turn = Quat::from_rotation_y(if end > 0.0 { 0.0 } else { PI });
        let about = |hinge: Vec3, tilt: Quat| {
            Transform::from_translation(turn * hinge).with_rotation(turn * tilt)
        };
        // Ramp: the upper side runs from the floor of the tunnel down to the ground.
        let drop = (t / TUNNEL_RAMP).asin();
        let ramp = [
            Vec3::new(-outer / 2.0, t, half),
            Vec3::new(outer / 2.0, t, half),
            Vec3::new(-outer / 2.0, 0.0, half),
            Vec3::new(outer / 2.0, 0.0, half),
            Vec3::new(-outer / 2.0, 0.0, half + TUNNEL_RAMP),
            Vec3::new(outer / 2.0, 0.0, half + TUNNEL_RAMP),
        ];
        piece.solids.push(Solid {
            shape: SolidShape::Hull {
                points: ramp.to_vec(),
            },
            transform: Transform::from_rotation(turn),
            ground,
        });
        // Boards are drawn upwards from their hinge, facing out of the box (`+Z` is outside).
        let lower = Quat::from_rotation_x(PI - (FRAC_PI_2 - drop));
        flaps.push((
            about(Vec3::new(0.0, 0.0, half), lower),
            outer,
            TUNNEL_RAMP + 0.02,
        ));
        let open = rng.range(0.5, 0.9);
        // Nearly level: upright it stands in the way of whoever drives over the lid's end, and one
        // drove through it.
        let upper = Quat::from_rotation_x(open * 0.3 + 1.15);
        flaps.push((
            about(Vec3::new(0.0, tall - 0.02, half - t), upper),
            outer,
            6.0,
        ));
        for side in [-1.0, 1.0] {
            let swing = rng.range(0.25, 0.7);
            let hinge = Vec3::new(side * (outer / 2.0 - 0.02), tall / 2.0, half - 0.02);
            // Upright, its hinge along the wall, turned away from the entrance.
            let place = about(
                hinge,
                Quat::from_rotation_y(side * swing) * Quat::from_rotation_z(-side * FRAC_PI_2),
            );
            flaps.push((place, tall - 1.4, 6.2));
            piece.solids.push(Solid {
                shape: SolidShape::Box {
                    half: Vec3::new(tall / 2.0 - 0.7, 3.1, 0.12),
                },
                transform: place * Transform::from_xyz(0.0, 3.1, 0.1),
                ground,
            });
        }
    }
    if !detail.visuals() {
        return piece;
    }

    let mut card = MeshData::default();
    // Holes: stars in the lid, portholes in the walls.
    let mut stars = Vec::new();
    let count = (length / 17.0) as i32;
    for i in 0..count {
        let y = (i as f32 - (count - 1) as f32 / 2.0) * (length - 16.0) / count as f32;
        let (r, spin) = (rng.range(1.0, 1.9), rng.range(0.0, TAU));
        let at = Vec2::new(rng.range(-0.25, 0.25) * width, y + rng.range(-3.0, 3.0));
        // Away from the tape along the middle.
        let at = Vec2::new(at.x + 3.4 * at.x.signum(), at.y);
        stars.push(
            star(5, r, r * 0.45)
                .into_iter()
                .map(|p| Vec2::from_angle(spin).rotate(p) + at)
                .collect::<Vec<_>>(),
        );
    }
    let windows = |rng: &mut Rng| -> Vec<Vec<Vec2>> {
        let count = (length / 26.0) as i32;
        (0..count)
            .map(|i| {
                let y = (i as f32 - (count - 1) as f32 / 2.0) * (length - 10.0) / count as f32;
                circle(Vec2::new(rng.range(-0.8, 1.2), y), rng.range(1.3, 1.9), 28)
            })
            .collect()
    };
    let floor = fluted_board(Vec2::new(outer, length), t, &[]);
    card.append(&floor, flat());
    let lid = fluted_board(Vec2::new(outer, length), t, &stars);
    card.append(&lid, Transform::from_xyz(0.0, tall - t, 0.0) * flat());
    for side in [-1.0, 1.0] {
        // Between floor and lid, a hair longer than the gap so that nothing shows through.
        let size = Vec2::new(height + 0.02, length);
        let holes = windows(&mut rng);
        let board = fluted_board(size, t, &holes);
        let stand = Quat::from_rotation_z(-side * FRAC_PI_2);
        let at = Vec3::new(side * width / 2.0, tall / 2.0, 0.0);
        card.append(
            &board,
            Transform::from_translation(at).with_rotation(stand) * flat(),
        );
    }
    piece.add_part("box", card, SurfaceKind::Cardboard, Transform::IDENTITY);
    let mut boards = MeshData::default();
    for (place, across, reach) in flaps {
        // Creased along the hinge, so it starts a little further out.
        let thin = 0.24;
        let mut board = extrude(
            &rounded_rect(
                Vec2::new(-across / 2.0 + 0.1, 0.0),
                Vec2::new(across / 2.0 - 0.1, reach),
                0.25,
                2,
            ),
            &[],
            0.0,
            thin,
            0.05,
            0.05,
            1,
        );
        for uv in &mut board.uvs {
            *uv = Vec2::new(uv.y, uv.x);
        }
        boards.append(&board, place);
    }
    piece.add_part("flaps", boards, SurfaceKind::Cardboard, Transform::IDENTITY);

    // Brown tape over the seam of the lid, its ends folded down.
    let tape = Surface::tinted(SurfaceKind::ColorPlastic, [176, 128, 76]);
    let strip = rounded_box(Vec3::new(2.4, 0.03, half - 1.0), 0.02, 1);
    piece.add_part(
        "tape",
        strip,
        tape,
        Transform::from_xyz(0.0, tall + 0.01, 0.0),
    );
    piece.add_part(
        "ink",
        tunnel_print(spec, tall, outer),
        INK,
        Transform::IDENTITY,
    );
    piece
}

/// Printed signs on both long sides.
fn tunnel_print(spec: &TunnelSpec, tall: f32, outer: f32) -> MeshData {
    let mut ink = MeshData::default();
    let v = Vec2::new;
    let arrow = |x: f32| {
        Shape2::solid(
            [
                v(-0.45, -1.7),
                v(0.45, -1.7),
                v(0.45, 0.3),
                v(1.2, 0.3),
                v(0.0, 1.8),
                v(-1.2, 0.3),
                v(-0.45, 0.3),
            ]
            .map(|p| p + v(x, 0.0))
            .to_vec(),
        )
    };
    let bar = Shape2::solid(rounded_rect(v(-2.4, -2.4), v(2.4, -2.05), 0.05, 1));
    let up = [arrow(-1.4), arrow(1.4), bar];
    let shift = |shapes: &[Shape2], x: f32, y: f32| -> Vec<Shape2> {
        shapes.iter().map(|s| s.map(|p| p + v(x, y))).collect()
    };
    for side in [-1.0, 1.0] {
        let place = Transform::from_xyz(side * outer / 2.0, tall / 2.0, 0.0)
            .with_rotation(Quat::from_rotation_y(side * FRAC_PI_2));
        let end = spec.length / 2.0;
        let mut shapes = shift(&up, -end + 9.0, 0.0);
        shapes.extend(shift(&up, end - 9.0, 0.0));
        let words = text("TOYS", Face::Sans, 4.4);
        shapes.extend(shift(&words, 0.0, 1.0));
        let small = text("THIS WAY UP", Face::Sans, 1.3);
        shapes.extend(shift(&small, 0.0, -2.6));
        // Keep clear of the windows: signs sit between them.
        ink.append(&stamped(&shapes, -0.03, 0.025), place);
    }
    ink
}
