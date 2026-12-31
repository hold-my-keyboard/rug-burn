//! What is left of a vehicle: a burnt-out shell that the blast throws into the air, that tumbles, lies
//! there smouldering, and goes after a while.
//!
//! The simulation takes a vehicle away in the tick it is wrecked. So this module remembers what every
//! vehicle looked like in the last frame, and the wreck carries on where the vehicle was. A wreck is a
//! [`VehicleModel`] like any other; the other systems of this folder look for [`Wreck`] where it makes
//! a difference. It touches nothing but the room, so it is the same game with or without it.

use super::VehicleModel;
use super::pose::Motion;
use super::rig::Rig;
use super::spring::{flicker, ramp};
use avian3d::prelude::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use client_base::state::AppState;
use core_sim::layers::debris_layers;
use core_sim::prelude::*;
use core_sim::vehicle::hull_shapes;

/// Seconds a wreck lies around, and seconds it takes to go.
const LIES: f32 = 9.0;
const GOES: f32 = 0.4;
/// Wrecks at the same time. The oldest makes room.
const MOST: usize = 8;
/// Seconds until the flames are out. Smoke stays.
const FLAMES: f32 = 5.0;
/// What the blast adds: speed upwards in units/s, and tumbling in radians/s.
const LIFT: f32 = 19.0;
const TUMBLE: f32 = 4.2;
/// Share of its speed a vehicle keeps when it blows up.
const KEEPS: f32 = 0.7;
/// Height of a flattened vehicle against its real one.
const PANCAKE: f32 = 0.24;
/// Speed of the parts that the blast tears off.
const BLAST: f32 = 24.0;

/// The burnt-out shell of a vehicle.
#[derive(Component, Clone, Debug)]
pub struct Wreck {
    /// Who drove it.
    pub slot: SlotId,
    /// Seconds since the blast.
    pub age: f32,
    /// Stamped flat, and stays it.
    pub flat: bool,
    /// Parts that fly off as soon as the wreck is on the screen, and how fast.
    pub(super) sheds: Vec<(PartId, Vec3)>,
}

impl Wreck {
    /// For a display model: burnt, with everything still on it.
    pub fn on_show() -> Self {
        Self {
            slot: SlotId(0),
            age: 0.0,
            flat: false,
            sheds: Vec::new(),
        }
    }

    /// How much still burns, 0..1.
    pub fn fire(&self) -> f32 {
        1.0 - ramp(self.age / FLAMES)
    }
}

/// How a vehicle looked in the last frame.
struct Seen {
    loadout: Loadout,
    at: Transform,
    velocity: Vec3,
    turning: Vec3,
    wheels: Wheels,
    turret: Turret,
    parts: Parts,
}

/// Every vehicle of the match as it was in the last frame.
#[derive(Resource, Default)]
pub struct LastSeen(HashMap<SlotId, Seen>);

type SeenSource = (
    &'static Vehicle,
    &'static VehicleModel,
    &'static Transform,
    &'static Motion,
    Option<&'static Wheels>,
    Option<&'static Turret>,
    Option<&'static Parts>,
);

/// Takes the picture of this frame. Runs after [`rise`], which needs the one before.
pub fn remember(cars: Query<SeenSource, With<Rig>>, mut seen: ResMut<LastSeen>) {
    seen.0.clear();
    for (vehicle, model, at, motion, wheels, turret, parts) in &cars {
        seen.0.insert(
            vehicle.slot,
            Seen {
                loadout: model.0.clone(),
                at: *at,
                velocity: motion.velocity,
                turning: Vec3::Y * motion.yaw_rate,
                wheels: wheels.copied().unwrap_or_default(),
                turret: turret.copied().unwrap_or_default(),
                parts: parts.copied().unwrap_or_default(),
            },
        );
    }
}

/// Turns every wrecked vehicle into its wreck.
pub fn rise(
    mut commands: Commands,
    mut cues: MessageReader<FxCue>,
    mut seen: ResMut<LastSeen>,
    wrecks: Query<(Entity, &Wreck)>,
    time: Res<Time>,
) {
    let mut fresh = 0;
    for cue in cues.read() {
        let FxCue::Wrecked { slot, source, .. } = cue else {
            continue;
        };
        let Some(seen) = seen.0.remove(slot) else {
            continue;
        };
        fresh += 1;
        let dice = Dice(time.elapsed_secs(), u32::from(slot.0));
        commands.spawn(wreck(*slot, seen, *source == DamageSource::Crush, dice));
    }
    let count = wrecks.iter().count() + fresh;
    if fresh > 0 && count > MOST {
        let mut old: Vec<_> = wrecks.iter().collect();
        old.sort_by(|a, b| b.1.age.total_cmp(&a.1.age));
        for (entity, _) in old.into_iter().take(count - MOST) {
            commands.entity(entity).despawn();
        }
    }
}

/// Numbers that differ from wreck to wreck.
#[derive(Clone, Copy)]
struct Dice(f32, u32);

impl Dice {
    /// -1 to 1.
    fn roll(self, n: u32) -> f32 {
        flicker(self.0, 60.0, self.1 * 16 + n) * 2.0 - 1.0
    }
}

/// The collision shape of a wreck: the hull standing on its wheels, or a slab.
fn body(spec: &ShellSpec, flat: bool) -> Collider {
    let shapes = if flat {
        let size = spec.size;
        let height = size.y * PANCAKE;
        let slab = Collider::cuboid(size.x, height, size.z);
        vec![(Vec3::Y * height / 2.0, Quat::IDENTITY, slab)]
    } else {
        let wheels = spec.wheels.iter().filter(|w| w.radius > 0.0);
        let wheels = wheels.map(|w| (w.pos, Quat::IDENTITY, Collider::sphere(w.radius)));
        wheels.chain(hull_shapes(spec)).collect()
    };
    Collider::compound(shapes)
}

fn wreck(slot: SlotId, seen: Seen, flat: bool, dice: Dice) -> impl Bundle {
    let spec = seen.loadout.shell.spec();
    // Something that was stamped flat stays where it is.
    let throw = if flat { 0.0 } else { 1.0 };
    let lift = LIFT * (1.0 + 0.2 * dice.roll(0)) * throw;
    let tumble = seen.at.rotation * Vec3::new(dice.roll(1), 0.35 * dice.roll(2), dice.roll(3));
    let body = body(spec, flat);
    let sheds = [
        PartId::Hood,
        PartId::Topside,
        PartId::HubFrontLeft,
        PartId::HubRearRight,
        PartId::FrontBumper,
    ];
    let sheds = sheds
        .into_iter()
        .enumerate()
        // The hood always flies, the others when the dice say so.
        .filter(|(i, part)| {
            !seen.parts.is_lost(*part) && (*i == 0 || dice.roll(7) * dice.roll(8 + *i as u32) > 0.0)
        })
        .map(|(i, part)| {
            let i = i as u32 * 2 + 20;
            let sideways = Vec3::new(dice.roll(i), 0.0, dice.roll(i + 1)) * 0.6;
            (
                part,
                (Vec3::Y + sideways) * BLAST * if flat { 0.5 } else { 1.0 },
            )
        })
        .collect();
    let mut wheels = seen.wheels;
    for wheel in &mut wheels.each {
        wheel.spin_speed = 0.0;
    }
    (
        Name::new(format!("Wreck of {}", spec.name)),
        Wreck {
            slot,
            age: 0.0,
            flat,
            sheds,
        },
        VehicleModel(seen.loadout),
        seen.at,
        (
            wheels,
            Turret {
                // The gun hangs.
                pitch: seen.turret.pitch - 0.25,
                ..seen.turret
            },
            seen.parts,
            Health {
                current: 0.0,
                max: 1.0,
            },
        ),
        (
            RigidBody::Dynamic,
            body,
            debris_layers(),
            LinearVelocity(seen.velocity * KEEPS + Vec3::Y * lift),
            AngularVelocity(seen.turning + tumble * TUMBLE * throw),
            Friction::new(0.6),
            Restitution::new(0.25),
            AngularDamping(0.8),
        ),
        DespawnOnExit(AppState::Match),
    )
}

/// Wrecks grow old, shrink away and are gone.
pub fn decay(
    mut commands: Commands,
    time: Res<Time>,
    mut wrecks: Query<(Entity, &mut Wreck, &mut Transform)>,
) {
    for (entity, mut wreck, mut at) in &mut wrecks {
        let before = wreck.age;
        wreck.age += time.delta_secs();
        if wreck.age > LIES + GOES {
            commands.entity(entity).despawn();
        } else if wreck.age > LIES {
            if before <= LIES {
                commands
                    .entity(entity)
                    .remove::<(RigidBody, Collider, LinearVelocity, AngularVelocity)>();
            }
            at.scale = Vec3::splat(1.0 - ramp((wreck.age - LIES) / GOES) * 0.98);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(shell: Shell) -> Seen {
        Seen {
            loadout: Loadout::stock(shell),
            at: Transform::from_xyz(5.0, 0.0, 2.0),
            velocity: Vec3::X * 40.0,
            turning: Vec3::ZERO,
            wheels: Wheels::default(),
            turret: Turret::default(),
            parts: Parts::default(),
        }
    }

    fn world(cue: FxCue) -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_message::<FxCue>()
            .insert_resource(LastSeen(
                [(SlotId(2), seen(Shell::Brickhouse))].into_iter().collect(),
            ))
            .add_systems(Update, rise);
        app.world_mut().write_message(cue);
        app.update();
        app
    }

    fn wrecked(slot: u8, source: DamageSource) -> FxCue {
        FxCue::Wrecked {
            slot: SlotId(slot),
            by: None,
            source,
            point: Vec3::ZERO,
        }
    }

    #[test]
    fn every_shell_leaves_a_wreck_that_can_lie_around() {
        for shell in Shell::ALL {
            for flat in [false, true] {
                let size = body(shell.spec(), flat)
                    .aabb(Vec3::ZERO, Quat::IDENTITY, 0.0)
                    .size();
                assert!(size.min_element() > 0.1, "{shell:?}, flat {flat}: {size}");
            }
        }
    }

    #[test]
    fn a_wreck_goes_on_where_the_car_was() {
        let mut app = world(wrecked(2, DamageSource::Fire));
        let mut wrecks = app
            .world_mut()
            .query::<(&Wreck, &Transform, &LinearVelocity)>();
        let (wreck, at, velocity) = wrecks.single(app.world()).unwrap();
        assert_eq!(wreck.slot, SlotId(2));
        assert_eq!(at.translation, Vec3::new(5.0, 0.0, 2.0));
        assert!(velocity.x > 20.0 && velocity.y > 10.0, "{velocity:?}");
        assert!(wreck.sheds.iter().any(|(part, _)| *part == PartId::Hood));
    }

    #[test]
    fn a_stamped_car_stays_flat_on_the_ground() {
        let mut app = world(wrecked(2, DamageSource::Crush));
        let mut wrecks = app.world_mut().query::<(&Wreck, &LinearVelocity)>();
        let (wreck, velocity) = wrecks.single(app.world()).unwrap();
        assert!(wreck.flat && velocity.y == 0.0);
    }

    #[test]
    fn nobody_leaves_a_wreck_without_having_been_there() {
        let mut app = world(wrecked(9, DamageSource::Fire));
        let mut wrecks = app.world_mut().query::<&Wreck>();
        assert_eq!(wrecks.iter(app.world()).count(), 0);
    }
}
