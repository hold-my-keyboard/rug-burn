//! The clothes in the closet. They hang on their rods and swing when a car pushes through them. What hangs between
//! the camera and the car the player looks at pulls up its hem, or one would see nothing but cloth.
//!
//! Only for the eye: nothing here touches a car. What cars feel between the clothes is a drag volume
//! of the level, the same with and without pictures.

use crate::ArenaEntity;
use asset_gen::prelude::*;
use asset_gen::soft;
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use core_sim::prelude::Vehicle;
use render_rt::prelude::*;
use std::f32::consts::TAU;

/// Height and `Z` of the closet's rods, and how wide clothes on them are. The low rod is for the
/// children: small sizes, and none reaches through the closet's doors 22 in front of it.
const LOW_ROD: [f32; 3] = [100.0, 236.0, 0.81];
const HIGH_ROD: [f32; 3] = [165.0, 243.0, 0.95];

/// Something on a hanger: name in `asset_gen::soft`, place along the rod, turn away from square to
/// the rod and lean, both in degrees.
type Hung = (&'static str, f32, f32, f32);

/// The long ones touch the floor, cars drive through them like through curtains.
const LOW: [Hung; 5] = [
    ("jeans_1", 75.0, 9.0, 0.0),
    ("hoodie_0", 94.0, -6.0, 1.5),
    ("raincoat_0", 111.0, 4.0, 0.0),
    ("jeans_0", 126.0, -8.0, -1.0),
    ("bathrobe_0", 141.0, 6.0, 0.0),
];
/// Above the loft, where nothing hangs on the low rod: they would cut into each other.
const HIGH: [Hung; 3] = [
    ("bathrobe_1", 160.0, -7.0, 0.0),
    ("hoodie_1", 176.0, 12.0, 0.0),
    ("raincoat_1", 190.0, -5.0, 0.0),
];

/// Levels of detail of every part: most of the time the closet is far away.
const LEVELS: usize = 4;
/// Seconds for one swing there and back.
const PERIOD: f32 = 1.7;
/// How fast a swing dies down: share of the speed lost per second.
const DAMPING: f32 = 1.5;
/// Radians. Cloth that is pushed further slips over the car.
const WIDEST: f32 = 0.2;
/// Half the length of a car: so far in front of its middle it touches the cloth.
const NOSE: f32 = 4.0;
/// Below this speed a car pushes nothing.
const SLOW: f32 = 2.0;
/// Turns smaller than this cannot be seen, the cloth rests.
const STILL: f32 = 1e-4;
/// The hem may be this far above a car's middle and still be touched.
const UNDER_HEM: f32 = 2.0;
/// Speed the cloth keeps at most when the car is through, in radians per second.
const FASTEST: f32 = 1.2;

/// Radius of the tube without cloth from the lens to the car, at both ends. The one around the lens counts on all
/// sides, because the camera backs out into it.
const FREE_AT_LENS: f32 = 3.0;
const FREE_AT_CAR: f32 = 5.0;
/// The hem stops this much higher than the tube.
const HEM_OVER: f32 = 1.0;
/// Half the depth of the folds of a garment.
const FOLDS: f32 = 2.5;
/// Places on the way from the lens to the car that are looked at. The tube is wider than the steps between them.
const LOOKS: u32 = 16;
/// The picture starts to be sharp this much in front of the car: that is how the camera sets its `LensFocus`.
const SHARP_BEFORE_CAR: f32 = 5.0;
/// Nobody looks at a car from further away. Such a view shows the room.
const FARTHEST: f32 = 60.0;
/// How fast a hem goes up and comes down again, as a share of the way per second. Slowly down, or it would flap
/// whenever the camera sways.
const PULL_UP: f32 = 20.0;
const LET_DOWN: f32 = 2.5;
/// Cloth cannot be pushed together further than to this share of its length.
const BUNCHED: f32 = 0.12;
/// Hems closer than this to where they belong stay there.
const NEAR_ENOUGH: f32 = 0.02;

/// Something on a hanger. It turns around the `X` axis of its home, which lies on the rod.
#[derive(Component)]
pub struct Hanging {
    home: Transform,
    /// Reach to both sides and down from the rod.
    half_width: f32,
    length: f32,
    angle: f32,
    speed: f32,
    /// How far the hem is pulled up.
    lift: f32,
}

impl Hanging {
    /// `None` if there is no such garment.
    fn new([y, z, width]: [f32; 3], &(name, x, turn, lean): &Hung) -> Option<Self> {
        let (least, most) = soft::model(name)?.bounds()?;
        // The rod runs along the room's `X`, clothes hang square to it.
        let turn = (90.0 + turn).to_radians();
        let rotation = Quat::from_euler(EulerRot::YXZ, turn, lean.to_radians(), 0.0);
        Some(Self {
            home: Transform::from_xyz(x, y, z)
                .with_rotation(rotation)
                .with_scale(Vec3::new(width, 1.0, 1.0)),
            half_width: least.x.abs().max(most.x) * width,
            length: -least.y,
            angle: 0.0,
            speed: 0.0,
            lift: 0.0,
        })
    }

    /// How far the hem has to go up so that nothing of the garment is in the tube from the lens to the car. Both
    /// are seen from the hanger, whose cloth hangs down at `z = 0`.
    fn in_the_way(&self, lens: Vec3, car: Vec3) -> f32 {
        let mut lift = 0.0f32;
        for i in 0..=LOOKS {
            let t = i as f32 / LOOKS as f32;
            let at = lens.lerp(car, t);
            let free = FREE_AT_LENS + (FREE_AT_CAR - FREE_AT_LENS) * t;
            let beside = at.x.abs() > self.half_width + free || at.z.abs() > FOLDS + free;
            // Above the rod there is no cloth.
            if !beside && at.y < free {
                lift = lift.max(self.length + at.y + free + HEM_OVER);
            }
        }
        lift.clamp(0.0, self.length * (1.0 - BUNCHED))
    }

    /// Moves the hem towards where it should be. False if it is there already.
    fn pull(&mut self, lift: f32, dt: f32) -> bool {
        let way = lift - self.lift;
        if way == 0.0 {
            return false;
        }
        let rate = if way > 0.0 { PULL_UP } else { LET_DOWN };
        self.lift = if way.abs() < NEAR_ENOUGH {
            lift
        } else {
            lift - way * (-rate * dt).exp()
        };
        true
    }
}

/// The lens and the car that the player looks at.
fn line_of_sight(eye: &GlobalTransform, focus: &LensFocus) -> [Vec3; 2] {
    let far = (focus.distance - focus.range + SHARP_BEFORE_CAR).clamp(0.0, FARTHEST);
    [eye.translation(), eye.translation() + eye.forward() * far]
}

/// A server that is built together with the game has this too, but no surfaces and nobody to see it.
pub fn plugin(app: &mut App) {
    app.add_systems(Startup, spawn.run_if(resource_exists::<SurfaceLibrary>))
        .add_systems(Update, swing);
}

fn spawn(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>, mut surfaces: Surfaces) {
    for (rod, clothes) in [(LOW_ROD, &LOW[..]), (HIGH_ROD, &HIGH[..])] {
        for hung in clothes {
            let Some(hanging) = Hanging::new(rod, hung) else {
                continue;
            };
            let garment = commands
                .spawn((
                    Name::new(hung.0),
                    ArenaEntity,
                    hanging.home,
                    Visibility::default(),
                    hanging,
                ))
                .id();
            for part in soft::piece(hung.0, Detail::Full).parts {
                let kind = part.surface.kind;
                let (levels, radius) = lod_meshes(&mut meshes, &part.mesh, kind, LEVELS);
                let look = visual_lods(levels, radius, &surfaces.get(part.surface));
                commands.spawn((look, part.transform, ChildOf(garment)));
            }
        }
    }
}

/// The angle a car holds the cloth at, if it touches it. `at` and `speed` are the car's place and its
/// speed through the cloth, seen from the hanger.
fn pushed(cloth: &Hanging, at: Vec3, speed: f32) -> Option<f32> {
    let hem = cloth.lift - cloth.length;
    let through = at.x.abs() < cloth.half_width && at.y < 0.0 && at.y > hem - UNDER_HEM;
    if !through || speed.abs() < SLOW {
        return None;
    }
    let way = speed.signum();
    let nose = at.z + way * NOSE;
    let angle = nose.atan2(-at.y);
    // Not while the car still comes towards it, and not once the cloth has slipped off.
    let touches = way * angle > way * cloth.angle && way * angle > 0.0 && angle.abs() < WIDEST;
    touches.then_some(angle)
}

fn swing(
    time: Res<Time>,
    cars: Query<(&GlobalTransform, &LinearVelocity), With<Vehicle>>,
    cameras: Query<(&GlobalTransform, &LensFocus), With<GameCamera>>,
    mut clothes: Query<(&mut Hanging, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    let pull = (TAU / PERIOD).powi(2);
    let sight = cameras
        .iter()
        .next()
        .map(|(eye, focus)| line_of_sight(eye, focus));
    for (mut cloth, mut at) in &mut clothes {
        let to_cloth = cloth.home.rotation.inverse();
        let touch = cars.iter().find_map(|(car, velocity)| {
            let place = to_cloth * (car.translation() - cloth.home.translation);
            let through = (to_cloth * velocity.0).z;
            pushed(&cloth, place, through).map(|angle| (angle, through / -place.y))
        });
        let lift = sight.map_or(0.0, |ends| {
            // As it hangs right now, also in the middle of a swing.
            let to_hem = at.rotation.inverse();
            let [lens, car] = ends.map(|p| to_hem * (p - cloth.home.translation));
            cloth.in_the_way(lens, car)
        });
        let pulled = cloth.pull(lift, dt);
        let resting = cloth.angle.abs() < STILL && cloth.speed.abs() < STILL;
        if let Some((angle, speed)) = touch {
            cloth.angle = angle;
            cloth.speed = speed.clamp(-FASTEST, FASTEST);
        } else if !resting {
            let force = pull * cloth.angle + DAMPING * cloth.speed;
            cloth.speed -= force * dt;
            cloth.angle += cloth.speed * dt;
        } else if !pulled {
            continue;
        }
        // A negative turn around X moves the hem towards +Z.
        at.rotation = cloth.home.rotation * Quat::from_rotation_x(-cloth.angle);
        at.scale = cloth.home.scale * Vec3::new(1.0, 1.0 - cloth.lift / cloth.length, 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coat() -> Hanging {
        Hanging {
            home: Transform::IDENTITY,
            half_width: 20.0,
            length: 98.0,
            angle: 0.0,
            speed: 0.0,
            lift: 0.0,
        }
    }

    #[test]
    fn a_hem_goes_up_over_the_line_from_the_lens_to_the_car() {
        let coat = coat();
        let hem = |lens: [f32; 3], car: [f32; 3]| {
            coat.in_the_way(Vec3::from(lens), Vec3::from(car)) - coat.length
        };
        // The coat hangs halfway between them, where the line is 89 below the rod.
        let between = hem([0.0, -84.0, -10.0], [0.0, -94.0, 10.0]);
        assert!(between > -85.0 && between < -78.0, "{between}");
        // The lens is in the cloth, or has just come out of it backwards.
        for z in [0.0, 2.0, 5.0] {
            let around = hem([0.0, -84.0, z], [0.0, -94.0, z + 20.0]);
            assert!(around >= -80.0, "{z}: {around}");
        }
        // Beside it, in front of it, behind it: the coat reaches down to the floor.
        for (lens, car) in [
            ([30.0, -84.0, -10.0], [30.0, -94.0, 10.0]),
            ([0.0, -84.0, -40.0], [0.0, -94.0, -20.0]),
            ([0.0, -84.0, 9.0], [0.0, -94.0, 29.0]),
        ] {
            assert_eq!(hem(lens, car), -98.0, "{lens:?} to {car:?}");
        }
        // Nobody drives up there, but a hem cannot go over the rod.
        assert!(hem([0.0, -1.0, 0.0], [0.0, -94.0, 10.0]) < -10.0);
    }

    #[test]
    fn a_hem_is_quick_to_go_up_and_slow_to_come_down() {
        let mut coat = coat();
        let dt = 1.0 / 60.0;
        assert!(!coat.pull(0.0, dt), "nothing to do");
        for _ in 0..9 {
            coat.pull(20.0, dt);
        }
        assert!(coat.lift > 18.0 && coat.lift < 20.0, "{}", coat.lift);
        for _ in 0..9 {
            coat.pull(0.0, dt);
        }
        assert!(coat.lift > 12.0, "{}", coat.lift);
        while coat.pull(0.0, dt) {}
        assert_eq!(coat.lift, 0.0);
    }

    #[test]
    fn the_car_stands_where_the_picture_starts_to_be_sharp() {
        let eye = GlobalTransform::from(
            Transform::from_xyz(0.0, 14.0, 20.0).looking_at(Vec3::new(0.0, 2.0, 0.0), Vec3::Y),
        );
        let focus = LensFocus {
            distance: 40.0,
            range: 24.0,
            ..default()
        };
        let [lens, car] = line_of_sight(&eye, &focus);
        assert_eq!(lens, eye.translation());
        assert!((lens.distance(car) - 21.0).abs() < 1e-3);
        assert!(car.z.abs() < 3.0, "{car}");
    }

    #[test]
    fn a_car_takes_the_cloth_along_and_lets_go() {
        let coat = coat();
        let at = |z: f32| pushed(&coat, Vec3::new(0.0, -95.0, z), 40.0);
        assert_eq!(at(-10.0), None, "not there yet");
        assert!(at(2.0).is_some_and(|a| a > 0.05), "on its nose");
        assert_eq!(at(30.0), None, "slipped off");
        let beside = Vec3::new(30.0, -95.0, 0.0);
        assert_eq!(pushed(&coat, beside, 40.0), None);
        let back = pushed(&coat, Vec3::new(0.0, -95.0, -2.0), -40.0);
        assert!(back.is_some_and(|a| a < 0.0), "the other way");
    }

    #[test]
    fn every_garment_exists_and_none_sinks_into_the_floor() {
        for ([y, ..], clothes) in [(LOW_ROD, &LOW[..]), (HIGH_ROD, &HIGH[..])] {
            for (name, ..) in clothes {
                let least = soft::model(name).and_then(|m| m.bounds()).map(|b| b.0.y);
                assert!(least.is_some_and(|low| y + low > -1.5), "{name}: {least:?}");
            }
        }
    }
}
