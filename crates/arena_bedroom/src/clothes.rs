//! The clothes in the closet: what hangs where, how far it can swing, and how it moves. Cars push the clothes aside, and
//! what hangs between the camera and the car the player looks at pulls up its hem, or one would see nothing but cloth.
//!
//! They do not know the furniture, so every garment has its reach: how far it swings before it lies against a wall, a
//! door or a shelf. The hem slides over the boxes beside it. A test holds them against the real room in all these places
//! (`tests/cloth.rs`); whoever moves something in the closet gets new numbers from `--example clip -- --closet`.
//!
//! Only for the eye: nothing here touches a car. What cars feel between the clothes is a drag volume of the level, the
//! same with and without pictures. `hanging.rs` shows what is worked out here.

use asset_gen::soft;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// Height and `Z` of the closet's rods.
const LOW_ROD: [f32; 2] = [100.0, 236.0];
const HIGH_ROD: [f32; 2] = [165.0, 243.0];

/// Something on a hanger: name in `asset_gen::soft`; place along the rod; turn away from square to the rod and lean, both
/// in degrees; width and depth as shares of the model's; how far it can swing to the west and to the east, in radians;
/// how high the hem must be before it swings, 0 if nothing stands beside it.
///
/// Every rod is listed from west to east.
type Hung = (&'static str, f32, [f32; 2], [f32; 2], [f32; 2], f32);

/// The low rod is for the children: small sizes, and none reaches the closet's door 19 in front of it. The long ones touch
/// the floor, cars drive through them like through curtains. They hang in gaps of 10 between shoeboxes, so they are flat.
#[rustfmt::skip]
const LOW: [Hung; 5] = [
    ("jeans_1",     75.0, [ 9.0,  0.0], [0.70, 0.70], [-0.17, 0.30],  0.0),
    ("hoodie_0",    94.0, [-3.0,  1.5], [0.68, 0.60], [-0.28, 0.30],  0.0),
    ("raincoat_0", 111.0, [-2.0,  0.0], [0.64, 0.42], [-0.26, 0.28], 13.0),
    ("jeans_0",    126.0, [-8.0, -1.0], [0.70, 0.70], [-0.30, 0.16],  0.0),
    ("bathrobe_0", 141.0, [ 2.0,  0.0], [0.70, 0.32], [-0.28, 0.22], 26.5),
];
/// Above the loft, where nothing hangs on the low rod: they would cut into each other.
#[rustfmt::skip]
const HIGH: [Hung; 3] = [
    ("bathrobe_1", 160.0, [-7.0,  0.0], [0.95, 0.50], [-0.28, 0.30],  0.0),
    ("hoodie_1",   176.0, [12.0,  0.0], [0.95, 0.55], [-0.30, 0.30],  0.0),
    ("raincoat_1", 190.0, [-5.0,  0.0], [0.95, 0.45], [-0.30, 0.10],  0.0),
];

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
/// Speed at which cloth that had to wait for its hem catches up with the car, in radians per second.
const CATCH_UP: f32 = 3.0;
/// Share of its speed with which cloth comes back from a wall.
const SLAP: f32 = 0.2;

/// Radians. A garment between boxes hangs this freely while its hem is still down.
const BESIDE: f32 = 0.005;
/// A swing that goes less far than this brings no hem over a box. It ends between them, and the hem comes down.
const CLIMBS: f32 = 0.02;
/// The hem goes up this much further than it has to, or the last bit of the way would take as long as all the rest.
const EASILY: f32 = 3.0;
/// How often neighbours push each other apart in every picture, so that a push gets through to the end of the rod.
const PASSES: usize = 4;
/// Clothes whose hems are pulled up nearly to the rod do not meet.
const SHORT: f32 = 10.0;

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
/// How fast a hem goes up and comes down again, as a share of the way per second. Slowly down, or it would flap
/// whenever the camera sways.
const PULL_UP: f32 = 20.0;
const LET_DOWN: f32 = 2.5;
/// Cloth cannot be pushed together further than to this share of its length.
const BUNCHED: f32 = 0.12;
/// Hems closer than this to where they belong stay there.
const NEAR_ENOUGH: f32 = 0.02;

/// Something on a hanger. It turns around the `X` axis of its home, which lies on the rod.
#[derive(Clone, Debug)]
pub struct Hanging {
    /// A name in `asset_gen::soft`.
    pub name: &'static str,
    home: Transform,
    /// Reach to both sides, half its depth, and reach down from the rod.
    half_width: f32,
    half_depth: f32,
    length: f32,
    /// How far it can swing to the west and to the east.
    pub reach: [f32; 2],
    /// How far the hem has to be pulled up before it swings.
    pub over: f32,
    /// Positive is to the east.
    pub angle: f32,
    speed: f32,
    /// How far the hem is pulled up, and how far it should be for the camera alone.
    pub lift: f32,
    seen: f32,
}

impl Hanging {
    /// `None` if there is no such garment.
    fn new(
        [y, z]: [f32; 2],
        &(name, x, [turn, lean], [width, depth], reach, hem): &Hung,
    ) -> Option<Self> {
        let (least, most) = soft::model(name)?.bounds()?;
        // The rod runs along the room's `X`, clothes hang square to it.
        let turn = (90.0 + turn).to_radians();
        let rotation = Quat::from_euler(EulerRot::YXZ, turn, lean.to_radians(), 0.0);
        Some(Self {
            name,
            home: Transform::from_xyz(x, y, z)
                .with_rotation(rotation)
                .with_scale(Vec3::new(width, 1.0, depth)),
            half_width: least.x.abs().max(most.x) * width,
            half_depth: least.z.abs().max(most.z) * depth,
            length: -least.y,
            reach,
            over: (hem - y - least.y).max(0.0),
            angle: 0.0,
            speed: 0.0,
            lift: 0.0,
            seen: 0.0,
        })
    }

    /// Where it is when it swings by this angle and its hem is pulled up this far.
    pub fn place(&self, angle: f32, lift: f32) -> Transform {
        let mut at = self.home;
        // A negative turn around X moves the hem towards +Z.
        at.rotation *= Quat::from_rotation_x(-angle);
        at.scale.y *= 1.0 - lift / self.length;
        at
    }

    /// How far it can swing right now. Until its hem is above the boxes beside it, it stays between them.
    pub fn free(&self) -> [f32; 2] {
        let up = self.lift >= self.over;
        self.reach
            .map(|a| if up { a } else { a.clamp(-BESIDE, BESIDE) })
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

    /// Moves the hem towards where it should be.
    fn pull(&mut self, lift: f32, dt: f32) {
        let way = lift - self.lift;
        let rate = if way > 0.0 { PULL_UP } else { LET_DOWN };
        self.lift = if way.abs() < NEAR_ENOUGH {
            lift
        } else {
            lift - way * (-rate * dt).exp()
        };
    }

    /// The angle a car holds the cloth at, if it touches it. `at` and `speed` are the car's place and its
    /// speed through the cloth, seen from the hanger.
    fn pushed(&self, at: Vec3, speed: f32) -> Option<f32> {
        // A hem that goes up because of a box is still dragged along.
        let hem = self.seen - self.length;
        let through = at.x.abs() < self.half_width && at.y < 0.0 && at.y > hem - UNDER_HEM;
        if !through || speed.abs() < SLOW {
            return None;
        }
        let way = speed.signum();
        let nose = at.z + way * NOSE;
        let angle = nose.atan2(-at.y);
        // Not while the car still comes towards it, and not once the cloth has slipped off.
        let touches = way * angle > way * self.angle && way * angle > 0.0 && angle.abs() < WIDEST;
        touches.then_some(angle)
    }

    /// One moment later, as if it hung there alone.
    fn swing(&mut self, cars: &[(Vec3, Vec3)], sight: Option<[Vec3; 2]>, dt: f32) {
        let to_cloth = self.home.rotation.inverse();
        let touch = cars.iter().find_map(|(car, velocity)| {
            let place = to_cloth * (car - self.home.translation);
            let through = (to_cloth * velocity).z;
            self.pushed(place, through)
                .map(|angle| (angle, through / -place.y))
        });
        let back = TAU / PERIOD;
        if let Some((angle, speed)) = touch {
            let most = CATCH_UP * dt;
            self.angle = angle.clamp(self.angle - most, self.angle + most);
            self.speed = speed.clamp(-FASTEST, FASTEST);
        } else if self.angle.abs() > STILL || self.speed.abs() > STILL {
            self.speed -= (back * back * self.angle + DAMPING * self.speed) * dt;
            self.angle += self.speed * dt;
        }
        // The hem goes up while the cloth is above the boxes, or on its way there.
        let far = self.angle.hypot(self.speed / back);
        let climbs = self.over > 0.0 && (self.angle.abs() > BESIDE || far > CLIMBS);
        let above = if climbs { self.over + EASILY } else { 0.0 };
        if self.over > 0.0 && !climbs {
            self.speed = 0.0;
        }
        self.seen = sight.map_or(0.0, |ends| {
            // As it hangs right now, also in the middle of a swing.
            let to_hem = self.place(self.angle, 0.0).rotation.inverse();
            let [lens, car] = ends.map(|p| to_hem * (p - self.home.translation));
            self.in_the_way(lens, car)
        });
        self.pull(above.max(self.seen), dt);
        let [west, east] = self.free();
        if self.angle < west || self.angle > east {
            self.angle = self.angle.clamp(west, east);
            // It waits at a box until its hem is up, and goes on. Anything higher throws it back.
            if !climbs || self.lift >= self.over {
                self.speed *= -SLAP;
            }
        }
    }
}

/// Two neighbours do not swing through each other: they push each other away and go on together.
fn part(west: &mut Hanging, east: &mut Hanging) {
    let between = east.home.translation.x - west.home.translation.x;
    // They meet at the shorter one's hem first.
    let down = (west.length - west.lift).min(east.length - east.lift);
    if west.home.translation.y != east.home.translation.y || down < SHORT {
        return;
    }
    let room = between - west.half_depth - east.half_depth;
    let turn = west.angle.sin() - east.angle.sin() - room / down;
    if turn <= 0.0 {
        return;
    }
    // Both give way by half of it. What one cannot, because something is behind it, is left to the other.
    let can_west = (west.angle - west.free()[0]).max(0.0);
    let can_east = (east.free()[1] - east.angle).max(0.0);
    let to_east = (turn / 2.0).max(turn - can_west).min(can_east);
    east.angle += to_east;
    west.angle -= (turn - to_east).min(can_west);
    if west.speed > east.speed {
        let speed = (west.speed + east.speed) / 2.0;
        (west.speed, east.speed) = (speed, speed);
    }
}

/// Everything on the closet's rods.
#[derive(Clone, Debug)]
pub struct Clothes(pub Vec<Hanging>);

impl Clothes {
    /// As they hang when nobody has touched them.
    pub fn hung() -> Self {
        let low = LOW.iter().filter_map(|hung| Hanging::new(LOW_ROD, hung));
        let high = HIGH.iter().filter_map(|hung| Hanging::new(HIGH_ROD, hung));
        Self(low.chain(high).collect())
    }

    /// One picture later. `cars` are places and speeds; `sight` are the lens and the car that the player looks at.
    pub fn step(&mut self, cars: &[(Vec3, Vec3)], sight: Option<[Vec3; 2]>, dt: f32) {
        for cloth in &mut self.0 {
            cloth.swing(cars, sight, dt.min(0.05));
        }
        for _ in 0..PASSES {
            for i in 1..self.0.len() {
                if let [.., west, east] = &mut self.0[..=i] {
                    part(west, east);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn coat() -> Hanging {
        Hanging {
            name: "coat",
            home: Transform::IDENTITY,
            half_width: 20.0,
            half_depth: 4.0,
            length: 98.0,
            reach: [-0.3, 0.3],
            over: 0.0,
            angle: 0.0,
            speed: 0.0,
            lift: 0.0,
            seen: 0.0,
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
        for _ in 0..9 {
            coat.pull(20.0, DT);
        }
        assert!(coat.lift > 18.0 && coat.lift < 20.0, "{}", coat.lift);
        for _ in 0..9 {
            coat.pull(0.0, DT);
        }
        assert!(coat.lift > 12.0, "{}", coat.lift);
        for _ in 0..300 {
            coat.pull(0.0, DT);
        }
        assert_eq!(coat.lift, 0.0);
    }

    #[test]
    fn a_car_takes_the_cloth_along_and_lets_go() {
        let coat = coat();
        let at = |z: f32| coat.pushed(Vec3::new(0.0, -95.0, z), 40.0);
        assert_eq!(at(-10.0), None, "not there yet");
        assert!(at(2.0).is_some_and(|a| a > 0.05), "on its nose");
        assert_eq!(at(30.0), None, "slipped off");
        let beside = Vec3::new(30.0, -95.0, 0.0);
        assert_eq!(coat.pushed(beside, 40.0), None);
        let back = coat.pushed(Vec3::new(0.0, -95.0, -2.0), -40.0);
        assert!(back.is_some_and(|a| a < 0.0), "the other way");
    }

    /// The robe once swung through the shelf beside it, whenever a car had pushed it.
    #[test]
    fn cloth_stops_at_a_wall_and_slides_over_a_box() {
        let walled = Hanging {
            reach: [-0.3, 0.1],
            ..coat()
        };
        let boxed = Hanging {
            over: 13.0,
            ..coat()
        };
        for mut coat in [walled, boxed] {
            let mut most = 0.0f32;
            for tick in 0..600 {
                // The hanger stands square to the axes: a car comes along Z.
                let car = Vec3::new(0.0, -96.0, tick as f32 * DT * 60.0 - 30.0);
                coat.swing(&[(car, Vec3::Z * 60.0)], None, DT);
                let [west, east] = coat.free();
                assert!(coat.angle >= west && coat.angle <= east, "{coat:?}");
                most = most.max(coat.angle);
            }
            let far = if coat.over > 0.0 { 0.15 } else { 0.1 };
            assert!(most >= far, "only swings by {most}");
            assert!(coat.angle.abs() < 0.01 && coat.lift < 0.1, "{coat:?}");
        }
    }

    #[test]
    fn neighbours_do_not_swing_through_each_other() {
        let mut next = coat();
        next.home.translation.x = 15.0;
        let mut row = Clothes(vec![coat(), next]);
        row.0[0].speed = 1.2;
        let mut moved = 0.0f32;
        for _ in 0..600 {
            row.step(&[], None, DT);
            let [west, east] = &row.0[..] else { continue };
            let gap = 15.0 - 8.0 + 98.0 * (east.angle.sin() - west.angle.sin());
            assert!(gap > -0.5, "{gap} between {west:?} and {east:?}");
            moved = moved.max(east.angle);
        }
        assert!(moved > 0.05, "the second one is pushed: {moved}");
    }

    #[test]
    fn every_garment_exists_and_none_sinks_into_the_floor() {
        let clothes = Clothes::hung().0;
        assert_eq!(clothes.len(), LOW.len() + HIGH.len());
        for cloth in clothes {
            let hem = cloth.home.translation.y - cloth.length;
            assert!(hem > -1.5, "{}: {hem}", cloth.name);
        }
    }
}
