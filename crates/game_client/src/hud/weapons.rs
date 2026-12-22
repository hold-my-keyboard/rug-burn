//! Two plates beside the dial: the main weapon with its heat, the tactical item with its rounds. At
//! the start of a race both say that they are locked.

use super::ink::{Align, Cells, Face, Icon, Paint, Pen};
use super::stage::{Anchor, Canvas};
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Plates and bars lean like the numbers.
pub const LEAN: f32 = 0.21;
/// From here on the heat bar warns.
pub const HOT: f32 = 0.72;

const WIDTH: f32 = 264.0;
const HEIGHT: f32 = 64.0;
/// Right edge of the plates, left of the dial.
const RIGHT: f32 = -292.0;
/// Seconds the plates light up when weapons start to work.
const FREED_TIME: f32 = 0.6;

type Armed<'a> = (
    &'a Loadout,
    &'a VehicleState,
    &'a PrimaryState,
    &'a SecondaryState,
    &'a Status,
);

/// How ready the main weapon is, 0..1, and whether that is a charge the player builds up (as
/// opposed to a pause to sit out).
pub fn readiness(weapon: PrimaryWeapon, state: &PrimaryState) -> (f32, bool) {
    let spec = weapon.spec();
    if spec.warm_up > 0.0 && (state.charge > 0.0 || state.firing) {
        return (state.charge.clamp(0.0, 1.0), true);
    }
    // Pauses between the shots of a fast weapon are not worth showing.
    if spec.interval < 0.3 || state.cooldown <= 0.0 {
        return (1.0, false);
    }
    (
        (1.0 - state.cooldown / spec.interval).clamp(0.0, 1.0),
        false,
    )
}

/// The truce at the start of a race, as the plates show it.
#[derive(Default)]
pub struct Truce {
    /// Weapons did nothing in the last frame.
    on: bool,
    /// 1 in the moment they start to work, then down to 0.
    freed: f32,
}

impl Truce {
    fn pass(&mut self, on: bool, live: bool, dt: f32) {
        // Whoever leaves a race during the truce does not take it along into the next match.
        self.freed = if self.on && !on && live {
            1.0
        } else {
            (self.freed - dt / FREED_TIME).max(0.0)
        };
        self.on = on;
    }
}

pub fn draw(
    mut canvas: Canvas,
    (state, config): (Res<MatchState>, Res<MatchConfig>),
    mut truce: Local<Truce>,
    cars: Query<Armed, With<LocalVehicle>>,
) {
    let locked = state.weapons_locked_for(&config) > 0.0;
    truce.pass(locked, state.phase == MatchPhase::Live, canvas.stage.dt);
    let Ok((loadout, vehicle, primary, secondary, status)) = cars.single() else {
        return;
    };
    let now = canvas.stage.now;
    let minimal = canvas.stage.minimal;
    let power = match (locked, status.emp > 0.0) {
        (true, _) => Power::Locked,
        (_, true) => Power::Dead,
        _ => Power::On,
    };
    let mut corner = canvas.instrument(Anchor::BottomRight);
    let mut pen = corner.at(if minimal {
        Vec2::new(0.0, -92.0)
    } else {
        Vec2::new(RIGHT, 0.0)
    });
    if !minimal {
        let mut plate = pen.at(Vec2::new(16.0, -HEIGHT * 1.5 - 18.0));
        main_weapon(&mut plate, loadout.primary, vehicle, primary, now, power);
        flash(&mut plate, truce.freed);
    }
    let mut plate = pen.at(Vec2::new(0.0, -HEIGHT / 2.0 - 4.0));
    tactical_item(&mut plate, loadout.secondary, secondary, now, power);
    flash(&mut plate, truce.freed);
}

/// Whether the trigger does anything at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Power {
    On,
    /// Hit by an electromagnetic pulse.
    Dead,
    /// Nobody may shoot yet.
    Locked,
}

fn plate(pen: &mut Pen, icon: Icon, color: Color) {
    let area = Rect::new(-WIDTH, -HEIGHT / 2.0, 0.0, HEIGHT / 2.0);
    pen.plate(area, 9.0, LEAN, NIGHT);
    let at = Vec2::new(-WIDTH + 38.0, 0.0);
    pen.icon(icon, at, 46.0, 0.0, Paint::flat(color));
}

/// Over a whole plate: look here, it works now.
fn flash(pen: &mut Pen, strength: f32) {
    if strength > 0.0 {
        let area = Rect::new(-WIDTH, -HEIGHT / 2.0, 0.0, HEIGHT / 2.0);
        let paint = Paint::flat(YELLOW.with_alpha(0.75 * strength));
        pen.bar(area, 9.0, LEAN, 1.0, Cells::default(), paint);
    }
}

/// In place of the small bar that says how ready a weapon is.
fn say_locked(pen: &mut Pen) {
    let at = Vec2::new(-WIDTH + 70.0, 17.0);
    let paint = Paint::flat(PAPER);
    pen.text("LOCKED", at, 20.0, Face::Display, Align::Left, paint);
}

fn main_weapon(
    pen: &mut Pen,
    weapon: PrimaryWeapon,
    vehicle: &VehicleState,
    state: &PrimaryState,
    now: f32,
    power: Power,
) {
    // A shot nudges the plate.
    let mut pen = pen.at(Vec2::new(state.recoil * 6.0, 0.0));
    let color = if power == Power::On { WHITE } else { GREY };
    plate(&mut pen, Icon::primary(weapon), color);
    // Boosting makes heat too, so the bar counts whether the gun is locked or not.
    let bar = Rect::new(-WIDTH + 74.0, -17.0, -22.0, 5.0);
    heat_bar(&mut pen, bar, vehicle, now);
    if power == Power::Locked {
        say_locked(&mut pen);
        return;
    }
    let (ready, charging) = readiness(weapon, state);
    let small = Rect::new(-WIDTH + 68.0, 12.0, -28.0, 20.0);
    pen.bar(
        small,
        3.0,
        LEAN,
        1.0,
        Cells::default(),
        Paint::flat(WHITE.with_alpha(0.14)),
    );
    let paint = match (charging, ready >= 1.0) {
        (true, true) => Paint::flat(YELLOW),
        (true, false) => Paint::flat(BLUE_LIT),
        (false, true) => Paint::flat(WHITE),
        (false, false) => Paint::flat(GREY),
    };
    pen.bar(small, 3.0, LEAN, ready, Cells::default(), paint);
}

/// Yellow to red with a warning: the motor and all weapons share this heat.
fn heat_bar(pen: &mut Pen, area: Rect, vehicle: &VehicleState, now: f32) {
    pen.bar(
        area,
        4.0,
        LEAN,
        1.0,
        Cells::default(),
        Paint::flat(WHITE.with_alpha(0.14)),
    );
    let heat = vehicle.heat.clamp(0.0, 1.0);
    if vehicle.overheated {
        let mut hazard = pen.at(Vec2::ZERO);
        let paint = Paint::flat(RED).to(INK);
        hazard.stripes(area, 4.0, 11.0, now * 0.8, paint);
        if (now * 3.0).fract() < 0.65 {
            let paint = Paint::flat(WHITE).rim(4.0);
            pen.text(
                "TOO HOT",
                area.center(),
                22.0,
                Face::Display,
                Align::Center,
                paint,
            );
        }
        return;
    }
    let hot = heat > HOT;
    let end = if hot && (now * 5.0).fract() < 0.5 {
        WHITE
    } else {
        YELLOW.mix(&RED, ((heat - 0.35) / 0.5).clamp(0.0, 1.0))
    };
    pen.bar(area, 4.0, LEAN, heat, Cells::default(), Paint::flat(end));
    // Where it starts to get dangerous.
    let mark = area.min.x + area.width() * HOT;
    let shift = LEAN * area.height() / 2.0;
    let (top, bottom) = (area.min.y, area.max.y);
    let line = Paint::flat(WHITE.with_alpha(0.6));
    pen.line(
        Vec2::new(mark + shift, top),
        Vec2::new(mark - shift, bottom),
        2.0,
        line,
    );
}

/// Share of its effect that a tactical item still has to go, 0 when it does nothing: the plow on its
/// way, the coil discharging.
pub fn at_work(item: SecondaryWeapon, state: &SecondaryState) -> f32 {
    (state.active / item.spec().active.max(0.01)).clamp(0.0, 1.0)
}

fn tactical_item(
    pen: &mut Pen,
    item: SecondaryWeapon,
    state: &SecondaryState,
    now: f32,
    power: Power,
) {
    let working = at_work(item, state);
    // The last round is not gone before it has done its work.
    let empty = state.ammo == 0 && working <= 0.0;
    let color = match (power != Power::On || empty, working > 0.0) {
        (true, _) => GREY,
        (_, true) => YELLOW,
        _ => WHITE,
    };
    plate(pen, Icon::secondary(item), color);
    let left = -WIDTH + 74.0;
    if empty {
        let blink = (now * 2.0).fract() < 0.7;
        let paint = Paint::flat(if blink { RED_LIT } else { GREY });
        let at = Vec2::new(left + 2.0, -5.0);
        pen.text("EMPTY", at, 28.0, Face::Display, Align::Left, paint);
        return;
    }
    let count = u32::from(state.max_ammo.max(state.ammo)).max(1);
    let area = Rect::new(left, -17.0, -22.0, 5.0);
    let cells = Cells { count, gap: 5.0 };
    pen.bar(
        area,
        3.0,
        LEAN,
        1.0,
        cells,
        Paint::flat(WHITE.with_alpha(0.14)),
    );
    let share = f32::from(state.ammo) / count as f32;
    // The next round grows in its cell.
    let coming = share + state.reload.clamp(0.0, 1.0) / count as f32;
    pen.bar(area, 3.0, LEAN, coming.min(1.0), cells, Paint::flat(GREY));
    pen.bar(
        area,
        3.0,
        LEAN,
        share,
        cells,
        Paint::flat(ORANGE).to(YELLOW),
    );
    if power == Power::Locked {
        say_locked(pen);
        return;
    }
    let pause = item.spec().cooldown;
    let ready = (1.0 - state.cooldown / pause.max(0.01)).clamp(0.0, 1.0);
    let small = Rect::new(left - 6.0, 12.0, -28.0, 20.0);
    pen.bar(
        small,
        3.0,
        LEAN,
        1.0,
        Cells::default(),
        Paint::flat(WHITE.with_alpha(0.14)),
    );
    // First what is left of the effect, then the pause until the next one.
    let (share, color) = if working > 0.0 {
        (working, YELLOW)
    } else if ready < 1.0 {
        (ready, GREY)
    } else {
        (1.0, WHITE)
    };
    pen.bar(
        small,
        3.0,
        LEAN,
        share,
        Cells::default(),
        Paint::flat(color),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn readiness_tells_a_charge_from_a_pause() {
        let rail = PrimaryState {
            charge: 0.4,
            firing: true,
            ..default()
        };
        assert_eq!(readiness(PrimaryWeapon::RailZapper, &rail), (0.4, true));
        let cannon = PrimaryState {
            cooldown: PrimaryWeapon::Mortar.spec().interval / 2.0,
            ..default()
        };
        let (ready, charging) = readiness(PrimaryWeapon::Mortar, &cannon);
        assert!((ready - 0.5).abs() < 1e-5 && !charging);
        let nails = PrimaryState {
            cooldown: 0.05,
            ..default()
        };
        assert_eq!(readiness(PrimaryWeapon::NailGatling, &nails), (1.0, false));
    }

    #[test]
    fn plates_light_up_once_when_the_truce_is_over() {
        let mut truce = Truce::default();
        for _ in 0..9 {
            truce.pass(true, true, 0.1);
            assert_eq!(truce.freed, 0.0);
        }
        truce.pass(false, true, 0.1);
        assert_eq!(truce.freed, 1.0);
        for _ in 0..9 {
            truce.pass(false, true, 0.1);
        }
        assert_eq!(truce.freed, 0.0, "and then no more");
        // Out of a race and into the countdown of another match.
        truce.pass(true, true, 0.1);
        truce.pass(false, false, 0.1);
        truce.pass(false, true, 0.1);
        assert_eq!(truce.freed, 0.0);
    }

    #[test]
    fn an_item_at_work_shows_what_is_left_of_it() {
        for item in SecondaryWeapon::ALL {
            let mut state = SecondaryState::loaded(item);
            assert_eq!(at_work(item, &state), 0.0);
            state.active = item.spec().active;
            assert_eq!(at_work(item, &state), 1.0);
            state.active /= 2.0;
            assert!((at_work(item, &state) - 0.5).abs() < 1e-5);
        }
    }
}
