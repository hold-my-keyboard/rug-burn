//! The camera of this frame, for marks that belong to a place in the world.

use crate::camera::Aim;
use crate::ui::ViewMetrics;
use bevy::prelude::*;
use render_rt::prelude::GameCamera;

/// Closer to the plane of the lens than this counts as behind it.
const NEAREST: f32 = 0.05;

#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Eye {
    clip_from_world: Mat4,
    pub position: Vec3,
    /// Horizontal directions of the picture: into it and to the right.
    ahead: Vec2,
    right: Vec2,
    /// Window in design pixels.
    pub size: Vec2,
    /// Design pixels per radian in the middle of the picture.
    pub focal: f32,
    /// Where the crosshair is.
    sight: Vec2,
}

impl Eye {
    fn new(transform: &GlobalTransform, projection: &Projection, size: Vec2) -> Self {
        let clip_from_view = projection.get_clip_from_view();
        let forward = transform.forward();
        // Looking straight down, the top of the picture is ahead.
        let ahead = (forward.xz() + transform.up().xz() * 1e-3).normalize_or(Vec2::NEG_Y);
        Self {
            clip_from_world: clip_from_view * transform.to_matrix().inverse(),
            position: transform.translation(),
            ahead,
            right: Vec2::new(-ahead.y, ahead.x),
            size,
            focal: clip_from_view.y_axis.y * size.y / 2.0,
            sight: size / 2.0,
        }
    }

    /// With the crosshair at a place in the picture, given as [`Aim::sight`].
    fn aiming(self, sight: Vec2) -> Self {
        Self {
            sight: self.center() + Vec2::new(sight.x, -sight.y) * self.focal,
            ..self
        }
    }

    /// A camera of 60 degrees in a full HD window, for tests.
    #[cfg(test)]
    pub fn looking(from: Vec3, along: Vec3) -> Self {
        let place = Transform::from_translation(from).looking_to(along, Vec3::Y);
        let lens = PerspectiveProjection {
            fov: 60f32.to_radians(),
            aspect_ratio: 16.0 / 9.0,
            ..default()
        };
        let lens = Projection::Perspective(lens);
        Self::new(&place.into(), &lens, Vec2::new(1920.0, 1080.0))
    }

    pub fn center(&self) -> Vec2 {
        self.size / 2.0
    }

    /// Where the crosshair is, in design pixels: above the middle, so that there is room for the
    /// car and the road below it. The middle while nobody aims.
    pub fn sight(&self) -> Vec2 {
        self.sight
    }

    /// Where a point of the world is on the screen, in design pixels. `None` behind the camera.
    pub fn project(&self, point: Vec3) -> Option<Vec2> {
        let clip = self.clip_from_world * point.extend(1.0);
        if clip.w <= NEAREST {
            return None;
        }
        let place = clip.xy() / clip.w;
        Some(Vec2::new(place.x + 1.0, 1.0 - place.y) * self.size / 2.0)
    }

    /// The same, but only for points inside the picture, `margin` pixels from its edge.
    pub fn visible(&self, point: Vec3, margin: f32) -> Option<Vec2> {
        let inside = Rect::from_corners(Vec2::ZERO, self.size).inflate(-margin);
        self.project(point).filter(|p| inside.contains(*p))
    }

    /// Direction to a point as seen from above, in degrees: 0 is ahead, 90 to the right.
    pub fn bearing(&self, from: Vec3, to: Vec3) -> f32 {
        let toward = (to - from).xz();
        self.turn(toward)
    }

    /// Horizontal direction (X and Z) into the picture.
    pub fn ahead(&self) -> Vec2 {
        self.ahead
    }

    /// Turns a horizontal vector (X and Z) so that ahead is up and Y points down, as on a map that
    /// turns with the camera.
    pub fn flat(&self, along: Vec2) -> Vec2 {
        Vec2::new(along.dot(self.right), -along.dot(self.ahead))
    }

    /// Half of the horizontal angle of view, in degrees.
    pub fn half_view(&self) -> f32 {
        (self.size.x / 2.0).atan2(self.focal).to_degrees()
    }

    /// The same for a direction in the world (X and Z).
    pub fn turn(&self, toward: Vec2) -> f32 {
        toward
            .dot(self.right)
            .atan2(toward.dot(self.ahead))
            .to_degrees()
    }
}

/// A direction on the screen for an angle in degrees, 0 up and clockwise.
pub fn compass(degrees: f32) -> Vec2 {
    let angle = degrees.to_radians();
    Vec2::new(angle.sin(), -angle.cos())
}

pub fn open(
    cameras: Query<(&GlobalTransform, &Projection), With<GameCamera>>,
    metrics: Res<ViewMetrics>,
    aim: Res<Aim>,
    mut eye: ResMut<Eye>,
) {
    if let Some((transform, projection)) = cameras.iter().next() {
        let now = Eye::new(transform, projection, metrics.size.max(Vec2::ONE));
        *eye = if aim.active {
            now.aiming(aim.sight)
        } else {
            now
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn eye() -> Eye {
        Eye::looking(Vec3::new(0.0, 10.0, 0.0), Vec3::X)
    }

    #[test]
    fn points_land_where_the_camera_shows_them() {
        let eye = eye();
        let middle = eye.project(Vec3::new(50.0, 10.0, 0.0)).unwrap();
        assert!(middle.distance(Vec2::new(960.0, 540.0)) < 0.01, "{middle}");
        // Looking along +X, +Z is to the right.
        assert!(eye.project(Vec3::new(50.0, 12.0, 5.0)).unwrap().x > 960.0);
        assert!(eye.project(Vec3::new(50.0, 12.0, 5.0)).unwrap().y < 540.0);
        assert!(eye.project(Vec3::new(-5.0, 10.0, 0.0)).is_none());
        // One degree off the middle.
        let off = eye.project(Vec3::new(
            100.0,
            10.0 + 100.0 * 1f32.to_radians().tan(),
            0.0,
        ));
        assert!((540.0 - off.unwrap().y - eye.focal * 1f32.to_radians()).abs() < 0.1);
    }

    #[test]
    fn the_crosshair_is_where_the_aim_line_meets_the_picture() {
        // The lens looks further down than the driver aims, and a little to the left.
        let (at, dip) = (Vec3::Y * 10.0, 0.12f32);
        let lens = Transform::from_translation(at).looking_to(Vec3::new(1.0, -dip, -0.05), Vec3::Y);
        let aimed = lens.rotation.inverse() * Vec3::X;
        let sight = aimed.xy() / -aimed.z;
        let eye = Eye::looking(at, lens.forward().into()).aiming(sight);
        let there = eye.project(at + Vec3::X * 80.0).unwrap();
        assert!(there.distance(eye.sight()) < 0.1, "{there}");
        let off = eye.sight() - eye.center();
        assert!(off.x > 20.0 && off.y < -100.0, "{off}");
    }

    #[test]
    fn bearings_run_clockwise_from_ahead() {
        let eye = eye();
        let bearing = |x: f32, z: f32| eye.bearing(Vec3::ZERO, Vec3::new(x, 0.0, z));
        assert!(bearing(1.0, 0.0).abs() < 0.1);
        assert!((bearing(0.0, 1.0) - 90.0).abs() < 0.1);
        assert!((bearing(0.0, -1.0) + 90.0).abs() < 0.1);
        assert!((bearing(-1.0, 0.0).abs() - 180.0).abs() < 0.1);
        assert!(compass(90.0).distance(Vec2::X) < 1e-6);
    }
}
