//! A messy room for cars that are driven by dice.

use super::*;
use std::f32::consts::TAU;

/// The same dice for everybody.
pub struct Dice(pub u32);

impl Dice {
    pub fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.roll()
    }
}

/// Half the inner size of the playground.
pub const HALF: f32 = 110.0;

/// As high as the bedroom: cars fly.
pub const CEILING: f32 = 250.0;

/// Books, blocks, ramps, table legs, a rug, and loose toys between four walls and under a ceiling.
pub fn build(app: &mut App, dice: &mut Dice) {
    let wide = 2.0 * HALF + 8.0;
    block(
        app,
        Vec3::new(wide, 4.0, wide),
        Transform::from_xyz(0.0, CEILING + 2.0, 0.0),
        GroundSurface::Hardwood,
    );
    for side in [-1.0, 1.0] {
        let wall = 4.0;
        let long = 2.0 * HALF + 2.0 * wall;
        let off = side * (HALF + wall / 2.0);
        for (size, at) in [
            (
                Vec3::new(wall, CEILING, long),
                Vec3::new(off, CEILING / 2.0, 0.0),
            ),
            (
                Vec3::new(long, CEILING, wall),
                Vec3::new(0.0, CEILING / 2.0, off),
            ),
        ] {
            block(
                app,
                size,
                Transform::from_translation(at),
                GroundSurface::Hardwood,
            );
        }
    }
    block(
        app,
        Vec3::new(80.0, 1.2, 60.0),
        Transform::from_xyz(-40.0, 0.6, 30.0),
        GroundSurface::Carpet,
    );
    let place = |dice: &mut Dice, app: &mut App, size: Vec3, tilt: f32, ground| {
        let turn = Quat::from_rotation_y(dice.between(0.0, TAU)) * Quat::from_rotation_x(tilt);
        let at = Vec3::new(
            dice.between(-HALF + 8.0, HALF - 8.0),
            if tilt == 0.0 {
                size.y / 2.0
            } else {
                size.z / 2.0 * tilt.sin() - size.y * 0.5
            },
            dice.between(-HALF + 8.0, HALF - 8.0),
        );
        block(
            app,
            size,
            Transform::from_translation(at).with_rotation(turn),
            ground,
        );
    };
    for _ in 0..26 {
        let size = Vec3::new(
            dice.between(8.0, 22.0),
            dice.between(0.3, 4.5),
            dice.between(8.0, 26.0),
        );
        place(dice, app, size, 0.0, GroundSurface::Paper);
    }
    for _ in 0..8 {
        let size = Vec3::new(dice.between(10.0, 18.0), 0.8, dice.between(22.0, 34.0));
        let tilt = dice.between(0.2, 0.5);
        place(dice, app, size, tilt, GroundSurface::Cardboard);
    }
    for _ in 0..14 {
        let width = dice.between(2.5, 6.0);
        place(
            dice,
            app,
            Vec3::new(width, 45.0, width),
            0.0,
            GroundSurface::Hardwood,
        );
    }
    for id in 0..60u16 {
        let at = Vec3::new(
            dice.between(-100.0, 100.0),
            dice.between(6.0, 14.0),
            dice.between(-100.0, 100.0),
        );
        let turn = Quat::from_rotation_y(dice.between(0.0, TAU));
        let (kind, shape, mass) = match id % 3 {
            0 => (PropKind::Marble, Collider::sphere(0.8), 6.0),
            1 => (
                PropKind::Pencil,
                Collider::capsule_endpoints(0.35, Vec3::X * -8.0, Vec3::X * 8.0),
                5.0,
            ),
            _ => (PropKind::LetterBlock, Collider::cuboid(3.0, 3.0, 3.0), 18.0),
        };
        prop(
            app,
            id,
            kind,
            shape,
            mass,
            Transform::from_translation(at).with_rotation(turn),
        );
    }
}

/// What a driver does who does not look where he goes.
pub fn random_input(dice: &mut Dice) -> DriveInput {
    DriveInput {
        throttle: if dice.roll() < 0.8 {
            dice.between(0.5, 1.0)
        } else {
            -1.0
        },
        steer: if dice.roll() < 0.4 {
            0.0
        } else {
            dice.between(-1.0, 1.0)
        },
        strafe: dice.between(-1.0, 1.0),
        handbrake: dice.roll() < 0.12,
        boost: dice.roll() < 0.3,
        action: dice.roll() < 0.2,
        jump: dice.roll() < 0.2,
        pitch: if dice.roll() < 0.3 {
            dice.between(-1.0, 1.0)
        } else {
            0.0
        },
        flip: dice.roll() < 0.1,
        ..default()
    }
}
