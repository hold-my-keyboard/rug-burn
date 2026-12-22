//! The focus of the macro lens: where the sharp plane lies and what must stay readable.

use crate::camera::LensFocus;
use bevy::prelude::*;

/// Full blur radius (point infinitely far away, strength 1) as a share of the picture height.
/// This is what a 35 mm macro lens at f/8 gives, focused at 15 cm.
const FULL_BLUR: f32 = 0.028;
/// Share of the floor's blur that one radian of lens tilt takes away, and the most it can take.
const TILT_GAIN: f32 = 2.5;
const MOST_TILT: f32 = 0.9;
/// The tilt helps what is this close to the height of the subject (world units); the blur of
/// things further above or below grows to that of an untilted lens at the second height.
const FLOOR_HEIGHTS: (f32, f32) = (5.0, 45.0);
/// Blur allowed inside a [`KeepSharp`] sphere, as a share of the picture height.
const SPOT_BLUR: f32 = 0.0009;
/// The sphere is this many times bigger than the thing itself: what a car carries on its roof or
/// pulls behind it stays as sharp as the car. The trailer of the Longhaul ends 1.5 of its radii
/// behind the middle of the truck.
const REACH: f32 = 1.7;
/// Most spheres the shader looks at.
pub(crate) const MAX_SPOTS: usize = 16;

/// The lens must not blur this entity away: inside a soft sphere around it, blur is held down so
/// far that shape, colour and markings stay readable, for the thing itself and for what it pulls
/// or carries. For the cars in a match; the renderer uses the nearest sixteen.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct KeepSharp {
    /// Half the length of the thing in world units, without a trailer.
    pub radius: f32,
}

/// The lens as the shader wants it, see `blur_shares` in `shaders/focus.wesl`.
///
/// A plain lens follows the thin lens law: the blur grows with the distance from the sharp range
/// and levels off far away. Tilting the lens lays the sharp plane down along the floor, so the
/// floor and the cars on it keep only a share of that blur, while everything that stands up
/// melts away. A real tilted plane would cut through the wall somewhere and leave a sharp stripe
/// there; here the blur only ever grows with height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Optics {
    /// Height of a point above the subject: `d * dot(xyz, ray) + w` for a point at forward
    /// distance d on the view ray (right, up, 1).
    pub up: Vec4,
    /// Near and far end of the sharp range, full blur radius in pixels, blur that is allowed
    /// inside a [`KeepSharp`] sphere.
    pub range: Vec4,
    /// Share of the blur that is left on the floor, the two heights of [`FLOOR_HEIGHTS`].
    pub tilt: Vec4,
}

impl Optics {
    /// The lens of a camera at `eye` for a picture `height` pixels high.
    pub fn new(focus: &LensFocus, eye: &GlobalTransform, height: f32) -> Self {
        let fallback = LensFocus::default();
        let or = |value: f32, fallback: f32| if value.is_finite() { value } else { fallback };
        let distance = or(focus.distance, fallback.distance).max(0.1);
        let range = or(focus.range, fallback.range).max(0.0);
        let strength = or(focus.strength, 0.0).clamp(0.0, 1.5);
        let tilt = (or(focus.tilt, 0.0) * TILT_GAIN).clamp(0.0, MOST_TILT);
        let to_view = eye.affine().inverse();
        let up = forward_positive(to_view.transform_vector3(Vec3::Y)).normalize_or_zero();
        Self {
            up: up.extend(-distance * up.z),
            range: Vec4::new(
                (distance - range).max(0.0),
                distance + range,
                strength * FULL_BLUR * height,
                (SPOT_BLUR * height).max(0.8),
            ),
            tilt: Vec4::new(1.0 - tilt, FLOOR_HEIGHTS.0, FLOOR_HEIGHTS.1, 0.0),
        }
    }

    /// Signed blur radius in pixels of a point in view space (right, up, forward). The same maths
    /// as in the shader, for tests.
    #[cfg(test)]
    fn blur(&self, p: Vec3) -> f32 {
        let height = p.dot(self.up.truncate()) + self.up.w;
        let above = ((height.abs() - self.tilt.y) / (self.tilt.z - self.tilt.y)).clamp(0.0, 1.0);
        let above = above * above * (3.0 - 2.0 * above);
        let behind = (1.0 - self.range.y / p.z).max(0.0);
        let front = (self.range.x / p.z - 1.0).clamp(0.0, 1.0);
        (behind * self.tilt.x.lerp(1.0, above) - front) * self.range.z
    }
}

/// View space with the forward axis positive.
fn forward_positive(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, -v.z)
}

/// The nearest spheres in front of the camera, in the shader's view space, w = 1 / radius. Outside
/// the sphere the blur comes back until 1.75 radii (`outside_spots` in `shaders/focus.wesl`).
pub(crate) fn nearest_spots(eye: &GlobalTransform, spots: &[(Vec3, f32)]) -> Vec<Vec4> {
    let to_view = eye.affine().inverse();
    let mut found: Vec<Vec4> = spots
        .iter()
        .filter(|(_, radius)| *radius > 0.0)
        .map(|&(p, radius)| (forward_positive(to_view.transform_point3(p)), radius))
        .filter(|(p, radius)| p.is_finite() && p.z > -3.0 * radius)
        .map(|(p, radius)| p.extend(1.0 / (radius * REACH)))
        .collect();
    found.sort_by(|a, b| {
        a.truncate()
            .length_squared()
            .total_cmp(&b.truncate().length_squared())
    });
    found.truncate(MAX_SPOTS);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEIGHT: f32 = 1080.0;

    /// The chase camera behind a car on the floor, looking 14 degrees down.
    fn chase() -> (GlobalTransform, LensFocus) {
        let eye =
            Transform::from_xyz(0.0, 7.9, 17.2).looking_to(Vec3::new(0.0, -0.24, -1.0), Vec3::Y);
        // From the rear bumper to a good stretch of floor ahead of the car, as the rig sets it.
        let focus = LensFocus {
            distance: 43.0,
            range: 30.0,
            strength: 0.55,
            tilt: 0.3,
        };
        (GlobalTransform::from(eye), focus)
    }

    fn blur_at(eye: &GlobalTransform, focus: &LensFocus, p: Vec3) -> f32 {
        let view = forward_positive(eye.affine().inverse().transform_point3(p));
        Optics::new(focus, eye, HEIGHT).blur(view)
    }

    #[test]
    fn the_players_car_and_the_floor_around_it_are_sharp() {
        let (eye, focus) = chase();
        for p in [
            Vec3::new(0.0, 0.0, 3.5),
            Vec3::new(1.5, 3.0, -3.5),
            Vec3::new(-1.5, 3.0, 3.5),
            Vec3::new(4.0, 0.0, -6.0),
        ] {
            let blur = blur_at(&eye, &focus, p);
            assert!(blur.abs() < 0.6, "{p}: {blur}");
        }
    }

    #[test]
    fn floor_in_shooting_range_stays_readable_and_the_room_behind_is_soft() {
        let (eye, focus) = chase();
        let near_floor = blur_at(&eye, &focus, Vec3::new(0.0, 0.0, -60.0));
        let far_floor = blur_at(&eye, &focus, Vec3::new(0.0, 0.0, -250.0));
        let wall = blur_at(&eye, &focus, Vec3::new(0.0, 80.0, -250.0));
        assert!((0.0..1.0).contains(&near_floor), "{near_floor}");
        assert!(far_floor > near_floor && far_floor < 4.0, "{far_floor}");
        assert!(wall > 11.0, "{wall}");
    }

    #[test]
    fn a_far_wall_only_gets_softer_with_height() {
        let (eye, focus) = chase();
        let mut last = 0.0;
        for height in 0..120 {
            let blur = blur_at(&eye, &focus, Vec3::new(0.0, height as f32, -250.0));
            assert!(blur > last - 0.05, "height {height}: {blur} after {last}");
            last = blur;
        }
    }

    #[test]
    fn things_right_in_front_of_the_lens_are_foreground() {
        let (eye, focus) = chase();
        let blur = blur_at(&eye, &focus, Vec3::new(0.5, 8.0, 14.0));
        assert!(blur < -3.0, "{blur}");
    }

    #[test]
    fn without_strength_there_is_no_blur() {
        let (eye, mut focus) = chase();
        focus.strength = 0.0;
        assert_eq!(blur_at(&eye, &focus, Vec3::new(0.0, 100.0, -300.0)), 0.0);
    }

    #[test]
    fn any_direction_and_any_distance_give_usable_numbers() {
        let (_, mut focus) = chase();
        for direction in [Vec3::NEG_Y, Vec3::Y, Vec3::X, Vec3::new(0.0, 0.2, -1.0)] {
            for distance in [18.0, 0.0, -5.0, f32::NAN, f32::INFINITY] {
                focus.distance = distance;
                let up = if direction.y.abs() > 0.9 {
                    Vec3::X
                } else {
                    Vec3::Y
                };
                let eye = Transform::IDENTITY.looking_to(direction, up).into();
                let optics = Optics::new(&focus, &eye, HEIGHT);
                assert!(optics.up.is_finite() && optics.range.is_finite());
                let blur = optics.blur(Vec3::new(3.0, 2.0, 40.0));
                assert!(blur.abs() <= optics.range.z, "{blur}");
            }
        }
    }

    #[test]
    fn only_the_nearest_spots_count() {
        let eye = GlobalTransform::IDENTITY;
        let spots: Vec<(Vec3, f32)> = (0..40)
            .rev()
            .map(|i| (Vec3::new(0.0, 0.0, -10.0 * i as f32), 4.0))
            .chain([(Vec3::new(0.0, 0.0, 90.0), 4.0)])
            .collect();
        let found = nearest_spots(&eye, &spots);
        assert_eq!(found.len(), MAX_SPOTS);
        // 1 / (4 * 1.7)
        assert!((found[0] - Vec4::new(0.0, 0.0, 0.0, 0.147_058_8)).length() < 1.0e-6);
        assert_eq!(found[15].z, 150.0);
    }

    #[test]
    fn the_own_trailer_is_as_sharp_as_the_truck() {
        let (eye, _) = chase();
        // The Longhaul in the middle of the picture, 6.3 from its origin to a corner, and the tail
        // of its trailer 9.5 behind the origin and 3 up.
        let truck = nearest_spots(&eye, &[(Vec3::ZERO, 6.3)])[0];
        let tail = forward_positive(
            eye.affine()
                .inverse()
                .transform_point3(Vec3::new(1.4, 3.0, 9.5)),
        );
        let away = tail.distance(truck.truncate()) * truck.w;
        assert!(away < 1.0, "{away}");
    }
}
