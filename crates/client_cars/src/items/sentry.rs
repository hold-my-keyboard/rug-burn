//! A trailer that was left behind: folds down its legs, lifts its gun and looks around.
//!
//! The same model is towed by the truck (`vehicles` draws it there, folded up). Here it stands so
//! that its `Ground` node is on the position of the [`Sentry`].

use super::library::{ItemModel, ItemModels};
use super::tow::Towed;
use crate::vehicles::VehicleModel;
use asset_gen::prelude::*;
use asset_gen::weapons::WeaponPose;
use bevy::prelude::*;
use core_sim::combat::{DamageSource, Sentry};
use core_sim::fx::FxCue;
use core_sim::loadout::SecondaryWeapon;
use core_sim::vehicle::Vehicle;
use render_rt::prelude::*;

pub const FILE: &str = "weapons/sentry_trailer";
/// The `mount_scale` of the big rigs that tow it.
pub const SCALE: f32 = 1.25;
/// The simulation puts it down a little behind the truck, straight and at once. It is seen to roll
/// there from where it was towed, in this many seconds.
const GLIDE: f32 = 0.35;
/// It cannot have been towed further away than this.
const NEAR: f32 = 8.0;
/// Seconds until it stands and the gun is up. The simulation holds its fire for about as long.
const SETUP: f32 = 1.1;
/// How fast the drawn gun catches up with the simulated one, radians per second. Only matters at
/// the start: the gun was tied down facing the truck.
const CATCH_UP: f32 = 7.0;
/// Seconds a barrel needs to slide forward again.
const RECOIL: f32 = 0.09;
/// Radar turns, radians per second.
const RADAR: f32 = 2.6;
/// It blinks when its time is nearly up, and folds up again at the very end.
const LAST_SECONDS: f32 = 5.0;
const FOLD: f32 = 0.8;

/// What the eye shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Eye {
    Watching,
    Target,
    Off,
}

impl Eye {
    fn of(sentry: &Sentry) -> Self {
        let blink = sentry.time_left < LAST_SECONDS && (sentry.time_left * 5.0) as i32 % 2 == 0;
        if sentry.disabled > 0.0 || blink {
            Self::Off
        } else if sentry.target.is_some() {
            Self::Target
        } else {
            Self::Watching
        }
    }

    fn surface(self) -> Surface {
        match self {
            Self::Watching => Surface::tinted(SurfaceKind::ColorGlow, [0xff, 0xb0, 0x2a]),
            Self::Target => Surface::tinted(SurfaceKind::ColorGlow, [0xff, 0x2a, 0x1a]),
            Self::Off => Surface::tinted(SurfaceKind::ColorPlastic, [0x2a, 0x08, 0x06]),
        }
    }
}

/// The model of a dropped trailer.
#[derive(Component)]
pub struct SentryView {
    root: Entity,
    /// Where the model was towed, seen from where it stands.
    towed: Option<Transform>,
    /// How it is drawn at the moment.
    pub pose: WeaponPose,
    /// One per node of the model.
    nodes: Vec<Entity>,
    lens: Option<Entity>,
    eye: Eye,
    age: f32,
}

/// Where the model hangs below its sentry: on its wheels, in the size it has behind the truck.
pub fn seat(item: &ItemModel) -> Transform {
    let data = &item.model.data;
    let ground = data
        .find("Ground")
        .map_or(Vec3::ZERO, |i| data.global(i).translation);
    Transform::from_translation(-ground * SCALE).with_scale(Vec3::splat(SCALE))
}

pub fn dress(
    mut commands: Commands,
    bare: Query<(Entity, &Sentry, &Transform), Without<SentryView>>,
    trucks: Query<(&Vehicle, &VehicleModel, &Transform, &Towed)>,
    models: Res<ItemModels>,
    mut surfaces: Surfaces,
) {
    if bare.is_empty() {
        return;
    }
    let Some(item) = models.get(FILE) else {
        return;
    };
    let data = &item.model.data;
    let seat = seat(&item);
    for (entity, sentry, place) in &bare {
        let towed = trucks
            .iter()
            .find(|(vehicle, ..)| vehicle.slot == sentry.owner)
            .map(|(_, model, truck, towed)| towed.model(truck, model.0.shell))
            .filter(|at| at.translation.distance(place.translation) < NEAR)
            .map(|at| Transform {
                translation: place.rotation.inverse() * (at.translation - place.translation),
                rotation: place.rotation.inverse() * at.rotation,
                scale: at.scale,
            });
        commands.entity(entity).insert(Visibility::default());
        let root = commands
            .spawn((
                Name::new("Sentry model"),
                ChildOf(entity),
                towed.unwrap_or(seat),
                Visibility::default(),
            ))
            .id();
        // `Base` is the hitch plate: it stays on the truck. The eye changes its colour, so it gets
        // an entity we know.
        let nodes = item.spawn(&mut commands, &mut surfaces, root, |name| {
            name != "Base" && name != "Glow_0"
        });
        let eye = Eye::of(sentry);
        let lens = data.find("Glow_0").and_then(|node| {
            let part = item.parts[node].first()?;
            let look = surfaces.get(eye.surface());
            let bundle = (
                ChildOf(nodes[node]),
                part.visual(&look),
                Transform::default(),
            );
            Some(commands.spawn(bundle).id())
        });
        commands.entity(entity).insert(SentryView {
            root,
            towed,
            pose: WeaponPose::default(),
            nodes,
            lens,
            eye,
            age: 0.0,
        });
    }
}

pub fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut cues: MessageReader<FxCue>,
    mut views: Query<(&Sentry, &mut SentryView)>,
    mut transforms: Query<&mut Transform>,
    models: Res<ItemModels>,
    mut surfaces: Surfaces,
) {
    let mut shooters = Vec::new();
    for cue in cues.read() {
        if let FxCue::Fired { slot, weapon, .. } = cue
            && *weapon == DamageSource::Secondary(SecondaryWeapon::SentryTrailer)
        {
            shooters.push(*slot);
        }
    }
    let Some(item) = models.get(FILE) else {
        return;
    };
    let step = time.delta_secs();
    let seat = seat(&item);
    for (sentry, mut view) in &mut views {
        view.age += step;
        if let Some(towed) = view.towed {
            let done = view.age >= GLIDE;
            if let Ok(mut root) = transforms.get_mut(view.root) {
                *root = if done {
                    seat
                } else {
                    glide(&towed, &seat, view.age / GLIDE)
                };
            }
            if done {
                view.towed = None;
            }
        }
        let catch_up = CATCH_UP * step;
        let old = view.pose;
        let pose = WeaponPose {
            yaw: turn_towards(old.yaw, sentry.yaw, catch_up),
            pitch: old.pitch + (sentry.pitch - old.pitch).clamp(-catch_up, catch_up),
            recoil: if shooters.contains(&sentry.owner) {
                1.0
            } else {
                (old.recoil - step / RECOIL).max(0.0)
            },
            spin: if sentry.disabled > 0.0 {
                old.spin
            } else {
                old.spin + RADAR * step
            },
            open: unfolded(view.age, sentry.time_left),
            ..default()
        };
        view.pose = pose;
        for (node, _) in item.model.moving() {
            if let Ok(mut transform) = transforms.get_mut(view.nodes[node]) {
                transform.set_if_neq(item.model.local(node, &pose));
            }
        }
        let eye = Eye::of(sentry);
        if eye != view.eye {
            view.eye = eye;
            let part = item.model.data.find("Glow_0").map(|n| &item.parts[n]);
            if let (Some(lens), Some(part)) = (view.lens, part.and_then(|p| p.first())) {
                let look = surfaces.get(eye.surface());
                commands.entity(lens).insert(part.visual(&look));
            }
        }
    }
}

/// Between two places, `t` from 0 to 1, slowly at both ends.
fn glide(from: &Transform, to: &Transform, t: f32) -> Transform {
    let t = t * t * (3.0 - 2.0 * t);
    Transform {
        translation: from.translation.lerp(to.translation, t),
        rotation: from.rotation.slerp(to.rotation, t),
        scale: from.scale.lerp(to.scale, t),
    }
}

/// How far legs and mast are out, `age` seconds after the drop and `left` seconds before the end.
fn unfolded(age: f32, left: f32) -> f32 {
    let t = (age / SETUP).min(left / FOLD).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn turn_towards(from: f32, to: f32, step: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let way = (to - from + PI).rem_euclid(TAU) - PI;
    from + way.clamp(-step, step)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turns_the_short_way() {
        assert!((turn_towards(3.0, -3.0, 0.1) - 3.1).abs() < 1e-5);
        assert!((turn_towards(0.2, 0.0, 0.5)).abs() < 1e-6);
    }

    #[test]
    fn unfolds_stays_and_folds_up_at_the_end() {
        assert_eq!(unfolded(0.0, 30.0), 0.0);
        assert!((unfolded(SETUP / 2.0, 30.0) - 0.5).abs() < 1e-5);
        assert_eq!(unfolded(10.0, 20.0), 1.0);
        assert!((unfolded(29.0, FOLD / 2.0) - 0.5).abs() < 1e-5);
        assert_eq!(unfolded(30.0, 0.0), 0.0);
    }

    #[test]
    fn the_eye_goes_dark_when_disabled_and_blinks_at_the_end() {
        let mut sentry = Sentry {
            power: 1.0,
            owner: core_sim::vehicle::SlotId(1),
            time_left: 30.0,
            yaw: 0.0,
            pitch: 0.0,
            cooldown: 0.0,
            target: None,
            disabled: 0.0,
        };
        assert_eq!(Eye::of(&sentry), Eye::Watching);
        sentry.target = Some(core_sim::vehicle::SlotId(2));
        assert_eq!(Eye::of(&sentry), Eye::Target);
        sentry.disabled = 1.0;
        assert_eq!(Eye::of(&sentry), Eye::Off);
        sentry.disabled = 0.0;
        let blinks = (0..40)
            .map(|k| {
                Eye::of(&Sentry {
                    time_left: k as f32 * 0.1,
                    ..sentry
                })
            })
            .filter(|eye| *eye == Eye::Off)
            .count();
        assert!((10..30).contains(&blinks));
    }
}
