//! Brass that the gatling throws out. A fixed set of little meshes that fly by formula, bounce and
//! lie on the floor for a moment.

use super::kit::Fx;
use asset_gen::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::units::GRAVITY;
use render_rt::prelude::*;
use std::f32::consts::TAU;

/// Casings that exist. A thirteenth gatling throws out what the first one did.
const POOL: usize = 144;
/// Nobody sees them from further away.
const SEEN: f32 = 70.0;
const RADIUS: f32 = 0.065;
const LENGTH: f32 = 0.34;
/// Seconds until a casing vanishes.
const LIFE: f32 = 3.2;
/// Speed kept in a bounce, upwards and along the floor.
const BOUNCE: f32 = 0.36;
const SLIDE: f32 = 0.55;

#[derive(Component)]
struct Casing;

struct Flight {
    entity: Entity,
    at: Vec3,
    velocity: Vec3,
    axis: Vec3,
    spin: f32,
    angle: f32,
    lies: Quat,
    floor: f32,
    age: f32,
}

#[derive(Resource)]
struct Casings {
    all: Vec<Flight>,
    next: usize,
}

/// A bottlenecked little cartridge, along y.
fn casing() -> MeshData {
    let (r, l) = (RADIUS, LENGTH / 2.0);
    lathe(
        &[
            Vec2::new(0.0, -l),
            Vec2::new(r * 0.92, -l),
            Vec2::new(r, -l * 0.94),
            Vec2::new(r * 0.86, -l * 0.84),
            Vec2::new(r * 0.98, -l * 0.74),
            Vec2::new(r * 0.95, l * 0.45),
            Vec2::new(r * 0.68, l * 0.66),
            Vec2::new(r * 0.66, l),
            Vec2::new(r * 0.52, l),
            Vec2::new(r * 0.50, l * 0.2),
            Vec2::new(0.0, l * 0.15),
        ],
        10,
    )
}

fn fill(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut surfaces: Surfaces) {
    let mesh = meshes.add(casing().mesh(SurfaceKind::Brass));
    let brass = surfaces.get(SurfaceKind::Brass);
    let all = (0..POOL)
        .map(|_| Flight {
            entity: commands
                .spawn((
                    Casing,
                    // Too small for rays: only the camera sees them.
                    Mesh3d(mesh.clone()),
                    MeshMaterial3d(brass.toy.clone()),
                    SurfaceOf(brass.surface),
                    Visibility::Hidden,
                ))
                .id(),
            at: Vec3::ZERO,
            velocity: Vec3::ZERO,
            axis: Vec3::X,
            spin: 0.0,
            angle: 0.0,
            lies: Quat::IDENTITY,
            floor: 0.0,
            age: LIFE,
        })
        .collect();
    commands.insert_resource(Casings { all, next: 0 });
}

/// Throws one out for every shot.
fn eject(
    mut cues: MessageReader<FxCue>,
    mut casings: ResMut<Casings>,
    cars: Query<(&Vehicle, &Transform, &avian3d::prelude::LinearVelocity)>,
    mut fx: Fx,
) {
    for cue in cues.read() {
        let FxCue::Fired {
            slot,
            weapon: DamageSource::Primary(PrimaryWeapon::NailGatling),
            muzzle,
            direction,
        } = cue
        else {
            continue;
        };
        if fx.particles.distance(*muzzle) > SEEN {
            continue;
        }
        let car = cars.iter().find(|(v, ..)| v.slot == *slot);
        let (up, carried, scale) = car.map_or((Vec3::Y, Vec3::ZERO, 1.0), |(vehicle, at, v)| {
            (*at.up(), v.0, vehicle.spec().mount_scale)
        });
        let right = direction.cross(up).normalize_or(Vec3::X);
        // The port is on the right of the receiver, behind the barrels.
        let port = *muzzle - *direction * 1.7 * scale + right * 0.25 * scale;
        let floor = fx.spot(port).floor;
        let turn = fx.dice.range(0.0, TAU);
        let index = casings.next;
        casings.next = (index + 1) % POOL;
        let flight = &mut casings.all[index];
        *flight = Flight {
            entity: flight.entity,
            at: port,
            velocity: carried * 0.9
                + right * fx.dice.range(12.0, 20.0)
                + up * fx.dice.range(9.0, 17.0)
                + fx.dice.ball() * 2.5,
            axis: fx.dice.direction(),
            spin: fx.dice.range(18.0, 45.0),
            angle: 0.0,
            // On its side, pointing anywhere.
            lies: Quat::from_rotation_y(turn) * Quat::from_rotation_z(TAU / 4.0),
            floor: floor + RADIUS,
            age: 0.0,
        };
    }
}

fn fly(
    time: Res<Time<Virtual>>,
    mut casings: ResMut<Casings>,
    mut places: Query<(&mut Transform, &mut Visibility), With<Casing>>,
) {
    let step = time.delta_secs();
    for casing in &mut casings.all {
        if casing.age >= LIFE {
            continue;
        }
        let Ok((mut at, mut shown)) = places.get_mut(casing.entity) else {
            continue;
        };
        casing.age += step;
        if casing.age >= LIFE {
            *shown = Visibility::Hidden;
            continue;
        }
        let quick = casing.fall(step);
        let turning = Quat::from_axis_angle(casing.axis, casing.angle);
        at.translation = casing.at;
        // The slower it gets, the flatter it lies.
        at.rotation = casing.lies.slerp(turning, quick);
        at.scale = Vec3::splat(((LIFE - casing.age) * 4.0).min(1.0));
        shown.set_if_neq(Visibility::Inherited);
    }
}

impl Flight {
    /// Moves on; tells how lively it still is, 0 to 1.
    fn fall(&mut self, step: f32) -> f32 {
        self.velocity.y -= GRAVITY * step;
        self.at += self.velocity * step;
        if self.at.y < self.floor {
            self.at.y = self.floor;
            self.velocity.y = (-self.velocity.y * BOUNCE).max(0.0);
            if self.velocity.y < 2.5 {
                self.velocity.y = 0.0;
            }
            self.velocity.x *= SLIDE;
            self.velocity.z *= SLIDE;
            self.spin *= -0.6;
        }
        self.angle += self.spin * step;
        let resting = self.at.y - self.floor < 0.02 && self.velocity.y <= 0.0;
        if resting {
            0.0
        } else {
            (self.velocity.length() / 12.0).min(1.0)
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, fill).add_systems(
        PostUpdate,
        (eject, fly).chain().before(TransformSystems::Propagate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_casing_comes_to_rest_on_the_floor() {
        let mut casing = Flight {
            entity: Entity::PLACEHOLDER,
            at: Vec3::Y * 3.0,
            velocity: Vec3::new(15.0, 12.0, 0.0),
            axis: Vec3::X,
            spin: 30.0,
            angle: 0.0,
            lies: Quat::IDENTITY,
            floor: 0.065,
            age: 0.0,
        };
        let mut lively = 1.0;
        for _ in 0..150 {
            lively = casing.fall(1.0 / 60.0);
        }
        assert_eq!(lively, 0.0);
        assert!((casing.at.y - 0.065).abs() < 0.02);
        assert!(casing.at.x > 3.0 && casing.at.x < 30.0);
    }
}
