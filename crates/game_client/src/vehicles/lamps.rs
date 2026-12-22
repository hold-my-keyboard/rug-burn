//! The lamps of a vehicle: beams that light the room, and lenses that shine, blink, flicker and glow
//! with heat.

use super::model::{Lamp, ModelAsset};
use super::pose::Motion;
use super::rig::{Instance, Rig, RigPart};
use super::spring::{flicker, follow};
use super::suspension::inverse;
use super::wreck::Wreck;
use crate::input::{Action, Controls, Grip};
use asset_gen::weapons::{WeaponNode, WeaponPose};
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::layers::Layer;
use core_sim::prelude::*;
use leafwing_input_manager::prelude::ActionState;
use render_rt::prelude::*;
use render_rt::volumetrics::HazeFrom;
use std::f32::consts::PI;

/// One cone of light of a headlight.
struct Beam {
    /// Strength in the middle, in candela of a world measured in centimetres (see `docs/RENDERING.md`).
    candela: f32,
    /// Half the opening angle in radians: where it ends, and where it begins to fade.
    edge: f32,
    core: f32,
    /// How far each lamp looks to its own side, in radians.
    splay: f32,
    /// The middle of the cone meets the floor this far ahead, in units.
    aim: f32,
    range: f32,
}

// A floor that is lit at a flat angle gets darker with the third power of the distance. So the beam that
// reaches far is narrow and strong and begins where the short one ends. Together they light the floor about
// evenly from 5 to 25 units ahead, and a car 60 units ahead as brightly as daylight in the room does.
/// Shows walls and enemies far ahead.
const LONG: Beam = Beam {
    candela: 5.0e6,
    edge: 0.17,
    core: 0.01,
    splay: 0.05,
    aim: 60.0,
    range: 320.0,
};
/// Lights the floor in front of the car.
const SHORT: Beam = Beam {
    candela: 2.0e5,
    edge: 0.42,
    core: 0.05,
    splay: 0.14,
    aim: 12.0,
    range: 90.0,
};
/// The light comes from this much above the lens, in units. The lamps of a toy car are so low that they
/// would only graze the floor. The glow in the dusty air starts at the lens all the same, see [`glass`].
const RAISED: f32 = 1.5;
/// Something nearer than this, in units, dims the long beam, down to a share of it. Without that every
/// wall and every car in front would be a white spot.
const CLEAR: f32 = 45.0;
const LEAST: f32 = 0.02;
/// Where it looks for that: ahead and a little to both sides, and slightly upwards, or the floor would count
/// as soon as the nose dips. Slopes against the direction of travel.
const LOOKS: [f32; 3] = [-0.12, 0.0, 0.12];
const LOOKS_UP: f32 = 0.03;
/// Size of the bulb, for soft shadows.
const BULB: f32 = 0.12;
const BEAM_COLOR: Color = Color::srgb(1.0, 0.95, 0.86);

/// The sensor for darkness: something overhead in most of these directions within `COVER` units.
const FEELERS: [Vec3; 5] = [
    Vec3::Y,
    Vec3::new(1.0, 1.0, 0.0),
    Vec3::new(-1.0, 1.0, 0.0),
    Vec3::new(0.0, 1.0, 1.0),
    Vec3::new(0.0, 1.0, -1.0),
];
const COVER: f32 = 110.0;
/// Seconds between two looks.
const LOOK_EVERY: f32 = 0.25;
/// With less sunlight than this (lux) in the scene it is night everywhere.
const NIGHT: f32 = 300.0;

/// Deceleration that counts as braking when we cannot see the pedal, units/s².
const BRAKING: f32 = 45.0;
/// Glow of a tail lamp that is only on, and of one that brakes.
const TAIL: f32 = 0.35;
const BRAKE: f32 = 1.5;
/// Glow of a headlight in daylight, where a lens at full power would only blind the camera.
const BY_DAY: f32 = 0.33;
/// Temperature of an exhaust while the boost burns, and how fast it cools: about two seconds.
const ROCKET: f32 = 0.8;
const COOLING: f32 = 1.3;

/// What the headlights are told to do. Put it next to a `VehicleModel`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
pub enum Headlights {
    /// On where it is dark.
    #[default]
    Auto,
    On,
    Off,
}

impl Headlights {
    fn next(self) -> Self {
        match self {
            Self::Auto => Self::On,
            Self::On => Self::Off,
            Self::Off => Self::Auto,
        }
    }
}

/// The headlight switch in the player's own car.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnHeadlights(pub Headlights);

/// The state of the lamps of one rig.
#[derive(Debug, Default)]
pub struct Lamps {
    /// The spot lights, and whether each is a long beam.
    beams: Vec<(Entity, bool)>,
    lenses: Vec<Lens>,
    /// It is dark around the car, and how long until it looks again.
    dark: bool,
    look_in: f32,
    /// How much of the long beam the way ahead allows, and how much there is right now.
    clear: f32,
    long: f32,
    /// Brightness right now, 0..1.
    head: f32,
    brake: f32,
    reverse: f32,
    boost: f32,
    /// 1 when it is dark around the car.
    night: f32,
    /// Temperature of the exhaust, 0..1.
    exhaust: f32,
}

/// A piece of glowing surface whose brightness changes.
#[derive(Debug)]
struct Lens {
    entity: Entity,
    source: Source,
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Body(Lamp),
    /// Node of the main weapon.
    Primary(usize),
    /// Node of the tactical item.
    Secondary(usize),
}

/// Lights the lamps of a new rig need.
pub fn spawn_lamps(
    commands: &mut Commands,
    loadout: &Loadout,
    chassis: Entity,
    body: &Instance,
    [gear, primary, secondary]: [&Instance; 3],
) -> Lamps {
    let spec = loadout.shell.spec();
    let item = item_boxes(loadout, &secondary.model);
    // Light starts in front of everything that hangs on the nose, or it would only light that.
    let nose = nose(spec, &item) - 0.1;
    let mut beams = Vec::new();
    for at in spec.headlights {
        let glass = glass(at, &item);
        for (beam, long) in [(&LONG, true), (&SHORT, false)] {
            let from = Vec3::new(at.x, at.y + RAISED, at.z.min(nose));
            let outwards = Quat::from_rotation_y(-at.x.signum() * beam.splay);
            let down = Quat::from_rotation_x(-(from.y / beam.aim).atan());
            let light = SpotLight {
                color: BEAM_COLOR,
                intensity: 0.0,
                range: beam.range,
                radius: BULB,
                outer_angle: beam.edge,
                inner_angle: beam.core,
                ..default()
            };
            let place = Transform::from_translation(from).with_rotation(outwards * down);
            let beam = commands.spawn((
                RigPart,
                ChildOf(chassis),
                light,
                place,
                HazeFrom(inverse(&place).transform_point(glass)),
                Visibility::Hidden,
            ));
            beams.push((beam.id(), long));
        }
    }
    let mut lenses = Vec::new();
    let mut add = |instance: &Instance, source: &dyn Fn(usize, usize) -> Option<Source>| {
        for (index, node) in instance.nodes.iter().enumerate() {
            for visual in &node.visuals {
                if let Some(source) = source(index, visual.group) {
                    commands.entity(visual.entity).insert(Glow::OFF);
                    lenses.push(Lens {
                        entity: visual.entity,
                        source,
                    });
                }
            }
        }
    };
    add(body, &|node, group| {
        body.model.nodes[node].groups[group].lamp.map(Source::Body)
    });
    add(gear, &|node, group| {
        let kind = gear.model.nodes[node].groups[group].surface.kind;
        kind.is_emissive().then_some(Source::Body(Lamp::Neon))
    });
    add(primary, &|node, group| {
        changes(&primary.model, node, group).then_some(Source::Primary(node))
    });
    add(secondary, &|node, group| {
        changes(&secondary.model, node, group).then_some(Source::Secondary(node))
    });
    Lamps {
        beams,
        lenses,
        clear: 1.0,
        long: 1.0,
        ..default()
    }
}

/// The boxes, lowest and highest corner, around the pieces of the tactical item on its car.
fn item_boxes(loadout: &Loadout, item: &ModelAsset) -> Vec<(Vec3, Vec3)> {
    let mount = Transform::from_translation(loadout.secondary.mount(loadout.shell))
        .with_scale(Vec3::splat(loadout.shell.spec().mount_scale));
    let mounted = item.nodes.iter().filter(|n| !n.groups.is_empty());
    let boxes = mounted.map(|node| {
        let at = mount * node.rest_global;
        let (lo, hi) = node.bounds;
        let corners = (0..8).map(|i: u32| {
            let pick = |bit: u32, a: f32, b: f32| if i & bit == 0 { a } else { b };
            at.transform_point(Vec3::new(
                pick(1, lo.x, hi.x),
                pick(2, lo.y, hi.y),
                pick(4, lo.z, hi.z),
            ))
        });
        corners.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)))
    });
    boxes.collect()
}

/// The foremost point of a car, with what is mounted there.
fn nose(spec: &ShellSpec, item: &[(Vec3, Vec3)]) -> f32 {
    let ends = item.iter().map(|(lo, _)| lo.z);
    ends.fold(-spec.size.z / 2.0, f32::min)
}

/// Where the light of a lamp comes out: at its lens, or in front of what is bolted on before it.
fn glass(lamp: Vec3, item: &[(Vec3, Vec3)]) -> Vec3 {
    let covers = |(lo, hi): &&(Vec3, Vec3)| {
        (lo.x..=hi.x).contains(&lamp.x) && (lo.y..=hi.y).contains(&lamp.y)
    };
    let front = item.iter().filter(covers).map(|(lo, _)| lo.z);
    lamp.with_z(front.fold(lamp.z, f32::min))
}

/// Whether the glow of a part of a weapon changes with what the weapon does.
fn changes(model: &ModelAsset, node: usize, group: usize) -> bool {
    let job = model.weapon.as_ref().map(|w| w.jobs[node]);
    let lit = matches!(
        job,
        Some(WeaponNode::Glow(_) | WeaponNode::Hot | WeaponNode::Beacon(_))
    );
    lit && model.nodes[node].groups[group].surface.kind.is_emissive()
}

/// The headlight key of the player goes round: automatic, on, off.
pub fn switch(
    controls: Query<&ActionState<Action>, With<Controls>>,
    grip: Option<Res<Grip>>,
    mut own: ResMut<OwnHeadlights>,
) {
    let pressed = |actions: &ActionState<Action>| {
        grip.as_ref()
            .is_some_and(|g| g.just_pressed(actions, Action::Headlights))
    };
    if controls.iter().any(pressed) {
        own.0 = own.0.next();
    }
}

/// Finds out which cars are in the dark: under the bed, in the closet, or anywhere at night.
pub fn sense_dark(
    time: Res<Time>,
    space: SpatialQuery,
    suns: Query<&DirectionalLight>,
    mut cars: Query<(Entity, &GlobalTransform, &mut Rig), With<Vehicle>>,
) {
    let night = suns.iter().map(|s| s.illuminance).sum::<f32>() < NIGHT;
    let filter = SpatialQueryFilter::from_mask(Layer::World);
    for (car, at, mut rig) in &mut cars {
        let spec = rig.loadout.shell.spec();
        let height = spec.size.y;
        let lamps = &mut rig.lamps;
        lamps.look_in -= time.delta_secs();
        if lamps.look_in > 0.0 {
            continue;
        }
        // Not everybody in the same frame.
        lamps.look_in =
            LOOK_EVERY * (0.8 + 0.4 * flicker(time.elapsed_secs(), 60.0, car.index_u32()));
        let from = at.translation() + Vec3::Y * height;
        let covered = FEELERS
            .iter()
            .filter_map(|d| Dir3::new(*d).ok())
            .filter(|d| space.cast_ray(from, *d, COVER, true, &filter).is_some())
            .count();
        lamps.dark = night || covered >= 4 || (lamps.dark && covered == 3);
        let ahead = SpatialQueryFilter::from_mask([Layer::World, Layer::Prop, Layer::Vehicle])
            .with_excluded_entities([car]);
        // From the height of the lamps: from its roof a crawler would look over a buggy.
        let low = spec.headlights.iter().map(|l| l.y).fold(height, f32::min);
        let eye = at.translation() + Vec3::Y * low;
        let free = LOOKS
            .iter()
            .filter_map(|side| {
                let way = *at.forward() + *at.right() * *side + Vec3::Y * LOOKS_UP;
                let hit = space.cast_ray(eye, Dir3::new(way).ok()?, CLEAR, true, &ahead)?;
                Some(hit.distance / CLEAR)
            })
            .fold(1.0, f32::min);
        lamps.clear = (free * free).max(LEAST);
    }
}

type LampSource = (
    Option<&'static Headlights>,
    Option<&'static DriveInput>,
    Option<&'static VehicleState>,
    Option<&'static Health>,
    Option<&'static Status>,
    Option<&'static Wreck>,
    Has<Simulated>,
    Has<LocalVehicle>,
);

/// Sets the brightness of every lamp.
pub fn shine(
    time: Res<Time>,
    own: Res<OwnHeadlights>,
    mut cars: Query<(&mut Rig, &Motion, LampSource)>,
    mut lights: Query<(&mut SpotLight, &mut Visibility), With<RigPart>>,
    mut glows: Query<&mut Glow, With<RigPart>>,
) {
    let dt = time.delta_secs().min(0.1);
    if dt <= 0.0 {
        return;
    }
    for (mut rig, motion, source) in &mut cars {
        let (switch, input, state, health, status, wreck, simulated, local) = source;
        let switch = if local {
            own.0
        } else {
            switch.copied().unwrap_or_default()
        };
        // The pedals of other players in a network game are not known; their motion is.
        let pedal = input.filter(|_| simulated);
        let (braking, reversing) = pedals(pedal, motion);

        let seed = rig.root.index_u32();
        let emp = status.map_or(0.0, |s| s.emp);
        let weak = health.map_or(1.0, Health::share) < 0.22;
        let power = match wreck {
            Some(_) => 0.0,
            None => supply(emp, weak, motion.clock, seed),
        };
        let Rig {
            lamps,
            gun_pose,
            item_pose,
            primary,
            secondary,
            ..
        } = &mut *rig;
        let on = match switch {
            Headlights::Auto => lamps.dark,
            Headlights::On => true,
            Headlights::Off => false,
        };
        let ease = |now: &mut f32, target: bool| {
            *now += (f32::from(target) - *now) * follow(28.0, dt);
            if (*now - f32::from(target)).abs() < 0.01 {
                *now = f32::from(target);
            }
        };
        ease(&mut lamps.head, on);
        ease(&mut lamps.brake, braking);
        ease(&mut lamps.reverse, reversing);

        let dark = lamps.dark;
        ease(&mut lamps.night, dark);
        let head = lamps.head * power;
        let headlamp = head * BY_DAY.lerp(1.0, lamps.night);
        lamps.long += (lamps.clear - lamps.long) * follow(9.0, dt);
        for (beam, long) in &lamps.beams {
            let Ok((mut light, mut visibility)) = lights.get_mut(*beam) else {
                continue;
            };
            let candela = if *long {
                LONG.candela * lamps.long
            } else {
                SHORT.candela
            };
            // A lamp of Bevy shares its lumens out over a whole sphere, however narrow its cone is.
            let lumens = head * candela * 4.0 * PI;
            if light.intensity != lumens {
                light.intensity = lumens;
            }
            visibility.set_if_neq(if head > 0.0 {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        }

        let blink = motion.clock.fract() < 0.5;
        let boosting = state.is_some_and(|s| s.boosting);
        ease(&mut lamps.boost, boosting);
        let heat = state.map_or(0.0, |s| s.heat * s.heat);
        let flame = if boosting { heat.max(ROCKET) } else { heat };
        let pace = if flame > lamps.exhaust { 5.0 } else { COOLING };
        lamps.exhaust += (flame - lamps.exhaust) * follow(pace, dt);
        let heat = wreck.map_or(lamps.exhaust, Wreck::fire);
        let weapon = |instance: &Instance, node: usize, pose: &WeaponPose| {
            let weapon = instance.model.weapon.as_ref()?;
            Some(match weapon.jobs[node] {
                WeaponNode::Beacon(n) => f32::from(blink == (n % 2 == 0)) * power,
                _ => weapon.glow(node, pose)?,
            })
        };
        let level = |source: Source| match source {
            Source::Body(lamp) => Some(match lamp {
                Lamp::Head => headlamp,
                Lamp::Reverse => lamps.reverse * power,
                Lamp::Tail => (lamps.head * TAIL).max(lamps.brake * BRAKE) * power,
                Lamp::Marker => lamps.head * power,
                Lamp::Beacon => f32::from(blink) * power,
                Lamp::Hot => heat,
                Lamp::Neon => (1.0 + lamps.boost) * power,
            }),
            Source::Primary(node) => weapon(primary, node, gun_pose),
            Source::Secondary(node) => weapon(secondary, node, item_pose),
        };
        for lens in &lamps.lenses {
            if let Ok(mut glow) = glows.get_mut(lens.entity) {
                glow.set_if_neq(Glow(level(lens.source).unwrap_or(1.0)));
            }
        }
    }
}

/// Whether the brake lamps and the reversing lamps are on.
fn pedals(input: Option<&DriveInput>, motion: &Motion) -> (bool, bool) {
    let rolling = motion.speed.abs() > 3.0;
    match input {
        Some(input) => {
            let against = input.throttle * motion.speed.signum() < -0.1 && rolling;
            let backwards = motion.speed < -2.0 || (input.throttle < -0.1 && motion.speed < 2.0);
            ((against || input.handbrake), backwards)
        }
        None => {
            let slowing = motion.accel.z * motion.speed.signum();
            (rolling && slowing > BRAKING, motion.speed < -2.0)
        }
    }
}

/// What the battery delivers: nothing but sparks during an EMP, drop-outs when badly damaged.
fn supply(emp: f32, weak: bool, clock: f32, seed: u32) -> f32 {
    let noise = flicker(clock, 22.0, seed);
    if emp > 0.0 {
        f32::from(noise > 0.72) * noise * 0.6
    } else if weak && flicker(clock, 1.3, seed + 1) > 0.6 && noise < 0.4 {
        0.15
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rolling(speed: f32, accel_z: f32) -> Motion {
        Motion {
            speed,
            accel: Vec3::Z * accel_z,
            ..default()
        }
    }

    #[test]
    fn brake_lamps_follow_the_pedal_and_otherwise_the_motion() {
        let press = |throttle: f32| DriveInput {
            throttle,
            ..default()
        };
        assert_eq!(
            pedals(Some(&press(1.0)), &rolling(50.0, 0.0)),
            (false, false)
        );
        assert_eq!(
            pedals(Some(&press(-1.0)), &rolling(50.0, 0.0)),
            (true, false)
        );
        assert_eq!(
            pedals(Some(&press(-1.0)), &rolling(0.0, 0.0)),
            (false, true)
        );
        assert_eq!(
            pedals(Some(&press(1.0)), &rolling(-20.0, 0.0)),
            (true, true)
        );
        // Slowing down pushes a car that drives towards -Z in the direction +Z.
        assert_eq!(pedals(None, &rolling(50.0, 90.0)), (true, false));
        assert_eq!(pedals(None, &rolling(50.0, -90.0)), (false, false));
        assert_eq!(pedals(None, &rolling(-20.0, -90.0)), (true, true));
    }

    #[test]
    fn light_comes_out_in_front_of_what_covers_the_lens() {
        let lamp = Vec3::new(1.0, 0.95, -3.6);
        assert_eq!(glass(lamp, &[]), lamp);
        let coil = (Vec3::new(-0.6, 0.4, -4.4), Vec3::new(0.6, 1.3, -3.7));
        let low = (Vec3::new(-1.6, 0.1, -4.5), Vec3::new(1.6, 0.9, -3.8));
        let tail = (Vec3::new(-1.5, 0.5, 3.0), Vec3::new(1.5, 1.5, 4.0));
        assert_eq!(glass(lamp, &[coil, low, tail]), lamp);
        let plow = (Vec3::new(-1.6, 0.1, -4.8), Vec3::new(1.6, 1.4, -3.7));
        assert_eq!(glass(lamp, &[coil, plow]), Vec3::new(1.0, 0.95, -4.8));
        // The light itself starts before all of it.
        let spec = Shell::Brickhouse.spec();
        assert_eq!(nose(spec, &[coil, plow, tail]), -4.8);
        assert_eq!(nose(spec, &[tail]), -spec.size.z / 2.0);
    }

    #[test]
    fn an_emp_takes_the_lights_out_but_for_sparks() {
        let mean = |emp: f32, weak: bool| {
            (0..600)
                .map(|i| supply(emp, weak, i as f32 / 60.0, 5))
                .sum::<f32>()
                / 600.0
        };
        assert_eq!(mean(0.0, false), 1.0);
        assert!(mean(1.0, false) < 0.3 && mean(1.0, false) > 0.02);
        assert!(mean(0.0, true) < 0.99 && mean(0.0, true) > 0.6);
    }
}
