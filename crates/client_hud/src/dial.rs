//! The speed dial with the boost tank around it, and a thin line along its edge that turns with the
//! engine.

use super::ink::{Align, Cells, Face, Icon, Paint};
use super::stage::{Anchor, Canvas};
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use client_cars::vehicles::Motor;
use client_ui::color::*;
use core_sim::prelude::*;
use core_sim::units::scale_kmh;

const RADIUS: f32 = 108.0;
/// The speed arc leaves the lower quarter open.
const START: f32 = -135.0;
const SWEEP: f32 = 270.0;
/// The dial goes this far beyond the car's own top speed, for boost and downhill runs.
const HEADROOM: f32 = 1.35;
/// The scale has a mark every so many km/h.
const MARK: f32 = 25.0;
/// Digits change this often per second. Faster is a blur, slower feels late.
const DIGIT_RATE: f32 = 15.0;

/// Rolling back slower than this is not reversing yet.
const REVERSING: f32 = -1.0;

/// The line of the engine speed between the speed arc and the edge of the plate, and from where on it
/// is red.
const REVS_RADIUS: f32 = 104.5;
const REVS_WIDTH: f32 = 4.0;
const REVS_HIGH: f32 = 0.9;

const BOOST_RADIUS: f32 = 134.0;
const BOOST_START: f32 = -158.0;
const BOOST_SWEEP: f32 = 146.0;
const BOOST_CELLS: Cells = Cells {
    count: 10,
    gap: 4.0,
};

/// What the needle remembers between frames.
#[derive(Default)]
pub struct Needle {
    shown: f32,
    digits: f32,
    wait: f32,
}

type Car<'a> = (
    &'a Vehicle,
    &'a VehicleState,
    &'a DriveInput,
    &'a LinearVelocity,
    Option<&'a VehicleStats>,
    Option<&'a Motor>,
);

pub fn draw(mut canvas: Canvas, mut needle: Local<Needle>, cars: Query<Car, With<LocalVehicle>>) {
    let Ok((vehicle, state, input, velocity, stats, motor)) = cars.single() else {
        return;
    };
    // The drivetrain can make a car faster or slower than its body style is by itself.
    let top_speed = stats.map_or(vehicle.spec().top_speed, |stats| stats.top_speed);
    let (now, dt, minimal) = (canvas.stage.now, canvas.stage.dt, canvas.stage.minimal);
    let speed = scale_kmh(velocity.0.xz().length());
    needle.shown += (speed - needle.shown) * (1.0 - (-dt * 14.0).exp());
    needle.wait -= dt;
    if needle.wait <= 0.0 {
        needle.wait = 1.0 / DIGIT_RATE;
        needle.digits = speed;
    }

    let mut corner = canvas.instrument(Anchor::BottomRight);
    let mut pen = corner.at(Vec2::splat(-RADIUS - 10.0));
    let number = format!("{:.0}", needle.digits);
    if minimal {
        let at = Vec2::new(RADIUS, RADIUS - 20.0);
        let paint = Paint::sticker(WHITE, 6.0);
        pen.text(&number, at, 72.0, Face::Display, Align::Right, paint);
        return;
    }

    let face = Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(RADIUS));
    pen.plate(face, RADIUS, 0.0, NIGHT);
    let track = Paint::flat(WHITE.with_alpha(0.13));
    pen.arc(Vec2::ZERO, 92.0, 18.0, START, SWEEP, None, track);
    let limit = scale_kmh(top_speed) * HEADROOM;
    let share = (needle.shown / limit).clamp(0.0, 1.0);
    let paint = Paint::flat(YELLOW).to(RED);
    pen.arc(
        Vec2::ZERO,
        92.0,
        18.0,
        START,
        SWEEP * share,
        Some((Cells::default(), SWEEP)),
        paint,
    );
    let motor = motor.copied().unwrap_or_default();
    let revs = motor.rpm().clamp(0.0, 1.0);
    let paint = Paint::flat(if revs > REVS_HIGH {
        RED_LIT
    } else {
        WHITE.with_alpha(0.7)
    });
    pen.arc(
        Vec2::ZERO,
        REVS_RADIUS,
        REVS_WIDTH,
        START,
        SWEEP * revs,
        None,
        paint,
    );
    // The marks along the scale.
    let on = |angle: f32, radius: f32| {
        let angle = angle.to_radians();
        Vec2::new(angle.sin(), -angle.cos()) * radius
    };
    let mut mark = MARK;
    while mark < limit {
        let angle = START + SWEEP * mark / limit;
        let paint = Paint::flat(WHITE.with_alpha(0.55));
        pen.line(on(angle, 72.0), on(angle, 77.0), 3.0, paint);
        mark += MARK;
    }
    let angle = START + SWEEP * share;
    pen.line(
        on(angle, 78.0),
        on(angle, 104.0),
        5.0,
        Paint::flat(WHITE).rim(3.0),
    );

    pen.text(
        &number,
        Vec2::new(-2.0, -8.0),
        70.0,
        Face::Display,
        Align::Center,
        Paint::flat(WHITE),
    );
    pen.text(
        "km/h",
        Vec2::new(0.0, 34.0),
        20.0,
        Face::Bold,
        Align::Center,
        Paint::flat(PAPER_DIM),
    );

    gear(&mut pen, vehicle.shell.class(), state, &motor);
    boost(&mut pen, state, refused(input, state), now);
}

/// The driver asks for a boost and gets none: the tank is empty, the car too hot or without power.
fn refused(input: &DriveInput, state: &VehicleState) -> bool {
    input.boost && !state.boosting
}

/// In the gap at the bottom of the arc. Electric toys have no gears, but everybody can reverse.
fn gear(pen: &mut super::ink::Pen, class: VehicleClass, state: &VehicleState, motor: &Motor) {
    let shifts = matches!(
        class,
        VehicleClass::Muscle | VehicleClass::Crawler | VehicleClass::BigRig
    );
    let text = match (state.speed < REVERSING, shifts) {
        (true, _) => "R".into(),
        (_, true) => motor.gear.to_string(),
        _ => return,
    };
    let color = match (state.speed < REVERSING, motor.shift > 0.0) {
        (true, _) => ORANGE_LIT,
        (_, true) => WHITE,
        _ => YELLOW,
    };
    let size = if motor.shift > 0.0 { 46.0 } else { 38.0 };
    let at = Vec2::new(-2.0, 76.0);
    pen.text(
        &text,
        at,
        size,
        Face::Display,
        Align::Center,
        Paint::flat(color),
    );
}

/// Ten cells around the left side of the dial. They blink red when the driver asks in vain.
fn boost(pen: &mut super::ink::Pen, state: &VehicleState, refused: bool, now: f32) {
    let cells = Some((BOOST_CELLS, BOOST_SWEEP));
    let sweep = BOOST_SWEEP * state.boost.clamp(0.0, 1.0);
    let warning = refused && (now * 5.0).fract() < 0.6;
    let empty = if warning { RED } else { NIGHT };
    let back = Paint::sticker(empty.with_alpha(0.9), 4.0);
    pen.arc(
        Vec2::ZERO,
        BOOST_RADIUS,
        18.0,
        BOOST_START,
        BOOST_SWEEP,
        cells,
        back,
    );
    let flicker = state.boosting && (now * 20.0).fract() < 0.5;
    let paint = if flicker {
        Paint::flat(WHITE).to(YELLOW)
    } else {
        Paint::flat(ORANGE).to(YELLOW)
    };
    pen.arc(
        Vec2::ZERO,
        BOOST_RADIUS,
        18.0,
        BOOST_START,
        sweep,
        cells,
        paint,
    );
    let angle = (BOOST_START - 12.0).to_radians();
    let at = Vec2::new(angle.sin(), -angle.cos()) * BOOST_RADIUS;
    let color = if warning { RED_LIT } else { YELLOW };
    pen.icon(Icon::Boost, at, 26.0, -90.0, Paint::sticker(color, 4.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asking_for_a_boost_in_vain_is_shown() {
        let asks = DriveInput {
            boost: true,
            ..default()
        };
        let boosting = VehicleState {
            boosting: true,
            ..default()
        };
        assert!(refused(&asks, &VehicleState::default()));
        assert!(!refused(&asks, &boosting));
        assert!(!refused(&DriveInput::default(), &VehicleState::default()));
    }
}
