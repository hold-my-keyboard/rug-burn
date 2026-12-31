//! Everything else about a car on the wire: how it is built, its motor and wheels, its health, its
//! weapons.

use super::pose::NetPose;
use crate::wire::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::shells::MAX_WHEELS;
use serde::{Deserialize, Serialize};

const TIMER_STEP: f32 = 0.05;
const NO_SLOT: u8 = 255;
/// In the number with the popped tyres: the shield comes from a pickup, so that no shot ends it.
const STAR: u16 = 1 << 15;
const _: () = assert!(MAX_WHEELS < 16);

/// Slots travel as one byte; 255 is nobody.
fn slot_byte(slot: Option<SlotId>) -> u8 {
    slot.map_or(NO_SLOT, |s| s.0)
}

fn byte_slot(b: u8) -> Option<SlotId> {
    (b != NO_SLOT).then_some(SlotId(b))
}

/// Whose car this is and how it is built. Sent once.
#[derive(Component, Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NetCar {
    pub slot: SlotId,
    /// [`Loadout::encode`].
    pub loadout: Vec<u8>,
}

/// Motor and wheels in a few dozen bytes: enough for sound, dust, skid marks and moving wheels. Only
/// other people's cars need it; your own is simulated.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetMotion(pub Vec<u8>);

/// More than any suspension moves.
const TRAVEL: f32 = 1.5;
const FASTEST_WHEEL: f32 = 260.0;
const STEER_RANGE: f32 = 0.9;
const CONTACT: u8 = 0x80;

impl NetMotion {
    pub fn of(state: &VehicleState, wheels: &Wheels, wheel_count: usize) -> Self {
        let mut bytes = Vec::with_capacity(10 + wheel_count * 5);
        let mut p = Put(&mut bytes);
        // Where the claw or the cargo of a loader is.
        let holds = state.tool.cargo != Cargo::Nothing;
        let flags = u8::from(state.boosting)
            | u8::from(holds) << 1
            | u8::from(state.carrying) << 2
            | u8::from(state.shift > 0.0) << 3
            | state.gear.min(15) << 4;
        p.u8(flags)
            .signed_unit(state.steer)
            .signed_unit(state.drive)
            .unit(state.rpm)
            .unit(state.load)
            .unit(state.skid)
            .unit(state.lift)
            .signed_unit(state.drift / std::f32::consts::PI)
            .u8(pack_seconds(state.air_time, 0.1))
            .u8(pack_seconds(state.stuck_time, 0.1));
        if holds {
            let car = match state.tool.cargo {
                Cargo::Car(slot) => Some(slot),
                _ => None,
            };
            p.position3(state.tool.hook).u8(slot_byte(car));
        }
        for w in wheels.each.iter().take(wheel_count) {
            let spin = (w.spin_speed.abs() / FASTEST_WHEEL).sqrt() * w.spin_speed.signum();
            p.signed_unit(w.compression / TRAVEL)
                .signed_unit(spin)
                .signed_unit(w.steer / STEER_RANGE)
                .u8(if w.contact { CONTACT } else { 0 } | surface_index(w.surface))
                // Slip and load share a byte.
                .u8((w.slip.clamp(0.0, 1.0) * 15.0).round() as u8
                    | ((w.load.clamp(0.0, 3.0) * 5.0).round() as u8) << 4);
        }
        Self(bytes)
    }

    /// Writes what was sent into the simulation's components. What was not sent is worked out from
    /// the pose (contact points, speed) or left alone (rolling angles).
    pub fn apply(
        &self,
        spec: &ShellSpec,
        pose: &NetPose,
        state: &mut VehicleState,
        wheels: &mut Wheels,
    ) -> Result<(), WireError> {
        let mut t = Take(&self.0);
        let flags = t.u8()?;
        state.boosting = flags & 1 != 0;
        state.carrying = flags & 4 != 0;
        state.shift = if flags & 8 != 0 { TICK } else { 0.0 };
        state.gear = flags >> 4;
        state.steer = t.signed_unit()?;
        state.drive = t.signed_unit()?;
        state.rpm = t.unit()?;
        state.boost = pose.boost;
        state.heat = pose.heat;
        state.overheated = pose.overheated;
        (state.hop, state.leap) = (pose.hop, pose.leap);
        state.load = t.unit()?;
        state.skid = t.unit()?;
        state.lift = t.unit()?;
        state.drift = t.signed_unit()? * std::f32::consts::PI;
        state.air_time = unpack_seconds(t.u8()?, 0.1);
        state.stuck_time = unpack_seconds(t.u8()?, 0.1);
        // Which toy it is does not matter to anybody. A car does: it does not bump into the loader
        // that carries it.
        (state.tool.cargo, state.tool.hook) = if flags & 2 != 0 {
            let hook = t.position3()?;
            (byte_slot(t.u8()?).map_or(Cargo::Room, Cargo::Car), hook)
        } else {
            (Cargo::Nothing, Vec3::ZERO)
        };
        let count = (t.left() / 5).min(MAX_WHEELS);
        state.grounded = 0;
        for w in &mut wheels.each[..count] {
            w.compression = t.signed_unit()? * TRAVEL;
            let spin = t.signed_unit()?;
            w.spin_speed = spin * spin.abs() * FASTEST_WHEEL;
            w.steer = t.signed_unit()? * STEER_RANGE;
            let ground = t.u8()?;
            w.contact = ground & CONTACT != 0;
            w.surface = surface_from_index(ground & !CONTACT);
            let both = t.u8()?;
            w.slip = f32::from(both & 15) / 15.0;
            w.load = f32::from(both >> 4) / 5.0;
            state.grounded += u8::from(w.contact);
        }
        place_contacts(spec, pose, state, wheels);
        Ok(())
    }
}

/// Where the tyres touch the ground, from where the car is.
pub fn place_contacts(
    spec: &ShellSpec,
    pose: &NetPose,
    state: &mut VehicleState,
    wheels: &mut Wheels,
) {
    let up = pose.rotation * Vec3::Y;
    state.speed = pose.velocity.dot(pose.rotation * Vec3::NEG_Z);
    for (wheel, w) in spec.wheels.iter().zip(&mut wheels.each) {
        let hub = wheel.pos + Vec3::Y * (w.compression - wheel.radius);
        w.point = pose.position + pose.rotation * hub;
        w.normal = up;
    }
}

fn surface_index(surface: GroundSurface) -> u8 {
    GroundSurface::ALL
        .iter()
        .position(|s| *s == surface)
        .unwrap_or(0) as u8
}

fn surface_from_index(i: u8) -> GroundSurface {
    GroundSurface::ALL
        .get(usize::from(i))
        .copied()
        .unwrap_or_default()
}

/// Hit points, parts and everything that is wrong with a car.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetVitals(pub Vec<u8>);

impl NetVitals {
    /// `tick` is the tick of the server that this is true at.
    pub fn of(health: &Health, parts: &Parts, status: &Status, tick: u32) -> Self {
        let mut bytes = Vec::with_capacity(32);
        let mut p = Put(&mut bytes);
        let points = |v: f32| (v.max(0.0) * 10.0).min(65535.0) as u16;
        // Nearly dead is not dead.
        let current = points(health.current).max(u16::from(health.alive()));
        p.u16(current).u16(points(health.max)).u16(parts.lost);
        for integrity in parts.integrity {
            p.unit(integrity);
        }
        for timer in timers(status) {
            p.u8(pack_seconds(timer, TIMER_STEP));
        }
        p.u8(slot_byte(status.burned_by))
            .u8(slot_byte(status.last_hit_by))
            .u8(pack_seconds(status.since_hit, 0.1))
            .unit(status.squash)
            .u16(status.popped | if status.star { STAR } else { 0 })
            .u16(tick as u16);
        Self(bytes)
    }

    /// Hit points and parts are the same. The rest runs down by itself on the other side.
    pub fn same_damage(&self, other: &Self) -> bool {
        const DAMAGE: usize = 6 + PartId::COUNT;
        self.0.get(..DAMAGE) == other.0.get(..DAMAGE)
    }

    /// Returns the low half of the tick at which this was true.
    pub fn apply(
        &self,
        health: &mut Health,
        parts: &mut Parts,
        status: &mut Status,
    ) -> Result<u16, WireError> {
        let mut t = Take(&self.0);
        health.current = f32::from(t.u16()?) / 10.0;
        health.max = (f32::from(t.u16()?) / 10.0).max(1.0);
        parts.lost = t.u16()?;
        for integrity in &mut parts.integrity {
            *integrity = t.unit()?;
        }
        for timer in [
            &mut status.emp,
            &mut status.burning,
            &mut status.glued,
            &mut status.oiled,
            &mut status.shielded,
            &mut status.overcharge,
            &mut status.super_gun,
            &mut status.super_item,
        ] {
            *timer = unpack_seconds(t.u8()?, TIMER_STEP);
        }
        status.burned_by = byte_slot(t.u8()?);
        status.last_hit_by = byte_slot(t.u8()?);
        status.since_hit = unpack_seconds(t.u8()?, 0.1);
        status.squash = t.unit()?;
        let popped = t.u16()?;
        status.popped = popped & !STAR;
        status.star = popped & STAR != 0;
        t.u16()
    }
}

fn timers(status: &Status) -> [f32; 8] {
    [
        status.emp,
        status.burning,
        status.glued,
        status.oiled,
        status.shielded,
        status.overcharge,
        status.super_gun,
        status.super_item,
    ]
}

/// What a client works out for itself between two updates: effects run out.
pub fn run_down(status: &mut Status, dt: f32) {
    for timer in [
        &mut status.emp,
        &mut status.burning,
        &mut status.glued,
        &mut status.oiled,
        &mut status.shielded,
        &mut status.overcharge,
        &mut status.super_gun,
        &mut status.super_item,
    ] {
        *timer = (*timer - dt).max(0.0);
    }
    status.since_hit += dt;
    if status.shielded <= 0.0 {
        status.star = false;
    }
}

/// Whether the clients' own count-down has drifted from the truth, or something else changed. `sent`
/// is what they got, already run down to now.
pub fn status_differs(sent: &Status, now: &Status) -> bool {
    const SLACK: f32 = 0.12;
    timers(sent)
        .into_iter()
        .zip(timers(now))
        .any(|(a, b)| (a - b).abs() > SLACK)
        || sent.popped != now.popped
        || (sent.star != now.star && now.shielded > SLACK)
        || sent.burned_by != now.burned_by
        || sent.last_hit_by != now.last_hit_by
        || (sent.squash - now.squash).abs() > 0.04
}

/// Both weapons as others see and hear them, and the magazine for the driver.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NetArms {
    flags: u8,
    charge: u8,
    barrel: u8,
    ammo: u8,
    max_ammo: u8,
    lock: u8,
    lock_progress: u8,
    cooldown: u8,
    active: u8,
}

impl NetArms {
    pub fn of(primary: &PrimaryState, secondary: &SecondaryState) -> Self {
        Self {
            flags: u8::from(primary.firing)
                | u8::from(primary.trigger) << 1
                | u8::from(secondary.trigger) << 2,
            // Sixteen steps: nobody hears more, and every step is a message.
            charge: (primary.charge.clamp(0.0, 1.0) * 15.0).round() as u8,
            barrel: primary.barrel,
            ammo: secondary.ammo,
            max_ammo: secondary.max_ammo,
            lock: slot_byte(secondary.lock),
            lock_progress: (secondary.lock_progress.clamp(0.0, 1.0) * 20.0).round() as u8,
            cooldown: pack_seconds(secondary.cooldown, 0.25),
            active: pack_seconds(secondary.active, 0.25),
        }
    }

    /// Everything, for a car that only the server simulates.
    pub fn apply(&self, primary: &mut PrimaryState, secondary: &mut SecondaryState) {
        primary.firing = self.flags & 1 != 0;
        primary.trigger = self.flags & 2 != 0;
        primary.charge = f32::from(self.charge.min(15)) / 15.0;
        primary.barrel = self.barrel;
        secondary.trigger = self.flags & 4 != 0;
        self.apply_magazine(secondary);
    }

    /// Only what a driver cannot work out alone: the server counts rounds and picks targets.
    pub fn apply_magazine(&self, secondary: &mut SecondaryState) {
        secondary.ammo = self.ammo;
        secondary.max_ammo = self.max_ammo;
        secondary.lock = byte_slot(self.lock);
        secondary.lock_progress = f32::from(self.lock_progress.min(20)) / 20.0;
        secondary.cooldown = unpack_seconds(self.cooldown, 0.25);
        secondary.active = unpack_seconds(self.active, 0.25);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn motor_and_wheels_round_trip() {
        let spec = Shell::Brickhouse.spec();
        let mut wheels = Wheels::default();
        for (i, w) in wheels.each.iter_mut().take(4).enumerate() {
            w.compression = 0.4 * i as f32 - 0.4;
            w.spin_speed = -80.0;
            w.steer = 0.2;
            w.contact = i != 3;
            w.surface = GroundSurface::Carpet;
            w.slip = 0.4;
            w.load = 1.2;
        }
        let state = VehicleState {
            steer: -0.5,
            drive: -0.8,
            rpm: 0.7,
            gear: 3,
            boosting: true,
            air_time: 1.2,
            drift: 0.4,
            lift: 0.5,
            skid: 0.6,
            load: 0.8,
            carrying: true,
            ..default()
        };
        let sent = NetMotion::of(&state, &wheels, 4);
        assert_eq!(sent.0.len(), 10 + 4 * 5);
        let (mut state2, mut wheels2) = (VehicleState::default(), Wheels::default());
        let pose = NetPose {
            position: Vec3::Y * 1.5,
            velocity: Vec3::NEG_Z * 90.0,
            heat: 0.9,
            overheated: true,
            ..default()
        };
        sent.apply(spec, &pose, &mut state2, &mut wheels2).unwrap();
        assert!(state2.boosting && state2.overheated && state2.carrying);
        assert_eq!((state2.gear, state2.grounded), (3, 3));
        assert!((state2.drive + 0.8).abs() < 0.01 && (state2.steer + 0.5).abs() < 0.01);
        assert!((state2.drift - 0.4).abs() < 0.03 && (state2.skid - 0.6).abs() < 0.01);
        assert!((state2.speed - 90.0).abs() < 0.1);
        let w = wheels2.each[2];
        assert!(w.contact && w.surface == GroundSurface::Carpet && !wheels2.each[3].contact);
        assert!((w.compression - 0.4).abs() < 0.01 && (w.spin_speed + 80.0).abs() < 3.0);
        assert!((w.slip - 0.4).abs() < 0.04 && (w.load - 1.2).abs() < 0.11);
        let hub = 1.5 + spec.wheels[2].pos.y + w.compression;
        assert!((hub - w.point.y - spec.wheels[2].radius).abs() < 1e-3);
    }

    #[test]
    fn every_suspension_fits_on_the_wire() {
        for shell in Shell::ALL {
            // A wheel goes a little further up than its travel before it hits the body.
            let most = shell.spec().wheels.iter().map(|w| w.travel * 1.15);
            assert!(most.fold(0.0, f32::max) < TRAVEL, "{shell:?}");
        }
    }

    #[test]
    fn everybody_sees_what_a_loader_holds() {
        let holding = |cargo: Cargo| VehicleState {
            tool: Tool {
                cargo,
                hook: Vec3::new(3.0, 4.0, -5.0),
                ..default()
            },
            ..default()
        };
        let there = |state: &VehicleState| {
            let mut wheels = Wheels::default();
            let sent = NetMotion::of(state, &wheels, 4);
            let mut state = holding(Cargo::Room);
            let spec = Shell::Forkful.spec();
            sent.apply(spec, &NetPose::default(), &mut state, &mut wheels)
                .unwrap();
            state.tool
        };
        let car = Cargo::Car(SlotId(7));
        let seen = there(&holding(car));
        assert_eq!(seen.cargo, car);
        assert!(seen.hook.distance(Vec3::new(3.0, 4.0, -5.0)) < 0.05);
        let toy = there(&holding(Cargo::Prop(PropId(9))));
        assert_eq!(toy.cargo, Cargo::Room);
        let nothing = there(&VehicleState::default());
        assert_eq!((nothing.cargo, nothing.hook), (Cargo::Nothing, Vec3::ZERO));
    }

    #[test]
    fn vitals_round_trip_and_nearly_dead_is_alive() {
        let mut parts = Parts::default();
        parts.integrity[3] = 0.4;
        parts.lose(PartId::Hood);
        let status = Status {
            emp: 1.5,
            burned_by: Some(SlotId(4)),
            popped: 0b101,
            squash: 0.5,
            since_hit: 3.0,
            shielded: 4.0,
            star: true,
            ..default()
        };
        let health = Health {
            current: 0.01,
            max: 300.0,
        };
        let sent = NetVitals::of(&health, &parts, &status, 70_000);
        let (mut h, mut p, mut s) = (Health::full(1.0), Parts::default(), Status::default());
        assert_eq!(sent.apply(&mut h, &mut p, &mut s), Ok(70_000u32 as u16));
        assert!(h.alive() && (h.max - 300.0).abs() < 0.06);
        assert!(p.is_lost(PartId::Hood) && !p.is_lost(PartId::Topside));
        assert_eq!((s.burned_by, s.last_hit_by), (Some(SlotId(4)), None));
        assert!((s.emp - 1.5).abs() < 0.03 && s.popped == 0b101);
        assert!(s.star && (s.shielded - 4.0).abs() < 0.03);
        run_down(&mut s, 5.0);
        assert!(!s.star, "the pickup is used up");

        let soaked = Status {
            oiled: 2.0,
            ..status
        };
        assert!(sent.same_damage(&NetVitals::of(&health, &parts, &soaked, 9)));
        parts.integrity[11] = 0.5;
        assert!(!sent.same_damage(&NetVitals::of(&health, &parts, &status, 9)));
    }

    #[test]
    fn effects_that_just_run_out_need_no_message() {
        let start = Status {
            burning: 3.0,
            shielded: 2.0,
            ..default()
        };
        let (mut here, mut there) = (start, start);
        for _ in 0..60 {
            run_down(&mut here, TICK);
            run_down(&mut there, TICK);
        }
        assert!(!status_differs(&here, &there));
        there.burning = 3.0;
        assert!(status_differs(&here, &there), "set alight again");
    }

    #[test]
    fn weapons_round_trip() {
        let primary = PrimaryState {
            charge: 0.5,
            firing: true,
            barrel: 7,
            ..default()
        };
        let secondary = SecondaryState {
            ammo: 3,
            lock: Some(SlotId(2)),
            lock_progress: 0.75,
            ..default()
        };
        let (mut a, mut b) = (PrimaryState::default(), SecondaryState::default());
        NetArms::of(&primary, &secondary).apply(&mut a, &mut b);
        assert!(a.firing && a.barrel == 7 && (a.charge - 0.5).abs() < 0.04);
        assert_eq!((b.ammo, b.lock), (3, Some(SlotId(2))));
        assert!((b.lock_progress - 0.75).abs() < 0.03);
    }

    #[test]
    fn short_messages_are_errors_not_panics() {
        let spec = Shell::Brickhouse.spec();
        let (mut state, mut wheels) = (VehicleState::default(), Wheels::default());
        for len in 0..80 {
            let noise = NetMotion(vec![0xff; len]);
            let _ = noise.apply(spec, &NetPose::default(), &mut state, &mut wheels);
            let (mut h, mut p, mut s) = (Health::full(1.0), Parts::default(), Status::default());
            let _ = NetVitals(vec![0xff; len]).apply(&mut h, &mut p, &mut s);
            assert!(h.current.is_finite() && s.emp.is_finite());
        }
        assert!(wheels.each.iter().all(|w| w.spin_speed.is_finite()));
    }
}
