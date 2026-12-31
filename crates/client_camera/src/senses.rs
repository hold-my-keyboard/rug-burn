//! What the car goes through, on the screen: shake, flashes, the red edge of a hit, static.

use super::CameraRig;
use super::follow::Machinery;
use super::math::smooth;
use super::moments::View;
use super::shake::Witness;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Damage that colours the edges of the screen all the way.
const DEEP_CUT: f32 = 42.0;
/// Weakest the red edge gets for a hit that counts at all.
const SCRATCH: f32 = 0.15;
/// Small ticks (burning) do not flash up every time.
const TICK_DAMAGE: f32 = 1.2;
/// A flash right in front of the lens, and how many blast radii away it is gone.
const FLASH: f32 = 0.55;
const FLASH_REACH: f32 = 3.0;
/// An electromagnetic pulse is all there only in the moment it strikes. Then this much of it stays,
/// so that its victim can steer, and the screen clears up over its last seconds.
const EMP_HELD: f32 = 0.5;
const EMP_CLEARS: f32 = 1.2;
/// The time a pulse has left only ever grows, by more than this many seconds, when a new one strikes.
const EMP_STRIKE: f32 = 0.1;
/// How much of it all reaches somebody who only watches.
const WATCHING: f32 = 0.6;

pub(super) fn feel(
    time: Res<Time>,
    view: Res<View>,
    rig: Res<CameraRig>,
    seat: Query<&Combatant, With<LocalPlayer>>,
    cars: Query<(&Vehicle, &VehicleStats, &Status)>,
    mut cues: MessageReader<FxCue>,
    mut machinery: ResMut<Machinery>,
    mut screens: Query<&mut ScreenFx, With<GameCamera>>,
    mut last_pulse: Local<(Option<SlotId>, f32)>,
) {
    let dt = time.delta_secs();
    machinery.shake.update(dt);
    let Ok(mut screen) = screens.single_mut() else {
        return;
    };
    let mut fx = *screen;
    fx.decay(dt);
    let Some(slot) = view
        .watched()
        .or_else(|| seat.single().ok().map(|s| s.slot))
    else {
        cues.clear();
        screen.set_if_neq(fx);
        return;
    };
    if matches!(*view, View::Off | View::Free) {
        cues.clear();
        machinery.shake.rest();
        screen.set_if_neq(ScreenFx::default());
        return;
    }
    let car = cars.iter().find(|(car, ..)| car.slot == slot);
    let witness = Witness {
        eye: rig.eye,
        rotation: rig.rotation(),
        slot,
        mass: car.map_or(50.0, |(_, stats, _)| stats.mass),
    };
    let share = if view.watched().is_some() {
        WATCHING
    } else {
        1.0
    };
    for cue in cues.read() {
        if let Some(shock) = witness.feel(cue) {
            machinery.shake.feel(&shock.scaled(share));
        }
        match *cue {
            FxCue::Hit { victim, amount, .. } if victim == slot && amount > TICK_DAMAGE => {
                let cut = SCRATCH + (1.0 - SCRATCH) * smooth(0.0, DEEP_CUT, amount);
                fx.damage = fx.damage.max(cut * share);
            }
            FxCue::Explosion { point, radius, .. } => {
                let far = rig.eye.distance(point) / radius.max(1.0);
                let bright = FLASH * (1.0 - smooth(0.5, FLASH_REACH, far));
                if bright > fx.flash {
                    fx.flash = bright * share;
                    fx.flash_color = ScreenFx::default().flash_color;
                }
            }
            _ => {}
        }
    }
    fx.boost = machinery.optics.boost();
    machinery.shake.rattle(fx.boost * share);
    let pulse = car.map_or(0.0, |(_, _, status)| status.emp);
    // A pulse that the view comes upon in somebody else's car has struck long ago.
    let before = match *last_pulse {
        (whose, left) if whose == Some(slot) => left,
        _ => pulse,
    };
    *last_pulse = (Some(slot), pulse);
    fx.emp = fx.emp.max(static_of(pulse, before) * share);
    if rig.cut {
        // A new car has not been hit yet.
        machinery.shake.rest();
        fx.damage = 0.0;
    }
    screen.set_if_neq(fx);
}

/// Static on the screen, 0 to 1, while a pulse goes on for `left` more seconds. It had `before`
/// seconds left in the last frame.
fn static_of(left: f32, before: f32) -> f32 {
    if left > before + EMP_STRIKE {
        1.0
    } else {
        EMP_HELD * smooth(0.0, EMP_CLEARS, left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pulse_strikes_once_and_leaves_a_picture_to_drive_by() {
        assert_eq!(static_of(0.0, 0.0), 0.0);
        assert_eq!(static_of(2.5, 0.0), 1.0, "it strikes");
        let mut last = EMP_HELD;
        for tenth in (0..=25).rev() {
            let left = tenth as f32 / 10.0;
            let now = static_of(left, left + 0.1);
            assert!(now <= last, "{left} s before the end: {now}");
            last = now;
        }
        assert_eq!(last, 0.0, "and it is over");
        assert_eq!(static_of(3.0, 0.4), 1.0, "a second one");
    }
}
