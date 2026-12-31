//! What the player looks at most: where shots go, how ready the gun is, what the seeker sees.
//!
//! The crosshair stands where the aim line meets the picture, above its middle. A small ring runs
//! after it: that is where the gun points while the turret still turns. It stays on a rival beside
//! the crosshair when the gun goes there by itself, and both take the colour of that rival.

use super::eye::{Eye, compass};
use super::ink::{Align, Cells, Face, Icon, Paint, Pen};
use super::roster::Roster;
use super::stage::Canvas;
use super::weapons::{HOT, readiness};
use bevy::prelude::*;
use client_camera::Aim;
use client_ui::color::*;
use core_sim::combat::RAIL_MIN_CHARGE;
use core_sim::combat::aim::effective_range;
use core_sim::prelude::*;

/// The two gauges beside the crosshair: heat on the right, rounds on the left.
const GAUGE_RADIUS: f32 = 58.0;
const GAUGE_WIDTH: f32 = 6.0;
const GAUGE_SWEEP: f32 = 76.0;
/// Smallest and largest lock box, half its width.
const BOX: (f32, f32) = (26.0, 150.0);
/// How far below the crosshair it says how long weapons stay locked.
const TRUCE: f32 = 90.0;

type Shooter<'a> = (
    &'a Loadout,
    &'a VehicleState,
    &'a PrimaryState,
    &'a SecondaryState,
    &'a Status,
);

/// What there is to say about the truce at the start of a race. Before the green light nothing: the
/// seconds do not run yet, and the plates of the weapons say that they are locked.
fn truce(state: &MatchState, config: &MatchConfig) -> Option<String> {
    let left = state.weapons_locked_for(config).ceil();
    (state.phase == MatchPhase::Live && left > 0.0).then(|| format!("WEAPONS IN {left:.0}"))
}

/// Light marks with a dark rim show on carpet and under the bed alike.
fn mark(color: Color) -> Paint {
    Paint::flat(color).rim(2.5).rim_color(INK.with_alpha(0.95))
}

pub fn draw(
    mut canvas: Canvas,
    eye: Res<Eye>,
    aim: Res<Aim>,
    roster: Res<Roster>,
    (state, config): (Res<MatchState>, Res<MatchConfig>),
    cars: Query<Shooter, With<LocalVehicle>>,
    others: Query<(&Vehicle, &GlobalTransform)>,
) {
    let Ok((loadout, vehicle, primary, secondary, status)) = cars.single() else {
        return;
    };
    let (now, scale, minimal) = (canvas.stage.now, canvas.stage.scale, canvas.stage.minimal);
    if let Some(target) = secondary.lock {
        let seen = others.iter().find(|(other, _)| other.slot == target);
        if let Some((other, place)) = seen {
            lock_box(
                &mut canvas,
                &eye,
                other,
                place,
                secondary.lock_progress,
                now,
            );
        }
    }
    if !aim.active {
        return;
    }
    // For shots that take their time the ring ahead of the rival says it already.
    let held = aim.held.filter(|_| aim.lead.is_none());
    if (held.is_some() || !aim.settled)
        && let Some(at) = eye.visible(aim.gun_point, 20.0)
    {
        let color = held.map_or(WHITE, |slot| roster.color(slot));
        let paint = mark(color.with_alpha(0.75));
        canvas
            .spot(at)
            .arc(Vec2::ZERO, 7.0, 3.0, 0.0, 360.0, None, paint);
    }
    if let Some(lead) = aim.lead {
        let target = others.iter().find(|(other, _)| other.slot == lead.slot);
        if let Some((other, place)) = target {
            let held = aim.held == Some(lead.slot);
            lead_mark(&mut canvas, &eye, other, place, lead.point, held);
        }
    }
    let locked = state.weapons_locked_for(&config) > 0.0;
    let weak = status.emp > 0.0 || vehicle.overheated || locked;
    let color = if weak {
        GREY
    } else {
        let rival = aim.held.or(aim.target);
        rival.map_or(WHITE, |slot| roster.color(slot))
    };
    let mut pen = canvas.spot(eye.sight());
    let blocked = aim.blocked.is_some();
    // The gun only goes to rivals it can reach.
    let reach =
        aim.held.is_some() || aim.distance <= effective_range(loadout.primary, loadout.shell);
    let strength = match (blocked || weak, reach) {
        (true, _) => 0.55,
        (_, false) => 0.75,
        _ => 1.0,
    };
    let gun = Gun {
        weapon: loadout.primary,
        state: primary,
        // Half-angles become pixels of this pen.
        focal: eye.focal / scale,
        now,
    };
    gun.reticle(&mut pen.faded(strength), color);
    gauges(&mut pen, vehicle, secondary, minimal, now);
    if let Some(words) = truce(&state, &config) {
        let (at, paint) = (Vec2::new(0.0, TRUCE), Paint::sticker(PAPER, 4.0));
        pen.text(&words, at, 24.0, Face::Display, Align::Center, paint);
    }
    if let Some(at) = aim.blocked.and_then(|point| eye.visible(point, 10.0)) {
        let paint = Paint::sticker(RED_LIT, 4.0);
        canvas
            .spot(at)
            .icon(Icon::Cross, Vec2::ZERO, 24.0, 0.0, paint);
    }
}

struct Gun<'a> {
    weapon: PrimaryWeapon,
    state: &'a PrimaryState,
    focal: f32,
    now: f32,
}

impl Gun<'_> {
    fn reticle(&self, pen: &mut Pen, color: Color) {
        let paint = mark(color);
        let (ready, _) = readiness(self.weapon, self.state);
        match self.weapon {
            PrimaryWeapon::NailGatling => {
                pen.disc(Vec2::ZERO, 2.5, paint);
                // The ticks stand where the scatter ends.
                let gap = (self.state.spread * self.focal).max(8.0);
                for quarter in 0..4 {
                    let out = compass(quarter as f32 * 90.0);
                    pen.line(out * gap, out * (gap + 12.0), 4.0, paint);
                }
                let spin = self.state.charge.clamp(0.0, 1.0);
                let radius = gap + 20.0;
                for third in 0..3 {
                    let start = self.now * 540.0 * spin + third as f32 * 120.0;
                    let paint = Paint::flat(color.with_alpha(0.75));
                    pen.arc(Vec2::ZERO, radius, 3.0, start, 55.0 * spin, None, paint);
                }
            }
            PrimaryWeapon::Mortar => {
                pen.disc(Vec2::ZERO, 3.0, paint);
                self.reload(pen, 22.0, ready, color);
                for side in [-1.0, 1.0] {
                    let from = Vec2::new(side * 31.0, 0.0);
                    pen.line(from, from + Vec2::X * side * 12.0, 4.0, paint);
                }
            }
            PrimaryWeapon::RailZapper => {
                pen.disc(Vec2::ZERO, 2.5, paint);
                // Two brackets close like the jaws of a vice while the coil charges.
                let gap = 36.0 - 22.0 * self.state.charge.clamp(0.0, 1.0);
                let ripe = self.state.charge >= RAIL_MIN_CHARGE;
                let full = self.state.charge >= 1.0 && (self.now * 12.0).fract() < 0.5;
                let paint = match (full, ripe) {
                    (true, _) => mark(WHITE),
                    (_, true) => mark(YELLOW),
                    _ => paint,
                };
                for side in [-1.0, 1.0] {
                    let x = side * gap;
                    let inward = Vec2::X * -side * 7.0;
                    let (top, bottom) = (Vec2::new(x, -15.0), Vec2::new(x, 15.0));
                    pen.line(top + inward, top, 4.0, paint);
                    pen.line(bottom + inward, bottom, 4.0, paint);
                    pen.line(top, bottom, 4.0, paint);
                }
                if ready < 1.0 && self.state.charge <= 0.0 {
                    self.reload(pen, 48.0, ready, color);
                }
            }
            PrimaryWeapon::Torch => {
                pen.disc(Vec2::ZERO, 2.5, paint);
                let radius = (self.state.spread * self.focal).clamp(40.0, 210.0);
                for quarter in 0..4 {
                    let start = 25.0 + quarter as f32 * 90.0;
                    pen.arc(Vec2::ZERO, radius, 4.0, start, 40.0, None, paint);
                }
            }
            PrimaryWeapon::SawLauncher => {
                pen.disc(Vec2::ZERO, 3.0, paint);
                // Wide and flat, like the blade that flies.
                for side in [-1.0, 1.0] {
                    let from = Vec2::new(side * 16.0, 0.0);
                    let to = Vec2::new(side * 44.0, 0.0);
                    pen.line(from, to, 4.0, paint);
                    pen.line(to, to + Vec2::new(0.0, side * 8.0), 4.0, paint);
                }
                let charge = self.state.charge.clamp(0.0, 1.0);
                if charge > 0.0 {
                    // A ring that fills while the blade spins up, and flashes when there is no more to gain.
                    let full = charge >= 1.0 && (self.now * 12.0).fract() < 0.5;
                    let paint = mark(if full { WHITE } else { YELLOW });
                    let back = Paint::flat(color.with_alpha(0.35));
                    pen.arc(Vec2::ZERO, 26.0, 3.5, 0.0, 360.0, None, back);
                    pen.arc(Vec2::ZERO, 26.0, 6.0, 0.0, 360.0 * charge, None, paint);
                } else {
                    self.reload(pen, 26.0, ready, color);
                }
            }
        }
    }

    /// A ring that closes while the next round is loaded.
    fn reload(&self, pen: &mut Pen, radius: f32, ready: f32, color: Color) {
        let paint = if ready < 1.0 {
            Paint::flat(color.with_alpha(0.35))
        } else {
            mark(color)
        };
        pen.arc(Vec2::ZERO, radius, 3.5, 0.0, 360.0, None, paint);
        if ready < 1.0 {
            pen.arc(
                Vec2::ZERO,
                radius,
                5.0,
                0.0,
                360.0 * ready,
                None,
                mark(color),
            );
        }
    }
}

fn gauges(pen: &mut Pen, vehicle: &VehicleState, item: &SecondaryState, minimal: bool, now: f32) {
    let half = GAUGE_SWEEP / 2.0;
    let back = Paint::flat(INK.with_alpha(0.45));
    let heat = if vehicle.overheated {
        1.0
    } else {
        vehicle.heat.clamp(0.0, 1.0)
    };
    if heat > 0.04 || !minimal {
        // Both gauges fill from the bottom up.
        pen.arc(
            Vec2::ZERO,
            GAUGE_RADIUS,
            GAUGE_WIDTH + 4.0,
            90.0 - half,
            GAUGE_SWEEP,
            None,
            back,
        );
        let alarm = heat > HOT && (now * 6.0).fract() < 0.5;
        let color = match (alarm, vehicle.overheated) {
            (true, _) => WHITE,
            (_, true) => RED,
            _ => YELLOW.mix(&RED, ((heat - 0.35) / 0.5).clamp(0.0, 1.0)),
        };
        let sweep = GAUGE_SWEEP * heat;
        let start = 90.0 + half - sweep;
        pen.arc(
            Vec2::ZERO,
            GAUGE_RADIUS,
            GAUGE_WIDTH,
            start,
            sweep,
            None,
            Paint::flat(color),
        );
    }
    if vehicle.overheated {
        let at = Vec2::new(GAUGE_RADIUS + 14.0, 0.0);
        pen.text(
            "HOT",
            at,
            24.0,
            Face::Display,
            Align::Left,
            Paint::sticker(RED_LIT, 4.0),
        );
    }
    let count = u32::from(item.max_ammo.max(item.ammo)).max(1);
    let cells = Some((Cells { count, gap: 4.0 }, GAUGE_SWEEP));
    pen.arc(
        Vec2::ZERO,
        GAUGE_RADIUS,
        GAUGE_WIDTH + 4.0,
        270.0 - half,
        GAUGE_SWEEP,
        None,
        back,
    );
    let sweep = GAUGE_SWEEP * f32::from(item.ammo) / count as f32;
    let color = if item.cooldown > 0.0 { GREY } else { WHITE };
    let paint = Paint::flat(color);
    pen.arc(
        Vec2::ZERO,
        GAUGE_RADIUS,
        GAUGE_WIDTH,
        270.0 - half,
        sweep,
        cells,
        paint,
    );
}

/// Where to aim at somebody who moves: a ring ahead of the car, tied to it by a line. Lights up
/// when the crosshair is in it, or close enough for the gun to go there by itself (`held`).
fn lead_mark(
    canvas: &mut Canvas,
    eye: &Eye,
    target: &Vehicle,
    place: &GlobalTransform,
    point: Vec3,
    held: bool,
) {
    const RING: f32 = 11.0;
    const LONG: f32 = 600.0;
    let middle = place.translation() + place.up() * target.spec().size.y / 2.0;
    let (Some(at), Some(car)) = (eye.visible(point, 10.0), eye.visible(middle, 0.0)) else {
        return;
    };
    let scale = canvas.stage.scale;
    let hit = held || at.distance(eye.sight()) < RING * scale;
    let mut pen = canvas.spot(at);
    let car = (car - at) / scale;
    // Somebody who stands still needs no lead.
    if car.length() > RING * 1.6 {
        let from = car.normalize_or_zero() * (RING + 3.0);
        // Across half of the screen a strong line would only be in the way.
        let alpha = 0.5 * (1.0 - car.length() / LONG).clamp(0.2, 1.0);
        pen.line(from, car, 2.0, Paint::flat(YELLOW.with_alpha(alpha)));
    }
    let paint = mark(if hit { WHITE } else { YELLOW });
    pen.arc(Vec2::ZERO, RING, 3.5, 0.0, 360.0, None, paint);
    if hit {
        pen.disc(Vec2::ZERO, 4.0, paint);
    }
}

/// Four corners that turn and close around the target until the missile has it.
fn lock_box(
    canvas: &mut Canvas,
    eye: &Eye,
    target: &Vehicle,
    place: &GlobalTransform,
    progress: f32,
    now: f32,
) {
    let size = target.spec().size;
    let middle = place.translation() + place.up() * size.y / 2.0;
    let Some(at) = eye.visible(middle, 0.0) else {
        return;
    };
    let scale = canvas.stage.scale;
    let distance = eye.position.distance(middle).max(1.0);
    let half = (size.length() * 0.42 * eye.focal / distance / scale).clamp(BOX.0, BOX.1);
    let open = (1.0 - progress).clamp(0.0, 1.0);
    let locked = progress >= 1.0;
    let color = match (locked, (now * 8.0).fract() < 0.5) {
        (true, true) => WHITE,
        (true, false) => RED_LIT,
        _ => YELLOW,
    };
    let half = half * (1.0 + open * 0.9);
    let turn = Vec2::from_angle(open * 90f32.to_radians());
    let arm = half * 0.42;
    // On the side that is away from the crosshair, or the word would cover it.
    let side = if at.x < eye.sight().x { -1.0 } else { 1.0 };
    let mut pen = canvas.spot(at);
    // All rims first, so that the two lines of a corner melt into one.
    for (width, paint) in [
        (10.0, Paint::flat(INK.with_alpha(0.95))),
        (5.0, Paint::flat(color)),
    ] {
        for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            let corner = Vec2::new(x, y) * half;
            let place = |p: Vec2| turn.rotate(p);
            pen.line(
                place(corner),
                place(corner - Vec2::X * x * arm),
                width,
                paint,
            );
            pen.line(
                place(corner),
                place(corner - Vec2::Y * y * arm),
                width,
                paint,
            );
        }
    }
    if locked {
        let align = if side < 0.0 {
            Align::Right
        } else {
            Align::Left
        };
        let beside = Vec2::new(side * (half + 12.0), 0.0);
        let paint = Paint::sticker(color, 4.0);
        pen.text("LOCKED", beside, 22.0, Face::Display, align, paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_the_seconds_of_the_truce() {
        let race = MatchConfig::for_mode(GameMode::RaceToKill);
        let mut state = MatchState {
            phase: MatchPhase::Countdown,
            clock: 2.0,
            ..default()
        };
        assert_eq!(truce(&state, &race), None, "they do not run yet");
        state.phase = MatchPhase::Live;
        state.elapsed = MatchState::RACE_TRUCE - 4.2;
        assert_eq!(truce(&state, &race).unwrap(), "WEAPONS IN 5");
        assert_eq!(truce(&state, &MatchConfig::default()), None, "no truce");
        state.elapsed = MatchState::RACE_TRUCE;
        assert_eq!(truce(&state, &race), None, "over");
    }
}
