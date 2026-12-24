//! Short help in the moment it is needed: which key puts the car back on its wheels, and whom the
//! player is watching.

use super::ink::{Align, Face, Paint, Pen};
use super::roster::Roster;
use super::stage::{Anchor, Canvas};
use super::weapons::LEAN;
use crate::camera::View;
use crate::input::{Action, ActivePad, Bindings, Control, Controls, Device};
use crate::ui::{color::*, edge};
use bevy::prelude::*;
use core_sim::prelude::*;
use leafwing_input_manager::prelude::*;

/// The car lies on its side or roof below this share of "upright".
const TIPPED: f32 = 0.35;
/// Slower than this with the throttle down counts as stuck.
const STUCK_SPEED: f32 = 1.5;
/// Seconds of trouble before the hint appears. Most cars get out by themselves.
const PATIENCE: f32 = 1.6;
/// Below the crosshair, under the line that confirms a wreck and the missile warning.
const HEIGHT: f32 = 214.0;
/// The line about the car being watched, at the lower edge, and the same while the card of the own
/// wreck lies there. Everything above it belongs to the car.
const WATCHING: f32 = -20.0;
const ABOVE_CARD: f32 = -152.0;
/// Seconds the key has to be held, `RESET_HOLD` of the match rules.
const HOLD: f32 = 1.2;
/// Size of the words around a key and of the letters on it, and the gaps between them.
const TEXT: f32 = 26.0;
const KEY: f32 = 23.0;
const GAP: f32 = 12.0;

/// How long things have been going on, in seconds.
#[derive(Default)]
pub struct Clock {
    trouble: f32,
    held: f32,
}

type Troubled<'a> = (
    &'a GlobalTransform,
    &'a VehicleState,
    &'a DriveInput,
    &'a Status,
);

/// How to name a key: as it is on the device in the player's hands.
fn key(bindings: &Bindings, pad: &ActivePad, control: Control) -> Option<String> {
    let device = if pad.in_use().is_some() {
        Device::Pad
    } else {
        Device::Desk
    };
    bindings.hint(control, device)
}

pub fn draw(
    mut canvas: Canvas,
    mut clock: Local<Clock>,
    (view, roster, state): (Res<View>, Res<Roster>, Res<MatchState>),
    (bindings, pad): (Res<Bindings>, Res<ActivePad>),
    controls: Query<&ActionState<Action>, With<Controls>>,
    cars: Query<Troubled, With<LocalVehicle>>,
) {
    let dt = canvas.stage.dt;
    if let View::Spectate(slot) = *view {
        let waiting = roster.my_seat().is_some_and(|me| me.respawn > 0.0);
        let height = if waiting { ABOVE_CARD } else { WATCHING };
        let mut bottom = canvas.hung(Anchor::Bottom);
        let mut line = bottom.at(Vec2::new(0.0, height));
        let next = key(&bindings, &pad, Control::FirePrimary);
        watching(&mut line, &roster, slot, next);
    }
    let Ok((place, motion, input, status)) = cars.single() else {
        *clock = Clock::default();
        return;
    };
    let tipped = place.up().y < TIPPED;
    // Glue and a dead motor pass by themselves, and their own signs say so.
    let held_back = status.glued > 0.0 || status.emp > 0.0;
    let stuck = input.throttle.abs() > 0.5 && motion.speed.abs() < STUCK_SPEED && !held_back;
    let helpless = state.phase == MatchPhase::Live && view.is_driving() && (tipped || stuck);
    clock.trouble = if helpless { clock.trouble + dt } else { 0.0 };
    let pressed = controls
        .iter()
        .any(|actions| actions.pressed(&Action::Flip));
    clock.held = if pressed { clock.held + dt } else { 0.0 };
    let held = (clock.held / HOLD).min(1.0);
    if clock.trouble < PATIENCE && held <= 0.0 {
        return;
    }
    let Some(key) = key(&bindings, &pad, Control::Flip) else {
        return;
    };
    let mut middle = canvas.hung(Anchor::Center);
    let mut pen = middle.at(Vec2::new(0.0, HEIGHT));
    let mut pen = pen.faded(if held > 0.0 {
        1.0
    } else {
        (clock.trouble - PATIENCE) * 4.0
    });
    let promise = if tipped {
        "BACK ON THE WHEELS"
    } else {
        "BACK ON THE ROAD"
    };
    let half = prompt(&mut pen, "HOLD", &key, promise);
    let bar = Rect::new(-half, 28.0, half, 36.0);
    if held > 0.0 {
        let whole = Paint::sticker(NIGHT, 3.0);
        pen.bar(bar, 4.0, LEAN, 1.0, super::ink::Cells::default(), whole);
        let done = Paint::flat(YELLOW);
        pen.bar(bar, 4.0, LEAN, held, super::ink::Cells::default(), done);
    }
}

/// "WATCHING Bean Bag [Left mouse] NEXT", centred. One line, or it would lie across the car.
fn watching(pen: &mut Pen, roster: &Roster, slot: SlotId, next: Option<String>) {
    const TITLE: f32 = 22.0;
    const NAME: f32 = 34.0;
    let name = roster.name(slot);
    let title = pen.width("WATCHING", TITLE, Face::Display) + GAP;
    let own = pen.width(name, NAME, Face::Display);
    // Half of the hint, with the air before it.
    let hint = next.as_deref().map_or(0.0, |key| {
        let (_, _, half) = measure(pen, "", key, "NEXT");
        half + GAP
    });
    let left = -(title + own + 2.0 * hint) / 2.0;
    let paint = Paint::flat(PAPER).rim(4.0);
    let at = Vec2::new(left, 0.0);
    pen.text("WATCHING", at, TITLE, Face::Display, Align::Left, paint);
    let paint = Paint::sticker(roster.color(slot), 5.0);
    let at = Vec2::new(left + title, 0.0);
    pen.text(name, at, NAME, Face::Display, Align::Left, paint);
    if let Some(next) = next {
        let at = Vec2::new(left + title + own + GAP + hint, 0.0);
        prompt(&mut pen.at(at), "", &next, "NEXT");
    }
}

/// Lengths of a line with a key in it: the words before the key with their gap, its cap, and half of
/// the whole.
fn measure(pen: &mut Pen, before: &str, key: &str, after: &str) -> (f32, f32, f32) {
    let lead = if before.is_empty() {
        0.0
    } else {
        pen.width(before, TEXT, Face::Display) + GAP
    };
    let cap = (pen.width(key, KEY, Face::Bold) + 22.0).max(40.0);
    let tail = pen.width(after, TEXT, Face::Display);
    (lead, cap, (lead + cap + GAP + tail) / 2.0)
}

/// "HOLD [R] BACK ON THE WHEELS", centred. Returns half of its width.
fn prompt(pen: &mut Pen, before: &str, key: &str, after: &str) -> f32 {
    let (lead, cap, half) = measure(pen, before, key, after);
    let paint = Paint::flat(WHITE).rim(4.0);
    let mut x = -half;
    pen.text(
        before,
        Vec2::new(x, 0.0),
        TEXT,
        Face::Display,
        Align::Left,
        paint,
    );
    x += lead;
    let area = Rect::new(x, -19.0, x + cap, 19.0);
    pen.slab(area, 7.0, Paint::sticker(PAPER, edge::NORMAL).drop(5.0));
    let letter = Paint::flat(INK);
    pen.text(key, area.center(), KEY, Face::Bold, Align::Center, letter);
    x += cap + GAP;
    pen.text(
        after,
        Vec2::new(x, 0.0),
        TEXT,
        Face::Display,
        Align::Left,
        paint,
    );
    half
}

#[cfg(test)]
mod tests {
    use super::super::ink::Ink;
    use super::*;

    #[test]
    fn a_long_name_of_a_key_gets_a_wider_cap() {
        let mut ink = Ink::new();
        let mut pen = ink.pen(Vec2::ZERO, 1.0, 1.0);
        let (lead, cap, half) = measure(&mut pen, "", "R", "NEXT");
        let (_, wide, longer) = measure(&mut pen, "", "Left mouse", "NEXT");
        assert_eq!(lead, 0.0, "no gap where there is no word");
        assert!(wide > cap && wide > pen.width("Left mouse", KEY, Face::Bold));
        assert!((longer - half - (wide - cap) / 2.0).abs() < 1e-3);
    }
}
