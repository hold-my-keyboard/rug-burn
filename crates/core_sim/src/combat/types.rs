//! The components and messages of the fighting rules.
//!
//! Everything a HUD, a sound or a particle effect needs to know about a weapon is a plain field in
//! here, so presentation never has to guess from cues alone.

use crate::loadout::{PrimaryWeapon, SecondaryWeapon};
use crate::vehicle::SlotId;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Heavier-over-lighter mass ratio from which a hit can crush instead of only bump.
pub const CRUSH_RATIO: f32 = 2.5;

#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Health {
    pub current: f32,
    pub max: f32,
}

impl Health {
    pub fn full(max: f32) -> Self {
        Self { current: max, max }
    }

    pub fn share(&self) -> f32 {
        (self.current / self.max).clamp(0.0, 1.0)
    }

    pub fn alive(&self) -> bool {
        self.current > 0.0
    }
}

/// Which weapon or effect a hit, a shot or a kill came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum DamageSource {
    Primary(PrimaryWeapon),
    Secondary(SecondaryWeapon),
    /// Driven into by another vehicle.
    Ram,
    /// Run over or flattened by something much heavier.
    Crush,
    /// Burning after a flamethrower hit, or standing in burning oil.
    Fire,
    /// Marbles, falling bricks, the fan, exploding soda cans.
    Hazard,
    /// Hard landings and falling out of the room.
    Fall,
}

impl DamageSource {
    /// Short name for the kill feed and the results screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Primary(weapon) => weapon.label(),
            Self::Secondary(item) => item.label(),
            Self::Ram => "Ramming",
            Self::Crush => "Crushing",
            Self::Fire => "Fire",
            Self::Hazard => "The Room",
            Self::Fall => "Gravity",
        }
    }

    /// Goes off in a ball instead of hitting one spot: dents every part around the hit.
    pub fn is_blast(self) -> bool {
        matches!(
            self,
            Self::Primary(PrimaryWeapon::Mortar)
                | Self::Secondary(SecondaryWeapon::HomingMissiles | SecondaryWeapon::CapMines)
        )
    }
}

/// Asks for damage. Written by weapons, collisions and hazards; applied in
/// [`SimPostSet::Damage`](crate::schedule::SimPostSet::Damage) by the authority only.
#[derive(Message, Clone, Copy, Debug)]
pub struct DealDamage {
    /// The vehicle, a sentry trailer, or a [`Destructible`](crate::arena::Destructible) prop.
    pub target: Entity,
    /// Who gets the credit.
    pub from: Option<SlotId>,
    pub source: DamageSource,
    /// Before armour.
    pub amount: f32,
    /// World position of the hit. Decides which armour side and which part it lands on.
    pub point: Vec3,
    /// Direction the hit travels in.
    pub direction: Vec3,
}

/// The parts of a vehicle that dent, smoke and fall off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
#[repr(u8)]
pub enum PartId {
    FrontBumper,
    RearBumper,
    Hood,
    /// Spoiler, roof rack, light bar, exhaust stack: whatever sticks out on top.
    Topside,
    SideLeft,
    SideRight,
    HubFrontLeft,
    HubFrontRight,
    HubRearLeft,
    HubRearRight,
    Primary,
    Secondary,
}

impl PartId {
    pub const COUNT: usize = 12;
    pub const ALL: [Self; Self::COUNT] = [
        Self::FrontBumper,
        Self::RearBumper,
        Self::Hood,
        Self::Topside,
        Self::SideLeft,
        Self::SideRight,
        Self::HubFrontLeft,
        Self::HubFrontRight,
        Self::HubRearLeft,
        Self::HubRearRight,
        Self::Primary,
        Self::Secondary,
    ];

    /// Node name in the vehicle models. Weapons and wheels are separate models without one.
    pub fn node_name(self) -> Option<&'static str> {
        match self {
            Self::FrontBumper => Some("Part_FrontBumper"),
            Self::RearBumper => Some("Part_RearBumper"),
            Self::Hood => Some("Part_Hood"),
            Self::Topside => Some("Part_Topside"),
            Self::SideLeft => Some("Part_SideLeft"),
            Self::SideRight => Some("Part_SideRight"),
            _ => None,
        }
    }

    /// The hub that carries a wheel at this position.
    pub fn hub_at(wheel: Vec3) -> Self {
        match (wheel.z < 0.0, wheel.x < 0.0) {
            (true, true) => Self::HubFrontLeft,
            (true, false) => Self::HubFrontRight,
            (false, true) => Self::HubRearLeft,
            (false, false) => Self::HubRearRight,
        }
    }

    pub fn is_hub(self) -> bool {
        matches!(
            self,
            Self::HubFrontLeft | Self::HubFrontRight | Self::HubRearLeft | Self::HubRearRight
        )
    }
}

/// Condition of every part.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Parts {
    /// 1 = factory fresh, 0 = about to fall off. Indexed by `PartId as usize`.
    pub integrity: [f32; PartId::COUNT],
    /// Bit per part that has come off.
    pub lost: u16,
}

impl Default for Parts {
    fn default() -> Self {
        Self {
            integrity: [1.0; PartId::COUNT],
            lost: 0,
        }
    }
}

impl Parts {
    pub fn get(&self, part: PartId) -> f32 {
        self.integrity[part as usize]
    }

    pub fn is_lost(&self, part: PartId) -> bool {
        self.lost & (1 << part as u16) != 0
    }

    pub fn lose(&mut self, part: PartId) {
        self.integrity[part as usize] = 0.0;
        self.lost |= 1 << part as u16;
    }

    /// Puts a part back on, at the given condition.
    pub fn restore(&mut self, part: PartId, integrity: f32) {
        self.integrity[part as usize] = integrity.clamp(0.0, 1.0);
        self.lost &= !(1 << part as u16);
    }

    /// Number of parts that have come off.
    pub fn lost_count(&self) -> u32 {
        self.lost.count_ones()
    }
}

/// Timed effects on a vehicle. Times are seconds left.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Status {
    /// Electronics out: no throttle, no weapons, no turret.
    pub emp: f32,
    pub burning: f32,
    pub burned_by: Option<SlotId>,
    pub glued: f32,
    pub oiled: f32,
    /// Invulnerable after a respawn or a shield pickup.
    pub shielded: f32,
    /// The shield comes from a pickup. A spawn shield ends with the first shot, this one does not.
    pub star: bool,
    /// Overcharge pickup: more damage.
    pub overcharge: f32,
    /// The main weapon is supercharged: what that does depends on the weapon, see `primary`.
    pub super_gun: f32,
    /// The same for the tactical item, see `secondary`.
    pub super_item: f32,
    /// How flat the last crush pressed this vehicle, 1 = pancake. Springs back to 0.
    pub squash: f32,
    /// Bit per wheel whose tyre is popped.
    pub popped: u16,
    /// The last other driver who did something to this vehicle: damage, glue, oil, a short circuit.
    /// Falls and fires that finish it off soon after still credit them.
    pub last_hit_by: Option<SlotId>,
    /// Seconds since they did. What a vehicle does to itself does not count.
    pub since_hit: f32,
    /// After a short circuit the electronics resist the next pulse for this long.
    pub emp_guard: f32,
}

impl Status {
    /// Whether the tyre of wheel `index` is flat.
    pub fn is_popped(&self, index: usize) -> bool {
        self.popped & (1 << index as u16) != 0
    }
}

/// State of the main weapon.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct PrimaryState {
    /// Seconds until it can fire again.
    pub cooldown: f32,
    /// Gatling spin-up or rail charge, 0..1.
    pub charge: f32,
    /// Which muzzle fires next.
    pub barrel: u8,
    /// The trigger is down and the weapon is delivering: gatling spitting, torch burning, rail
    /// charging. Drives the loops of sound and fire.
    pub firing: bool,
    /// Half-angle of the shot scatter right now, radians. For the crosshair.
    pub spread: f32,
    /// 1 right after a shot, falls to 0. Slides the weapon back.
    pub recoil: f32,
    /// The trigger was down last tick. Lets the rail tell "released" from "never pressed".
    pub trigger: bool,
}

/// State of the tactical item.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct SecondaryState {
    pub cooldown: f32,
    pub ammo: u8,
    pub max_ammo: u8,
    /// Missile lock target and progress, 0..1.
    pub lock: Option<SlotId>,
    pub lock_progress: f32,
    /// The button was down last tick.
    pub trigger: bool,
    /// Seconds an active effect still runs: the plow thrusting, the EMP coil discharging.
    pub active: f32,
    /// Progress of the next round while the magazine is not full, 0..1.
    pub reload: f32,
}

impl SecondaryState {
    /// A full magazine of this item.
    pub fn loaded(item: SecondaryWeapon) -> Self {
        let ammo = item.spec().ammo;
        Self {
            cooldown: 0.0,
            ammo,
            max_ammo: ammo,
            lock: None,
            lock_progress: 0.0,
            trigger: false,
            active: 0.0,
            reload: 0.0,
        }
    }
}

impl Default for SecondaryState {
    fn default() -> Self {
        Self::loaded(SecondaryWeapon::default())
    }
}

/// A flying or lying thing that will hurt somebody. Replicated to clients as an entity; its motion
/// is the Avian `LinearVelocity` of the same entity.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Projectile {
    pub kind: ProjectileKind,
    pub owner: SlotId,
    /// Seconds since launch.
    pub age: f32,
    /// Who it is chasing.
    pub target: Option<SlotId>,
    /// Damage multiplier fixed at launch (overcharge).
    pub power: f32,
    /// Mines: armed and waiting. Missiles: the seeker is live.
    pub armed: bool,
    /// Mines: seconds until the blast once somebody stepped on it. 0 = nobody did.
    pub fuse: f32,
    /// Saws: how many times it bounced off something.
    pub bounces: u8,
    /// Mines: lying on something. Saws: riding along the ground.
    pub grounded: bool,
}

impl Projectile {
    pub fn new(kind: ProjectileKind, owner: SlotId, power: f32) -> Self {
        Self {
            kind,
            owner,
            age: 0.0,
            target: None,
            power,
            armed: false,
            fuse: 0.0,
            bounces: 0,
            grounded: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum ProjectileKind {
    /// HE shell from the cannon or mortar.
    Shell,
    /// Bouncing saw blade.
    Saw,
    Missile,
    /// Cap mine lying on the ground, armed after a moment.
    Mine,
    /// Glob of glue in the air. Becomes a [`GroundPatch`].
    GlueGlob,
    /// Splash of oil in the air. Becomes a [`GroundPatch`].
    OilGlob,
}

/// Put on a prop that somebody threw or knocked away: whatever it hits, they get the credit.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct Flung {
    pub by: SlotId,
    /// Seconds until the prop is nobody's again.
    pub left: f32,
}

/// A puddle somebody sprayed: a flat disc around the entity, lying on the ground. It has no
/// collider; vehicles whose wheels stand in it get [`Status::glued`] or [`Status::oiled`].
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct GroundPatch {
    pub surface: crate::surface::GroundSurface,
    pub owner: SlotId,
    pub radius: f32,
    pub time_left: f32,
    /// Oil only: seconds the puddle will still burn. 0 = not alight.
    pub burning: f32,
    /// Who set it alight; they get the credit for the burns.
    pub lit_by: Option<SlotId>,
}

/// A dropped trailer that shoots on its own. It also carries a
/// [`Health`] and is hit like a vehicle.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Component)]
pub struct Sentry {
    pub owner: SlotId,
    pub time_left: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub cooldown: f32,
    /// Damage multiplier: overcharge and supercharge of whoever dropped it.
    pub power: f32,
    /// Who it is shooting at.
    pub target: Option<SlotId>,
    /// Seconds the electronics are out after an EMP.
    pub disabled: f32,
}
