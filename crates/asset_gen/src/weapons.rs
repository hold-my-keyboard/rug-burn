//! Weapon and projectile models (`assets/models/weapons`): what their nodes mean and how they move.
//!
//! A [`WeaponModel`] is a loaded `.glb` plus the job of every node. Whoever draws it makes one entity
//! per node, and every frame asks [`WeaponModel::local`] where the node is for a [`WeaponPose`]:
//!
//! ```no_run
//! # use asset_gen::weapons::{WeaponModel, WeaponPose};
//! # use core_sim::loadout::PrimaryWeapon;
//! let gun = WeaponModel::primary(PrimaryWeapon::NailGatling)?;
//! let pose = WeaponPose { pitch: 0.2, spin: 4.0, ..Default::default() };
//! for (node, _job) in gun.moving() {
//!     let transform = gun.local(node, &pose);
//! }
//! # Ok::<(), String>(())
//! ```
//!
//! Models are built at scale 1 with the origin at the mounting face; put them on a car with the
//! shell's `primary_mount` and `mount_scale`. Node names are listed in `docs/ART.md`.

use crate::assets_dir;
use crate::model::{ModelData, load_glb};
use bevy::prelude::*;
use core_sim::combat::ProjectileKind;
use core_sim::loadout::{PrimaryWeapon, SecondaryWeapon};

/// Radians a gauge needle turns from cold to overheated.
const NEEDLE_SWEEP: f32 = 4.4;
/// The next round shows up when the recoil has gone down to this, and starts this far behind.
const RELOAD_FROM: f32 = 0.45;
const RELOAD_WAY: f32 = 0.35;
/// How bright a rail coil stays while it is not charged.
const COIL_IDLE: f32 = 0.03;

/// What a weapon is doing right now, from the simulation's `Turret`, `PrimaryState`,
/// `SecondaryState` and `VehicleState`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeaponPose {
    /// Radians, positive turns left. Leave it at 0 on tanks: there the shell's own `Turret` turns
    /// and carries the weapon round.
    pub yaw: f32,
    /// Radians, positive looks up.
    pub pitch: f32,
    /// 1 right after a shot, falls to 0.
    pub recoil: f32,
    /// How far the spinning parts have turned, radians: [`WeaponModel::spin_speed`] added up.
    pub spin: f32,
    /// Gatling spin-up or rail charge, 0..1.
    pub charge: f32,
    /// Heat of the vehicle, 0..1. Moves gauge needles and makes hot metal glow.
    pub heat: f32,
    /// Share of the magazine that is left, 0..1.
    pub ammo: f32,
    /// Whether the item is at work, 0..1, eased by the caller: a lid open, legs folded out.
    pub open: f32,
    /// Only for the sentry trailer while it is towed.
    pub tow: Tow,
}

/// How a trailer stands behind the car that pulls it, radians.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tow {
    /// Around its pin, relative to the car, positive turns its nose left.
    pub yaw: f32,
    /// Relative to the car, positive lifts its nose.
    pub pitch: f32,
    /// How far its wheels have turned, forward positive.
    pub roll: f32,
}

impl Default for WeaponPose {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            recoil: 0.0,
            spin: 0.0,
            charge: 0.0,
            heat: 0.0,
            ammo: 1.0,
            open: 0.0,
            tow: Tow::default(),
        }
    }
}

/// What a node of a weapon model does. Decided by its name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum WeaponNode {
    /// Rides along with its parent.
    #[default]
    Fixed,
    /// Turns around the vertical axis.
    Yaw,
    /// Tilts up and down.
    Pitch,
    /// Slides back when firing.
    Recoil,
    /// Turns with the spin-up around `axis`, `ratio` times as fast as the main part.
    Spin { axis: Vec3, ratio: f32 },
    /// Where shot number `n` comes out, facing forward.
    Muzzle(u8),
    /// Lights up when the charge has come this far. Numbered from the breech to the muzzle.
    Glow(u8),
    /// Metal that glows when the weapon is hot.
    Hot,
    /// Needle of a gauge. Turns around its own Y axis.
    Needle,
    /// One round in the magazine: disappears when it is used up.
    Ammo(u8),
    /// The round in the breech: gone after a shot, then the next one slides in from behind.
    Loaded,
    /// Blinking light of a mine or a trailer.
    Beacon(u8),
    /// The pin a trailer swings around.
    Tow,
    /// A wheel of a trailer.
    Roll,
}

/// How the parts of one model move. The numbers follow from the shapes in `tools/blender/weapons`.
struct Motion {
    /// How far `Recoil` slides back, units at scale 1.
    recoil: f32,
    /// Radians per second of the main spinning part at full spin-up.
    spin: f32,
    /// Share of that speed it keeps while nobody fires.
    idle: f32,
    /// Speeds of the other spinning parts, relative to the main one.
    ratios: &'static [(&'static str, f32)],
}

const STILL: Motion = Motion {
    recoil: 0.0,
    spin: 0.0,
    idle: 0.0,
    ratios: &[],
};

fn motion(slug: &str) -> Motion {
    match slug {
        "nail_gatling" => Motion {
            recoil: 0.045,
            spin: 40.0,
            idle: 0.0,
            // The rubber band runs from the hub to the smaller pulley of the motor.
            ratios: &[("Spin_Z_Pulley", 2.8)],
        },
        "he_cannon" => Motion {
            recoil: 0.20,
            ..STILL
        },
        "rail_zapper" => Motion {
            recoil: 0.10,
            ..STILL
        },
        "torch" => Motion {
            recoil: 0.015,
            ..STILL
        },
        "saw_launcher" => Motion {
            recoil: 0.05,
            spin: 34.0,
            idle: 0.35,
            // The two rubber wheels turn against each other and throw the blade out between them.
            ratios: &[("Spin_Y_WheelL", -1.0), ("Spin_Y_WheelR", 1.0)],
        },
        // The sentry turret on the trailer.
        "sentry_trailer" => Motion {
            recoil: 0.06,
            spin: 30.0,
            idle: 0.0,
            ratios: &[],
        },
        _ => STILL,
    }
}

/// A weapon, tactical item or projectile, ready to be drawn.
#[derive(Clone, Debug, Default)]
pub struct WeaponModel {
    /// Geometry and node tree. Parents come before their children.
    pub data: ModelData,
    /// The job of every node, in the order of `data.nodes`.
    pub jobs: Vec<WeaponNode>,
    /// How far the `Recoil` node slides back, units at scale 1.
    pub recoil_travel: f32,
    /// Radians per second of the spinning parts at full spin-up.
    pub spin_rate: f32,
    spin_idle: f32,
    coils: u8,
    rounds: u8,
    /// Per node: the empties `<name>_Open` and `<name>_Low` beside it, if there are any. The node
    /// goes to the first while the item is at work and to the second as the magazine empties.
    goals: Vec<[Option<usize>; 2]>,
}

impl WeaponModel {
    pub fn primary(weapon: PrimaryWeapon) -> Result<Self, String> {
        Self::load(weapon.slug())
    }

    pub fn secondary(item: SecondaryWeapon) -> Result<Self, String> {
        Self::load(item.slug())
    }

    /// What flies or lies around. Forward is `-Z`, the origin is the middle.
    pub fn projectile(kind: ProjectileKind) -> Result<Self, String> {
        Self::load(projectile_slug(kind))
    }

    /// Any file of `assets/models/weapons` by its name without the ending.
    pub fn load(slug: &str) -> Result<Self, String> {
        let path = assets_dir()
            .join("models/weapons")
            .join(format!("{slug}.glb"));
        Ok(Self::from_data(slug, load_glb(path)?))
    }

    /// Gives the nodes of a loaded file their jobs.
    pub fn from_data(slug: &str, data: ModelData) -> Self {
        let motion = motion(slug);
        let jobs: Vec<_> = data
            .nodes
            .iter()
            .map(|n| job_of(&n.name, motion.ratios))
            .collect();
        let goals = data
            .nodes
            .iter()
            .map(|node| {
                ["_Open", "_Low"].map(|ending| {
                    data.nodes.iter().position(|other| {
                        other.parent == node.parent
                            && other.name.strip_suffix(ending) == Some(&node.name)
                    })
                })
            })
            .collect();
        let count = |numbered: fn(&WeaponNode) -> bool| {
            jobs.iter().filter(|j| numbered(j)).count().min(255) as u8
        };
        Self {
            recoil_travel: motion.recoil,
            spin_rate: motion.spin,
            spin_idle: motion.idle,
            coils: count(|j| matches!(j, WeaponNode::Glow(_))),
            rounds: count(|j| matches!(j, WeaponNode::Ammo(_))),
            goals,
            jobs,
            data,
        }
    }

    /// Radians per second at which the spinning parts turn right now. `pose.spin` is the sum of this
    /// over time. Barrels follow the charge, the wheels of the saw launcher idle and rev up with a shot.
    pub fn spin_speed(&self, pose: &WeaponPose) -> f32 {
        let effort = pose.charge.max(pose.recoil).clamp(0.0, 1.0);
        self.spin_rate * (self.spin_idle + (1.0 - self.spin_idle) * effort)
    }

    /// Nodes whose transform changes with the pose.
    pub fn moving(&self) -> impl Iterator<Item = (usize, WeaponNode)> + '_ {
        self.jobs.iter().copied().enumerate().filter(|(node, job)| {
            matches!(
                job,
                WeaponNode::Yaw
                    | WeaponNode::Pitch
                    | WeaponNode::Recoil
                    | WeaponNode::Spin { .. }
                    | WeaponNode::Needle
                    | WeaponNode::Loaded
                    | WeaponNode::Tow
                    | WeaponNode::Roll
            ) || self.goals[*node] != [None, None]
        })
    }

    /// Transform of a node relative to its parent.
    pub fn local(&self, node: usize, pose: &WeaponPose) -> Transform {
        let mut at = self.data.nodes[node].transform;
        let [open, low] = self.goals[node];
        for (goal, share) in [(low, 1.0 - pose.ammo), (open, pose.open)] {
            if let Some(goal) = goal {
                at = blend(at, self.data.nodes[goal].transform, share.clamp(0.0, 1.0));
            }
        }
        match self.jobs[node] {
            WeaponNode::Yaw => at.rotate_local_y(pose.yaw),
            WeaponNode::Pitch => at.rotate_local_x(pose.pitch),
            WeaponNode::Recoil => {
                at.translation.z += self.recoil_travel * pose.recoil.clamp(0.0, 1.0);
            }
            WeaponNode::Spin { axis, ratio } => {
                // Wrapped first: after minutes of firing a large angle would lose precision.
                let turn = (pose.spin * ratio).rem_euclid(std::f32::consts::TAU);
                at.rotation *= Quat::from_axis_angle(axis, turn);
            }
            WeaponNode::Loaded => {
                let missing = (pose.recoil / RELOAD_FROM).clamp(0.0, 1.0);
                at.translation.z += RELOAD_WAY * missing * missing;
            }
            WeaponNode::Needle => at.rotate_local_y(-NEEDLE_SWEEP * pose.heat.clamp(0.0, 1.0)),
            WeaponNode::Tow => {
                at.rotate_local_y(pose.tow.yaw);
                at.rotate_local_x(pose.tow.pitch);
            }
            WeaponNode::Roll => at.rotate_local_x(-pose.tow.roll),
            _ => {}
        }
        at
    }

    /// Transform of a node relative to the mounting face, at scale 1.
    pub fn global(&self, node: usize, pose: &WeaponPose) -> Transform {
        let here = self.local(node, pose);
        self.data.nodes[node]
            .parent
            .map_or(here, |parent| self.global(parent, pose) * here)
    }

    /// Where shot number `shot` comes out, relative to the mounting face, at scale 1. Weapons with
    /// several muzzles use them in turn.
    pub fn muzzle(&self, shot: u8, pose: &WeaponPose) -> Transform {
        let muzzles: Vec<usize> = (0..self.jobs.len())
            .filter(|i| matches!(self.jobs[*i], WeaponNode::Muzzle(_)))
            .collect();
        match muzzles.get(usize::from(shot) % muzzles.len().max(1)) {
            Some(node) => self.global(*node, pose),
            None => Transform::IDENTITY,
        }
    }

    /// How brightly a node with an emissive surface shines, 0..1. `None` for nodes that do not
    /// change: they shine as their material says.
    pub fn glow(&self, node: usize, pose: &WeaponPose) -> Option<f32> {
        match self.jobs[node] {
            WeaponNode::Glow(n) => {
                let filled =
                    (pose.charge * f32::from(self.coils.max(1)) - f32::from(n)).clamp(0.0, 1.0);
                // All of them flare up with the shot.
                Some(filled.max(pose.recoil * pose.recoil).max(COIL_IDLE))
            }
            WeaponNode::Hot => Some(pose.heat.clamp(0.0, 1.0).powi(2)),
            _ => None,
        }
    }

    /// Whether a node is there at all: rounds that were fired are not.
    pub fn shown(&self, node: usize, pose: &WeaponPose) -> bool {
        match self.jobs[node] {
            WeaponNode::Ammo(n) => {
                f32::from(n) < (pose.ammo.clamp(0.0, 1.0) * f32::from(self.rounds)).ceil()
            }
            WeaponNode::Loaded => pose.recoil < RELOAD_FROM,
            _ => true,
        }
    }
}

fn blend(a: Transform, b: Transform, share: f32) -> Transform {
    Transform {
        translation: a.translation.lerp(b.translation, share),
        rotation: a.rotation.slerp(b.rotation, share),
        scale: a.scale.lerp(b.scale, share),
    }
}

/// File stem of the model of something in flight.
pub fn projectile_slug(kind: ProjectileKind) -> &'static str {
    match kind {
        ProjectileKind::Shell => "shot_shell",
        ProjectileKind::Saw => "shot_saw",
        ProjectileKind::Missile => "shot_missile",
        ProjectileKind::Mine => "shot_mine",
        ProjectileKind::GlueGlob => "shot_glue",
        ProjectileKind::OilGlob => "shot_oil",
    }
}

fn job_of(name: &str, ratios: &[(&str, f32)]) -> WeaponNode {
    let numbered = |prefix: &str| name.strip_prefix(prefix)?.parse::<u8>().ok();
    if let Some(rest) = name.strip_prefix("Spin_") {
        let axis = match rest.as_bytes().first() {
            Some(b'X') => Vec3::X,
            Some(b'Y') => Vec3::Y,
            Some(b'Z') => Vec3::Z,
            _ => return WeaponNode::Fixed,
        };
        let ratio = ratios
            .iter()
            .find(|(node, _)| *node == name)
            .map_or(1.0, |(_, ratio)| *ratio);
        return WeaponNode::Spin { axis, ratio };
    }
    if let Some(n) = numbered("Muzzle_") {
        return WeaponNode::Muzzle(n);
    }
    if let Some(n) = numbered("Glow_") {
        return WeaponNode::Glow(n);
    }
    if let Some(n) = numbered("Ammo_") {
        return WeaponNode::Ammo(n);
    }
    if let Some(n) = numbered("Beacon_") {
        return WeaponNode::Beacon(n);
    }
    match name {
        "Yaw" => WeaponNode::Yaw,
        "Pitch" => WeaponNode::Pitch,
        "Recoil" => WeaponNode::Recoil,
        "Needle" => WeaponNode::Needle,
        "Loaded" => WeaponNode::Loaded,
        "Tow" => WeaponNode::Tow,
        "Roll_L" | "Roll_R" => WeaponNode::Roll,
        _ if name.starts_with("Hot") => WeaponNode::Hot,
        _ => WeaponNode::Fixed,
    }
}

#[cfg(test)]
mod tests;
