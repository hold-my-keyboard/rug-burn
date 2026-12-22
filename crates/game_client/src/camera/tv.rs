//! A camera team for films of a match: it stands beside the way of the own car, follows the car with a
//! long lens and moves on when the car is gone. Developer builds only: `GAME_TV=1`; another number finds
//! other places.

use super::math::ease;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;
use render_rt::prelude::*;
use render_rt::upscale::Upscaler;

/// The middle of a car lies about this far over its origin.
const MIDDLE: f32 = 0.7;
/// Seconds a shot lasts at most and at least.
const LONGEST: f32 = 5.0;
const SHORTEST: f32 = 0.9;
/// The team moves on when the car is further away, or has been hidden for so many seconds.
const FAR: f32 = 62.0;
const HIDDEN: f32 = 0.3;
/// The car has jumped somewhere else when it is further from where the lens pointed.
const JUMPED: f32 = 22.0;
/// Height of the picture where the car is. A car is about 5 long and 2 high.
const FRAME: f32 = 5.6;
const WIDEST: f32 = 58.0;
const LONGEST_LENS: f32 = 9.0;
/// Rates per second: how the operator follows, and how fast the zoom turns.
const FOLLOW: f32 = 9.0;
const ZOOM: f32 = 3.0;
/// Air around the lens, and places looked at before the team gives up for this frame.
const ROOM: f32 = 0.8;
const TRIES: u64 = 48;

#[derive(Resource, Clone, Copy, Debug)]
pub(super) struct Tv {
    seed: u64,
    shots: u64,
    /// `None` until a place is found; the camera of the player goes on until then.
    place: Option<Vec3>,
    age: f32,
    hidden: f32,
    aim: Vec3,
    fov: f32,
}

impl Tv {
    pub(super) fn from_env() -> Option<Self> {
        let seed = std::env::var("GAME_TV").ok()?.trim().parse().ok()?;
        Some(Self {
            seed,
            shots: 0,
            place: None,
            age: 0.0,
            hidden: 0.0,
            aim: Vec3::ZERO,
            fov: 1.0,
        })
    }

    /// A place beside the way of the car with free sight to where it is and where it will be. Low and
    /// near ones look best.
    fn find(&self, space: &SpatialQuery, car: Vec3, velocity: Vec3, ahead: Vec3) -> Option<Vec3> {
        let speed = velocity.length();
        let way = if speed > 4.0 { velocity } else { ahead }
            .with_y(0.0)
            .normalize_or(Vec3::X);
        let side = way.cross(Vec3::Y);
        let soon = car + velocity * 0.9;
        let ball = Collider::sphere(ROOM);
        let mut best: Option<(f32, Vec3)> = None;
        for index in 0..TRIES {
            let dice = |salt: u64, from: f32, to: f32| {
                from + (to - from) * chance(self.seed ^ (self.shots << 16), index * 8 + salt)
            };
            let across = dice(0, 3.2, 13.0) * if dice(1, 0.0, 1.0) < 0.5 { 1.0 } else { -1.0 };
            let along = speed * dice(2, 0.5, 1.5) + dice(3, 3.0, 9.0);
            let height = dice(4, 0.2, 5.0);
            let place = car + way * along + side * across + Vec3::Y * height;
            let cost = height + across.abs() * 0.15 + dice(5, 0.0, 1.5);
            if best.is_some_and(|(least, _)| least <= cost) {
                continue;
            }
            let free = space
                .shape_intersections(&ball, place, Quat::IDENTITY, &sight_filter())
                .is_empty();
            if free && sees(space, place, car) && sees(space, place, soon) {
                best = Some((cost, place));
            }
        }
        best.map(|(_, place)| place)
    }
}

/// Nothing solid is between the lens and the car, up to its bumper.
fn sees(space: &SpatialQuery, eye: Vec3, car: Vec3) -> bool {
    let way = car - eye;
    let length = way.length() - 1.4;
    match Dir3::new(way) {
        Ok(along) if length > 0.0 => space
            .cast_ray(eye, along, length, true, &sight_filter())
            .is_none(),
        _ => true,
    }
}

/// From 0 to 1, the same for the same numbers.
fn chance(seed: u64, index: u64) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
        ^ index.wrapping_add(1).wrapping_mul(0xD1B5_4A32_D192_ED03);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u32 << 24) as f32
}

/// The field of view, in radians, that shows the car large enough from this distance.
fn lens_for(distance: f32) -> f32 {
    (2.0 * (FRAME / (2.0 * distance.max(0.5))).atan())
        .clamp(LONGEST_LENS.to_radians(), WIDEST.to_radians())
}

pub(super) fn film(
    time: Res<Time>,
    space: SpatialQuery,
    mut tv: ResMut<Tv>,
    car: Query<(&Transform, &LinearVelocity), (With<LocalVehicle>, Without<GameCamera>)>,
    mut camera: Query<
        (
            &mut Transform,
            &mut Projection,
            &mut LensFocus,
            Option<&mut Upscaler>,
        ),
        With<GameCamera>,
    >,
) {
    let (Ok((car, velocity)), Ok((mut eye, mut lens, mut focus, upscaler))) =
        (car.single(), camera.single_mut())
    else {
        return;
    };
    let dt = time.delta_secs();
    let middle = car.translation + Vec3::Y * MIDDLE;
    tv.age += dt;
    let seen = tv.place.is_some_and(|place| sees(&space, place, middle));
    tv.hidden = if seen { 0.0 } else { tv.hidden + dt };
    let over = tv.place.is_none_or(|place| {
        place.distance(middle) > FAR
            || tv.aim.distance(middle) > JUMPED
            || (tv.age > SHORTEST && tv.hidden > HIDDEN)
            || tv.age > LONGEST
    });
    if over {
        tv.shots += 1;
        if let Some(place) = tv.find(&space, middle, velocity.0, car.forward().as_vec3()) {
            tv.place = Some(place);
            tv.age = 0.0;
            tv.hidden = 0.0;
            tv.aim = middle;
            tv.fov = lens_for(place.distance(middle));
            if let Some(mut upscaler) = upscaler {
                upscaler.reset = true;
            }
        } else if tv.aim.distance(middle) > JUMPED {
            tv.place = None;
        }
    }
    let Some(place) = tv.place else {
        tv.aim = middle;
        return;
    };
    // An operator who lags behind by a constant time, and knows it.
    let target = middle + velocity.0 / FOLLOW;
    let follow = ease(FOLLOW, dt);
    tv.aim = tv.aim.lerp(target, follow);
    let zoom = ease(ZOOM, dt);
    tv.fov += (lens_for(place.distance(middle)) - tv.fov) * zoom;
    *eye = Transform::from_translation(place).looking_at(tv.aim, Vec3::Y);
    if let Projection::Perspective(lens) = &mut *lens {
        lens.fov = tv.fov;
    }
    let distance = place.distance(middle);
    focus.distance = distance;
    focus.range = 2.5 + distance * 0.12;
    focus.strength = 0.45;
    focus.tilt = 0.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_differ_and_stay_in_range() {
        let numbers: Vec<f32> = (0..200).map(|index| chance(7, index)).collect();
        assert!(numbers.iter().all(|n| (0.0..1.0).contains(n)));
        let mean = numbers.iter().sum::<f32>() / 200.0;
        assert!((mean - 0.5).abs() < 0.1, "{mean}");
        assert!(numbers[0] != numbers[1] && chance(7, 3) != chance(8, 3));
    }

    #[test]
    fn far_cars_get_a_longer_lens() {
        assert!(lens_for(40.0) < lens_for(10.0));
        assert!(lens_for(0.1) <= WIDEST.to_radians());
        assert!(lens_for(500.0) >= LONGEST_LENS.to_radians());
    }
}
