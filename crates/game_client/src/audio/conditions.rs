//! What a vehicle goes through: boost, fire, steam, broken electronics, damage, shields, bodies
//! scraping along furniture, the air under a hovering car, wind.

use super::arms::{how, hum};
use super::bank::Bank;
use super::cars::{Heard, HeardItem, engine_of, plastic};
use super::stage::{CarSound, Stage};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::prelude::*;
use sound_gen::dsp::{clamp01, inverse_lerp, lerp, smoothstep};
use sound_gen::live::TextureId;

/// Speed at which the wind becomes audible and at which it roars, units/s.
const WIND: (f32, f32) = (27.0, 90.0);
/// Contact strengths from which a car scrapes along something and at which it is as loud as it gets.
const GRIND: (f32, f32) = (35.0, 1400.0);
/// Speed at which a scraping body, a plough and an air cushion are as loud as they get.
const FAST: f32 = 36.0;
/// Seconds in which the grinding fades after the last contact. A car that bounces along a skirting
/// board scrapes on instead of starting anew at every touch.
const GRIND_FADES: f32 = 0.22;

/// Damage from which on loose parts rattle and the motor coughs, 0..1, and where both are worst.
const LOOSE: (f32, f32) = (0.45, 0.9);
const COUGH: (f32, f32) = (0.65, 1.0);

/// A car that was hit too often.
fn wear(car: &HeardItem, bank: &Bank, stage: &mut Stage) {
    let rpm = car.motor().rev;
    let running = car.status.emp <= 0.0;
    let loose = smoothstep(LOOSE.0, LOOSE.1, car.hurt()) * (0.4 + 0.6 * rpm);
    if loose > 0.02 && running && bank.has_loop("engine/rattle") {
        let controls = how(loose, lerp(0.8, 1.3, rpm));
        let mut hold = hum(car, CarSound::Rattle, TextureId::Rattle, controls);
        hold.settles = 7.0;
        stage.hold(hold);
    }
    let cough = smoothstep(COUGH.0, COUGH.1, car.hurt());
    let fuel = engine_of(car.vehicle.shell).burns_fuel();
    if cough > 0.02 && running && fuel && bank.has_loop("engine/sputter") {
        let controls = how(cough, lerp(0.75, 1.4, rpm));
        let mut hold = hum(car, CarSound::Sputter, TextureId::Sputter, controls);
        hold.settles = 7.0;
        stage.hold(hold);
    }
}

pub fn conditions(
    bank: Res<Bank>,
    cars: Query<(Heard, &SecondaryState)>,
    mut contacts: MessageReader<FxCue>,
    time: Res<Time>,
    mut stage: ResMut<Stage>,
    mut grinding: Local<HashMap<SlotId, f32>>,
) {
    for cue in contacts.read() {
        if let FxCue::Ram { a, strength, .. } = cue {
            let level = grinding.entry(*a).or_default();
            *level = level.max(smoothstep(GRIND.0, GRIND.1, *strength));
        }
    }
    let fade = (-time.delta_secs() / GRIND_FADES).exp();
    grinding.retain(|_, level| {
        *level *= fade;
        *level > 0.02
    });
    for (car, item) in &cars {
        let speed = car.velocity.length();
        let status = car.status;
        wear(&car, &bank, &mut stage);
        // Loudness on top of the table, and what is taken away again when it goes on and on.
        let mut add = |part, id, controls, (level, settles): (f32, f32)| {
            let mut hold = hum(&car, part, id, controls);
            hold.level += level;
            hold.settles = settles;
            stage.hold(hold);
        };
        if car.state.boosting {
            add(CarSound::Boost, TextureId::Boost, how(1.0, 1.0), (5.0, 5.0));
        }
        if status.burning > 0.0 {
            add(CarSound::Fire, TextureId::Fire, how(1.0, 1.0), (3.0, 9.0));
        }
        if car.state.overheated {
            add(CarSound::Steam, TextureId::Steam, how(1.0, 1.0), (2.0, 8.0));
        }
        if status.emp > 0.0 {
            let id = TextureId::ShortCircuit;
            add(CarSound::Shorts, id, how(1.0, 1.0), (4.0, 6.0));
        }
        if status.shielded > 0.0 {
            // Flickers in the last second, as a warning.
            let left = clamp01(status.shielded);
            let controls = how(0.4 + 0.6 * left, lerp(0.8, 1.0, left));
            let worn = 8.0 * left;
            add(
                CarSound::Shield,
                TextureId::ShieldHum,
                controls,
                (0.0, worn),
            );
        }
        if status.overcharge > 0.0 {
            let left = clamp01(status.overcharge);
            let controls = how(0.4 + 0.6 * left, lerp(0.8, 1.0, left));
            add(
                CarSound::Overcharge,
                TextureId::OverchargeHum,
                controls,
                (0.0, 8.0 * left),
            );
        }
        let on_floor = clamp01(speed / FAST) * f32::from(u8::from(car.state.grounded > 0));
        if car.loadout.secondary == SecondaryWeapon::RamPlow && item.active > 0.0 {
            let controls = how(on_floor.sqrt(), lerp(0.8, 1.2, on_floor));
            add(CarSound::Plow, TextureId::PlowScrape, controls, (5.0, 4.0));
        }
        if car.hovers() && car.state.grounded > 0 {
            let controls = how(0.45 + 0.55 * on_floor, lerp(0.85, 1.25, on_floor));
            add(CarSound::Tyres, TextureId::AirCushion, controls, (0.0, 0.0));
        }
        if let Some(rub) = grinding.get(&car.vehicle.slot) {
            let pace = clamp01(speed / FAST);
            if pace > 0.05 {
                let id = if plastic(car.vehicle.shell) {
                    TextureId::PlasticScrape
                } else {
                    TextureId::Scrape
                };
                let controls = how(rub * pace.sqrt(), lerp(0.7, 1.3, pace));
                add(CarSound::Scrape, id, controls, (2.0, 5.0));
            }
        }
        if car.local {
            let rush = inverse_lerp(WIND.0, WIND.1, speed);
            let falling = if car.state.air_time > 0.25 { 0.25 } else { 0.0 };
            if rush + falling > 0.02 {
                let controls = how(clamp01(rush + falling), lerp(0.7, 1.7, rush));
                let mut hold = hum(&car, CarSound::Wind, TextureId::Wind, controls);
                hold.priority = 2;
                stage.hold(hold);
            }
        }
    }
}
