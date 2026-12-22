//! Close pictures of the own car in a running match, to judge models, paint and light. Developer builds
//! only: `GAME_ORBIT="yaw,height,distance,fov"`, the yaw in degrees around the car, 0 is behind it. A fifth
//! number turns the camera around the car, in degrees per second.

use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// The middle of a car lies about this far over its origin.
const MIDDLE: f32 = 0.6;

#[derive(Resource, Clone, Copy, Debug)]
pub(super) struct Orbit {
    yaw: f32,
    height: f32,
    distance: f32,
    fov: f32,
    /// Radians per second.
    turn: f32,
}

impl Orbit {
    pub(super) fn from_env() -> Option<Self> {
        let text = std::env::var("GAME_ORBIT").ok()?;
        let orbit = Self::parse(&text);
        if orbit.is_none() {
            warn!(
                "GAME_ORBIT wants \"yaw,height,distance,fov\" or \"yaw,height,distance,fov,turn\", not {text:?}"
            );
        }
        orbit
    }

    fn parse(text: &str) -> Option<Self> {
        let numbers: Vec<f32> = text
            .split(',')
            .map(|number| number.trim().parse().ok().filter(|n: &f32| n.is_finite()))
            .collect::<Option<_>>()?;
        let (yaw, height, distance, fov, turn) = match numbers[..] {
            [yaw, height, distance, fov] => (yaw, height, distance, fov, 0.0),
            [yaw, height, distance, fov, turn] => (yaw, height, distance, fov, turn),
            _ => return None,
        };
        Some(Self {
            yaw: yaw.to_radians(),
            height,
            distance: distance.max(0.5),
            fov: fov.clamp(5.0, 120.0).to_radians(),
            turn: turn.to_radians(),
        })
    }
}

pub(super) fn orbit(
    orbit: Res<Orbit>,
    time: Res<Time>,
    car: Query<&Transform, (With<LocalVehicle>, Without<GameCamera>)>,
    mut camera: Query<(&mut Transform, &mut Projection, &mut LensFocus), With<GameCamera>>,
) {
    let (Ok(car), Ok((mut eye, mut lens, mut focus))) = (car.single(), camera.single_mut()) else {
        return;
    };
    let behind = car.back().with_y(0.0).normalize_or(Vec3::Z);
    let middle = car.translation + Vec3::Y * MIDDLE;
    let yaw = orbit.yaw + orbit.turn * time.elapsed_secs_wrapped();
    let away = Quat::from_rotation_y(yaw) * behind * orbit.distance;
    *eye = Transform::from_translation(middle + away + Vec3::Y * orbit.height)
        .looking_at(middle, Vec3::Y);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = orbit.fov;
    }
    focus.distance = eye.translation.distance(middle);
    focus.range = 2.4;
    focus.strength = 0.35;
}

#[cfg(test)]
mod tests {
    use super::Orbit;

    #[test]
    fn four_or_five_numbers_and_nothing_else() {
        let orbit = Orbit::parse("90, 2.5,9 ,30").expect("four numbers");
        assert!((orbit.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert!((orbit.distance - 9.0).abs() < 1e-6);
        assert_eq!(orbit.turn, 0.0);
        let turning = Orbit::parse("0,2,9,30,180").expect("five numbers");
        assert!((turning.turn - std::f32::consts::PI).abs() < 1e-6);
        for wrong in ["", "1,2,3", "1,2,3,4,5,6", "a,b,c,d", "1,2,3,NaN"] {
            assert!(Orbit::parse(wrong).is_none(), "{wrong:?}");
        }
    }
}
