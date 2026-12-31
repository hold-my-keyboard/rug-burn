//! New parts drop onto the car: they fall from above, land with a click, hop once more, and the
//! suspension takes the blow. It watches the build itself, so undo, the dice and loading a saved car
//! move the same way as a press on a card.

use super::draft::Draft;
use super::parts::{Part, Slot};
use super::stage::DisplayCar;
use super::{Cue, Section};
use asset_gen::garage::TABLE_HEIGHT;
use bevy::prelude::*;
use client_cars::vehicles::{PartOffsets, VehicleAssets, VehicleModel};
use core_sim::prelude::*;
use core_sim::shells::ShellSpec;

/// Units per second squared. Real gravity would be over before anybody sees it.
const GRAVITY: f32 = 230.0;
/// Speed that is left after the first landing, and below which a part stays down.
const BOUNCE: f32 = 0.34;
const REST: f32 = 9.0;
/// Heights the parts fall from.
const FROM_SHELL: f32 = 5.4;
const FROM_WHEELS: f32 = 1.5;
const FROM_WEAPON: f32 = 4.2;
/// Seconds the new wheels take to grow onto the hubs of the raised car.
const GROW: f32 = 0.20;
/// The suspension of the car on the turntable: stiffness and damping per unit of mass.
const SPRING: f32 = 620.0;
const DAMPING: f32 = 12.0;
/// How far the front wheels are turned, in radians: it shows the rims.
const STEER: f32 = 0.30;

/// Something on its way down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Fall {
    height: f32,
    speed: f32,
}

impl Fall {
    fn from(height: f32) -> Self {
        Self { height, speed: 0.0 }
    }

    fn is_over(self) -> bool {
        self.height <= 0.0 && self.speed == 0.0
    }

    /// Moves on; returns the speed of the blow when it lands.
    fn step(&mut self, dt: f32) -> Option<f32> {
        if self.is_over() {
            return None;
        }
        self.speed += GRAVITY * dt;
        self.height -= self.speed * dt;
        if self.height > 0.0 {
            return None;
        }
        let blow = self.speed;
        self.height = 0.0;
        let back = blow * BOUNCE;
        self.speed = if back < REST { 0.0 } else { -back };
        Some(blow)
    }
}

/// One end of the car on its springs. `sag` is how far it is pressed down.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Axle {
    sag: f32,
    speed: f32,
}

impl Axle {
    fn step(&mut self, dt: f32, travel: f32) {
        self.speed += (-SPRING * self.sag - DAMPING * self.speed) * dt;
        self.sag += self.speed * dt;
        if self.sag.abs() > travel {
            self.sag = self.sag.clamp(-travel, travel);
            // On the bump stop.
            self.speed *= -0.2;
        }
    }

    fn is_still(self) -> bool {
        self.sag.abs() < 5e-4 && self.speed.abs() < 0.01
    }
}

/// Everything that moves on the display car right now.
#[derive(Resource, Clone, Debug, Default)]
pub(super) struct Drops {
    /// The build whose parts are on the car.
    shown: Option<Loadout>,
    shell: Fall,
    wheels: Fall,
    /// 0 to 1: how much of the new wheels is there.
    grown: f32,
    primary: Fall,
    secondary: Fall,
    front: Axle,
    rear: Axle,
}

impl Drops {
    /// Starts whatever is new in a build. Returns the places.
    fn start(&mut self, next: &Loadout) -> Vec<Slot> {
        let Some(before) = self.shown.replace(next.clone()) else {
            // The first car of this visit stands there already.
            self.grown = 1.0;
            return Vec::new();
        };
        let mut new: Vec<Slot> = Slot::ALL
            .into_iter()
            .filter(|s| Part::of(&before, *s) != Part::of(next, *s))
            .collect();
        if new.contains(&Slot::Shell) {
            // A whole new car: it comes down in one piece.
            new.retain(|s| *s == Slot::Shell);
            self.shell = Fall::from(FROM_SHELL);
            self.wheels = Fall::default();
            self.primary = Fall::default();
            self.secondary = Fall::default();
            self.grown = 1.0;
            return new;
        }
        for slot in &new {
            match slot {
                Slot::Drivetrain => {
                    self.wheels = Fall::from(FROM_WHEELS);
                    self.grown = 0.0;
                }
                Slot::Primary => self.primary = Fall::from(FROM_WEAPON),
                Slot::Secondary => self.secondary = Fall::from(FROM_WEAPON),
                Slot::Shell | Slot::Core => {}
            }
        }
        new
    }

    /// A blow from above at `z`, felt more by the nearer axle.
    fn hit(&mut self, spec: &ShellSpec, z: f32, push: f32) {
        let rear = (0.5 + z / spec.size.z).clamp(0.1, 0.9);
        self.rear.speed += push * rear * 2.0;
        self.front.speed += push * (1.0 - rear) * 2.0;
    }

    /// Moves everything on. Returns what has just landed for the first time.
    fn step(&mut self, build: &Loadout, dt: f32) -> Vec<Slot> {
        let spec = build.shell.spec();
        let mut landed = Vec::new();
        // Later hops make no second click.
        let first = |blow: f32, from: f32| blow > (2.0 * GRAVITY * from).sqrt() * 0.8;
        if let Some(blow) = self.shell.step(dt) {
            self.hit(spec, 0.0, blow * 0.20);
            if first(blow, FROM_SHELL) {
                landed.push(Slot::Shell);
            }
        }
        self.grown = (self.grown + dt / GROW).min(1.0);
        // The car stays up until its wheels are on.
        if self.grown >= 1.0
            && let Some(blow) = self.wheels.step(dt)
        {
            self.hit(spec, 0.0, blow * 0.26);
            if first(blow, FROM_WHEELS) {
                landed.push(Slot::Drivetrain);
            }
        }
        // Heavy parts press harder.
        let push = |weight: f32| 0.05 + weight * 0.022;
        if let Some(blow) = self.primary.step(dt) {
            let weight = build.primary.cost().weight;
            self.hit(spec, spec.primary_mount.z, blow * push(weight));
            if first(blow, FROM_WEAPON) {
                landed.push(Slot::Primary);
            }
        }
        if let Some(blow) = self.secondary.step(dt) {
            let weight = build.secondary.cost().weight;
            let z = build.secondary.mount(build.shell).z;
            self.hit(spec, z, blow * push(weight));
            if first(blow, FROM_WEAPON) {
                landed.push(Slot::Secondary);
            }
        }
        let travel = travel(spec);
        self.front.step(dt, travel);
        self.rear.step(dt, travel);
        landed
    }

    pub(super) fn is_still(&self) -> bool {
        self.shell.is_over()
            && self.wheels.is_over()
            && self.primary.is_over()
            && self.secondary.is_over()
            && self.grown >= 1.0
            && self.front.is_still()
            && self.rear.is_still()
    }

    fn offsets(&self) -> PartOffsets {
        // New wheels grow a little too large and settle.
        let t = self.grown;
        let size = 1.0 + 2.7 * (t - 1.0).powi(3) + 1.7 * (t - 1.0).powi(2);
        let weapon = |fall: Fall| {
            // Leaning while in the air, straight when down.
            let lean = (fall.height / FROM_WEAPON).clamp(0.0, 1.0) * 0.22;
            Transform::from_xyz(0.0, fall.height.max(0.0), 0.0).with_rotation(Quat::from_euler(
                EulerRot::XYZ,
                lean,
                lean * 1.6,
                -lean * 0.7,
            ))
        };
        PartOffsets {
            wheels: Transform::from_scale(Vec3::splat(size.max(0.02))),
            primary: weapon(self.primary),
            secondary: weapon(self.secondary),
            ..default()
        }
    }

    /// Where the car stands on the turntable.
    fn place(&self, spec: &ShellSpec) -> Transform {
        let sag = (self.front.sag + self.rear.sag) / 2.0;
        let pitch = ((self.rear.sag - self.front.sag) / spec.size.z).atan();
        // The raised car leans a little, like one held by a hand.
        let lean = (self.shell.height / FROM_SHELL).clamp(0.0, 1.0) * 0.10;
        let up = self.shell.height.max(0.0) + self.wheels.height.max(0.0);
        Transform::from_xyz(0.0, TABLE_HEIGHT + up - sag, 0.0)
            .with_rotation(Quat::from_rotation_x(pitch + lean) * Quat::from_rotation_z(lean * 0.6))
    }

    /// The wheels stay on the ground while the body moves.
    fn wheels(&self, spec: &ShellSpec) -> Wheels {
        let mut wheels = Wheels::default();
        for (state, wheel) in wheels.each.iter_mut().zip(spec.wheels) {
            let rear = (0.5 + wheel.pos.z / spec.size.z).clamp(0.0, 1.0);
            let sag = self.front.sag + (self.rear.sag - self.front.sag) * rear;
            // In the air they hang down.
            let hang = if self.shell.height > 0.0 || self.wheels.height > 0.0 {
                -wheel.travel * 0.7
            } else {
                0.0
            };
            state.compression = (sag + hang).clamp(-wheel.travel, wheel.travel);
            state.steer = STEER * wheel.steer;
        }
        wheels
    }
}

/// How far a car can sink into its springs without its wheels leaving the ground.
fn travel(spec: &ShellSpec) -> f32 {
    spec.wheels
        .iter()
        .map(|w| w.travel)
        .fold(0.4, f32::min)
        .max(0.05)
        * 0.9
}

/// Shows the build as soon as its models are there, and lets what is new fall onto the car.
fn show_build(
    draft: Res<Draft>,
    mut assets: ResMut<VehicleAssets>,
    mut drops: ResMut<Drops>,
    mut cars: Query<&mut VehicleModel, With<DisplayCar>>,
    mut cues: MessageWriter<Cue>,
) {
    let build = draft.build();
    let Ok(mut car) = cars.single_mut() else {
        return;
    };
    if drops.shown.as_ref() == Some(build) && car.0 == *build {
        return;
    }
    assets.request_loadout(build);
    if !assets.has_loadout(build) {
        return;
    }
    car.set_if_neq(VehicleModel(build.clone()));
    for slot in drops.start(build) {
        cues.write(Cue::PartDropped(slot));
    }
}

/// Moves the car and its parts.
pub(super) fn move_parts(
    time: Res<Time<Real>>,
    mut drops: ResMut<Drops>,
    mut cars: Query<(&mut Transform, &mut PartOffsets, &mut Wheels), With<DisplayCar>>,
    mut cues: MessageWriter<Cue>,
    mut resting: Local<bool>,
) {
    let Some(build) = drops.shown.clone() else {
        return;
    };
    let still = drops.is_still();
    if still && *resting && !drops.is_changed() {
        return;
    }
    *resting = still;
    // Small steps: the springs are stiff.
    let mut left = time.delta_secs().min(0.05);
    let drops = drops.bypass_change_detection();
    while left > 0.0 {
        let dt = left.min(1.0 / 240.0);
        left -= dt;
        for slot in drops.step(&build, dt) {
            cues.write(Cue::PartLanded(slot));
        }
    }
    let spec = build.shell.spec();
    for (mut at, mut offsets, mut wheels) in &mut cars {
        at.set_if_neq(drops.place(spec));
        offsets.set_if_neq(drops.offsets());
        wheels.set_if_neq(drops.wheels(spec));
    }
}

/// Loads everything a card could put on, so that no press has to wait.
fn load_ahead(
    draft: Res<Draft>,
    section: Res<Section>,
    mut assets: ResMut<VehicleAssets>,
    mut last: Local<Option<Shell>>,
) {
    let build = draft.build();
    if *last == Some(build.shell) && !section.is_changed() {
        return;
    }
    *last = Some(build.shell);
    assets.request_loadout(build);
    for shell in Shell::ALL {
        assets.request_loadout(&Loadout::stock(shell));
    }
    for slot in [Slot::Drivetrain, Slot::Primary, Slot::Secondary] {
        for part in slot.parts() {
            if part.misfit(build.shell).is_none() {
                assets.request_loadout(&draft.with(part));
            }
        }
    }
}

fn forget(mut drops: ResMut<Drops>) {
    *drops = Drops::default();
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Drops>()
        .add_systems(OnEnter(client_base::state::AppState::Garage), forget)
        .add_systems(
            Update,
            (load_ahead, show_build, move_parts)
                .chain()
                .before(client_cars::vehicles::VehicleVisuals)
                .run_if(super::open),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 240.0;

    fn settle(drops: &mut Drops, build: &Loadout) -> (Vec<Slot>, f32, f32) {
        let mut landed = Vec::new();
        let (mut deepest, mut seconds) = (0.0f32, 0.0);
        while !drops.is_still() {
            landed.extend(drops.step(build, DT));
            deepest = deepest.max(drops.front.sag.max(drops.rear.sag));
            seconds += DT;
            assert!(seconds < 5.0, "never comes to rest: {drops:?}");
        }
        (landed, deepest, seconds)
    }

    #[test]
    fn every_new_part_lands_once_and_the_car_comes_to_rest() {
        for shell in Shell::ALL {
            let build = Loadout::stock(shell);
            let mut drops = Drops::default();
            assert!(drops.start(&build).is_empty(), "the first car just stands");
            assert!(drops.is_still());
            for slot in [Slot::Primary, Slot::Secondary, Slot::Drivetrain] {
                let Some(other) = slot
                    .parts()
                    .into_iter()
                    .find(|p| p.misfit(shell).is_none() && Part::of(&build, slot) != *p)
                else {
                    // Tanks have one kind of track.
                    continue;
                };
                let next = Draft::new(build.clone()).with(other);
                assert_eq!(drops.start(&next), [slot]);
                let (landed, deepest, seconds) = settle(&mut drops, &next);
                assert_eq!(landed, [slot], "{shell:?}");
                assert!(
                    deepest > 0.01,
                    "{shell:?} {slot:?}: the springs felt nothing"
                );
                assert!(seconds < 1.6, "{shell:?} {slot:?} takes {seconds} s");
                drops.start(&build);
                settle(&mut drops, &build);
            }
        }
    }

    #[test]
    fn a_new_shell_comes_down_as_one_piece() {
        let mut drops = Drops::default();
        drops.start(&Loadout::stock(Shell::Dustmite));
        let next = Loadout::stock(Shell::Bulwark);
        assert_eq!(drops.start(&next), [Slot::Shell]);
        assert!(drops.place(next.shell.spec()).translation.y > TABLE_HEIGHT + 5.0);
        let (landed, ..) = settle(&mut drops, &next);
        assert_eq!(landed, [Slot::Shell]);
        let place = drops.place(next.shell.spec());
        assert!((place.translation.y - TABLE_HEIGHT).abs() < 1e-3);
        assert!(place.rotation.angle_between(Quat::IDENTITY) < 1e-3);
        let parts = drops.offsets();
        assert!((parts.wheels.scale - Vec3::ONE).length() < 1e-4);
        assert!(parts.primary.translation.length() < 1e-4);
    }

    #[test]
    fn a_weight_at_the_back_lowers_the_back() {
        let build = Loadout::stock(Shell::Brickhouse);
        let mut drops = Drops::default();
        drops.start(&build);
        drops.hit(build.shell.spec(), 3.0, 4.0);
        drops.step(&build, DT);
        assert!(drops.rear.sag > drops.front.sag);
        // Nose at -Z goes up.
        let nose = drops.place(build.shell.spec()).rotation * Vec3::NEG_Z;
        assert!(nose.y > 0.0);
        let wheels = drops.wheels(build.shell.spec());
        let spec = build.shell.spec();
        let back = (0..spec.wheels.len())
            .max_by(|a, b| spec.wheels[*a].pos.z.total_cmp(&spec.wheels[*b].pos.z))
            .unwrap();
        assert!(wheels.each[back].compression > 0.0);
    }
}
