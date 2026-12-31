//! What the menus sound like: every widget of the interface kit clicks by itself, whoever builds a
//! screen has nothing to do. The workbench has sounds of its own.

use super::ears::Place;
use super::stage::{Hold, LoopKey, Shot, Stage};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ValueChange};
use client_base::bench::{Cue, Turntable};
use client_base::flow::Curtain;
use client_base::parts::Slot;
use client_ui::{
    FieldEdited, Focusable, StepperChanged, TabChanged, Toast, ToastKind, UiBack, UiModal,
};
use sound_gen::bank::Sfx;
use sound_gen::dsp::{clamp01, lerp};
use sound_gen::live::{Controls, Patch, TextureControls, TextureId};
use sound_gen::mix::Group;
use std::f32::consts::{PI, TAU};

/// A spray can that stood for this many seconds is shaken first, for this long.
const SETTLED: f32 = 6.0;
const SHAKEN: f32 = 0.35;
/// Pitch and loudness in dB of the door that falls shut on the way back to the menu.
const BACK: (f32, f32) = (0.84, -4.0);
/// Speed of the turntable in radians/s at which its motor sounds as recorded.
const PLATTER: f32 = 1.6;

pub fn plugin(app: &mut App) {
    // Without the user interface nobody else announces them.
    app.add_message::<Cue>()
        .add_message::<UiBack>()
        .add_message::<Toast>()
        .add_observer(pressed)
        .add_observer(switched)
        .add_observer(slid)
        .add_observer(stepped)
        .add_observer(turned_page)
        .add_observer(typed);
}

fn screen(sfx: Sfx) -> Shot {
    Shot::new(sfx, Place::Flat)
}

fn pressed(_: On<Activate>, mut stage: ResMut<Stage>) {
    stage.play(screen(Sfx::UiClick));
}

fn switched(change: On<ValueChange<bool>>, mut stage: ResMut<Stage>) {
    let on = change.value;
    stage.play(screen(if on {
        Sfx::UiToggleOn
    } else {
        Sfx::UiToggleOff
    }));
}

fn slid(_: On<ValueChange<f32>>, mut stage: ResMut<Stage>) {
    stage.play(screen(Sfx::UiSlide));
}

fn stepped(_: On<StepperChanged>, mut stage: ResMut<Stage>) {
    stage.play(screen(Sfx::UiSlide).level(3.0));
}

fn turned_page(_: On<TabChanged>, mut stage: ResMut<Stage>) {
    stage.play(screen(Sfx::UiTab));
}

fn typed(edit: On<FieldEdited>, mut stage: ResMut<Stage>) {
    if !edit.how.is_finished() {
        stage.play(screen(Sfx::UiType));
    }
}

/// Pitch and loudness in dB of a part that comes off: a whole body is heavier than a power core.
fn heft(slot: Slot) -> (f32, f32) {
    match slot {
        Slot::Shell => (0.72, 3.0),
        Slot::Drivetrain => (0.92, 0.0),
        Slot::Primary => (1.0, 0.0),
        Slot::Secondary => (1.05, -1.0),
        Slot::Core => (1.2, -2.0),
    }
}

/// What it sounds like when a part is fitted: sound, pitch, loudness in dB on top of its card, seconds after it touched
/// down. Every kind has something that no other one has, so that the ear knows what was changed. The thud they share is
/// soft and what is their own is loud, or the music leaves nothing of them but the thud.
fn fitting(slot: Slot) -> &'static [(Sfx, f32, f32, f32)] {
    match slot {
        // A hollow body drops onto its frame and snaps in at both ends.
        Slot::Shell => &[
            (Sfx::LandPlasticHeavy, 0.8, -2.0, 0.0),
            (Sfx::PlasticHeavy, 0.75, -6.0, 0.01),
            (Sfx::PartDrop, 0.65, -1.0, 0.02),
            (Sfx::PartOn, 0.68, 3.0, 0.25),
            (Sfx::PartOn, 0.76, 4.0, 0.36),
        ],
        // Rubber, then the air wrench on two nuts. The only ones that get the wrench.
        Slot::Drivetrain => &[
            (Sfx::PartDrop, 0.92, -2.0, 0.0),
            (Sfx::PartOn, 0.92, -3.0, 0.05),
            (Sfx::Squeak, 1.0, 15.0, 0.08),
            (Sfx::Ratchet, 1.0, 6.0, 0.17),
            (Sfx::Ratchet, 1.12, 7.0, 0.62),
        ],
        // A gun is racked.
        Slot::Primary => &[
            (Sfx::PartDrop, 1.0, -6.0, 0.0),
            (Sfx::PartOn, 1.0, -6.0, 0.05),
            (Sfx::CannonReload, 1.0, 10.0, 0.17),
        ],
        // A hiss, and the hydraulics clamp down.
        Slot::Secondary => &[
            (Sfx::PartDrop, 1.05, -6.0, 0.0),
            (Sfx::LiftThrow, 1.15, -2.5, 0.05),
            (Sfx::LiftStop, 1.0, 6.5, 0.42),
        ],
        // A spark, and the core wakes up.
        Slot::Core => &[
            (Sfx::PartOn, 1.25, -1.0, 0.0),
            (Sfx::EmpSpark, 1.0, 5.0, 0.07),
            (Sfx::PickupOvercharge, 0.97, -3.0, 0.16),
        ],
    }
}

/// Work on the bench: the old part comes off, the new one lands and is screwed on.
pub fn bench(
    time: Res<Time<Real>>,
    mut cues: MessageReader<Cue>,
    mut sprayed: Local<Option<f32>>,
    mut stage: ResMut<Stage>,
) {
    for cue in cues.read() {
        match cue {
            Cue::PartDropped(slot) => {
                let (pitch, level) = heft(*slot);
                stage.play(screen(Sfx::PartOff).pitch(pitch).level(level));
            }
            Cue::PartLanded(slot) => {
                for &(sfx, pitch, level, after) in fitting(*slot) {
                    stage.play(screen(sfx).pitch(pitch).level(level).delay(after));
                }
            }
            Cue::Rejected => stage.play(screen(Sfx::Reject)),
            Cue::Painted => {
                let now = time.elapsed_secs();
                let last = sprayed.replace(now);
                let wait = if last.is_some_and(|last| now - last < SETTLED) {
                    0.0
                } else {
                    stage.play(screen(Sfx::Shake));
                    SHAKEN
                };
                stage.play(screen(Sfx::Spray).delay(wait));
            }
            Cue::Stuck => stage.play(screen(Sfx::Sticker)),
            Cue::Saved => stage.play(screen(Sfx::Save)),
            Cue::Deleted => stage.play(screen(Sfx::Delete)),
        }
    }
}

/// The motor under the car on the workbench hums as fast as it turns.
pub fn platter(
    time: Res<Time<Real>>,
    tables: Query<(Entity, &Transform), With<Turntable>>,
    mut before: Local<Option<(f32, f32)>>,
    mut stage: ResMut<Stage>,
) {
    let dt = time.delta_secs();
    let Ok((entity, table)) = tables.single() else {
        *before = None;
        return;
    };
    if dt <= 0.0 {
        return;
    }
    let angle = 2.0 * table.rotation.y.atan2(table.rotation.w);
    let (was, speed) = before.unwrap_or((angle, 0.0));
    let turned = ((angle - was + PI).rem_euclid(TAU) - PI).abs() / dt;
    // Smoothed, or a hand on the mouse would chop the motor.
    let speed = lerp(speed, turned, 1.0 - (-dt / 0.08).exp());
    *before = Some((angle, speed));
    let pace = speed / PLATTER;
    if pace < 0.03 {
        return;
    }
    let how = TextureControls {
        intensity: clamp01(pace),
        pitch: lerp(0.7, 1.3, clamp01(0.5 * pace)),
    };
    stage.hold(Hold::new(
        LoopKey::Thing(entity, 0),
        Patch::Texture(TextureId::Turntable),
        Controls::Texture(how),
        Group::Ui,
        Place::Flat,
    ));
}

/// Things of the interface that are not a press on a widget.
pub fn listen(
    focus: Res<InputFocus>,
    widgets: Query<(), With<Focusable>>,
    mut last_focus: Local<Option<Entity>>,
    mut back: MessageReader<UiBack>,
    mut toasts: MessageReader<Toast>,
    dialogs: Query<(), Added<UiModal>>,
    mut closed: RemovedComponents<UiModal>,
    curtain: Option<Res<Curtain>>,
    mut covered: Local<Option<f32>>,
    mut home: Local<bool>,
    mut stage: ResMut<Stage>,
) {
    let now = focus.get().filter(|e| widgets.contains(*e));
    if now != *last_focus {
        // A new page brings its own first focus. That was not a move of the player, whose click is still in the air.
        let moved = last_focus.is_none_or(|before| widgets.contains(before));
        *last_focus = now;
        if now.is_some() && moved {
            stage.play(screen(Sfx::UiHover));
        }
    }
    if back.read().count() > 0 {
        stage.play(screen(Sfx::UiBack));
    }
    for toast in toasts.read() {
        stage.play(screen(match toast.kind {
            ToastKind::Info => Sfx::UiToast,
            ToastKind::Good => Sfx::UiConfirm,
            ToastKind::Error => Sfx::UiError,
        }));
    }
    if !dialogs.is_empty() {
        stage.play(screen(Sfx::UiOpen));
    }
    if closed.read().count() > 0 {
        stage.play(screen(Sfx::UiClose));
    }
    if let Some(curtain) = curtain {
        let before = covered.replace(curtain.cover).unwrap_or(curtain.cover);
        // The way back to the menu is no big entrance: the same door, but heavier and farther away.
        let door = |sfx, home| {
            let (pitch, level) = if home { BACK } else { (1.0, 0.0) };
            screen(sfx).pitch(pitch).level(level)
        };
        if before <= 0.0 && curtain.cover > 0.0 {
            *home = curtain.goes_home();
            stage.play(door(Sfx::CurtainClose, *home));
        } else if before >= 1.0 && curtain.cover < 1.0 {
            stage.play(door(Sfx::CurtainOpen, std::mem::take(&mut *home)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has(slot: Slot, sfx: Sfx) -> bool {
        fitting(slot).iter().any(|piece| piece.0 == sfx)
    }

    #[test]
    fn the_ear_can_tell_what_was_fitted() {
        for slot in Slot::ALL {
            let others = || Slot::ALL.into_iter().filter(move |other| *other != slot);
            let own = fitting(slot)
                .iter()
                .any(|piece| others().all(|other| !has(other, piece.0)));
            assert!(own, "{slot:?} has nothing of its own");
        }
    }

    /// The mixer drops a sound that comes too soon after the same one.
    #[test]
    fn no_piece_of_a_fitting_is_lost() {
        for slot in Slot::ALL {
            let pieces = fitting(slot);
            for (i, a) in pieces.iter().enumerate() {
                for b in pieces[..i].iter().filter(|b| b.0 == a.0) {
                    assert!((a.3 - b.3).abs() >= a.0.card().gap, "{slot:?} {:?}", a.0);
                }
            }
        }
    }
}
