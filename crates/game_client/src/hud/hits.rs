//! The answers to a hit: a mark in the crosshair and the damage as a number when the player lands
//! one, a red arc on the side it came from when the player takes one.

use super::eye::{Eye, compass};
use super::ink::{Align, Face, Icon, Paint};
use super::roster::Roster;
use super::stage::{Canvas, Stage};
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::prelude::*;

/// Seconds a hit mark stays.
const MARK_TIME: f32 = 0.22;
const KILL_TIME: f32 = 0.6;
/// Hits on the same car within this time add up to one number.
const TALLY_TIME: f32 = 0.9;
/// Seconds an arc shows where damage came from.
const HURT_TIME: f32 = 1.3;
const HURT_RADIUS: f32 = 170.0;
/// Hits from the same side within this angle make one stronger arc, in degrees.
const SAME_SIDE: f32 = 25.0;

struct Tally {
    victim: SlotId,
    /// Follows the car while there is one.
    point: Vec3,
    amount: f32,
    age: f32,
    killed: bool,
}

struct Hurt {
    from: Vec3,
    amount: f32,
    age: f32,
}

#[derive(Resource, Default)]
pub struct Hits {
    mark: f32,
    kill: f32,
    weight: f32,
    tallies: Vec<Tally>,
    hurts: Vec<Hurt>,
}

impl Hits {
    fn landed(&mut self, victim: SlotId, point: Vec3, amount: f32, killed: bool, mark: bool) {
        if mark {
            self.mark = MARK_TIME;
            self.weight = (amount / 40.0).clamp(0.0, 1.0);
        }
        if killed {
            self.kill = KILL_TIME;
        }
        let open = self
            .tallies
            .iter_mut()
            .find(|t| t.victim == victim && !t.killed);
        if let Some(tally) = open {
            tally.amount += amount;
            tally.age = 0.0;
            tally.killed = killed;
            tally.point = point;
        } else {
            self.tallies.push(Tally {
                victim,
                point,
                amount,
                age: 0.0,
                killed,
            });
        }
    }

    fn taken(&mut self, eye: &Eye, at: Vec3, from: Vec3, amount: f32) {
        let angle = eye.bearing(at, from);
        let same = self.hurts.iter_mut().find(|hurt| {
            let off = (eye.bearing(at, hurt.from) - angle + 180.0).rem_euclid(360.0) - 180.0;
            off.abs() < SAME_SIDE
        });
        if let Some(hurt) = same {
            // Old damage fades from the arc as it does from the picture.
            hurt.amount = hurt.amount * (1.0 - hurt.age / HURT_TIME) + amount;
            hurt.age = 0.0;
            hurt.from = from;
        } else {
            self.hurts.push(Hurt {
                from,
                amount,
                age: 0.0,
            });
        }
    }

    fn pass(&mut self, dt: f32) {
        self.mark = (self.mark - dt).max(0.0);
        self.kill = (self.kill - dt).max(0.0);
        for tally in &mut self.tallies {
            tally.age += dt;
        }
        for hurt in &mut self.hurts {
            hurt.age += dt;
        }
        self.tallies.retain(|t| t.age < TALLY_TIME);
        self.hurts.retain(|h| h.age < HURT_TIME);
    }
}

pub fn feel(
    mut cues: MessageReader<FxCue>,
    stage: Res<Stage>,
    eye: Res<Eye>,
    roster: Res<Roster>,
    cars: Query<(&Vehicle, &GlobalTransform)>,
    mut hits: ResMut<Hits>,
) {
    hits.pass(stage.dt);
    let place = |slot: SlotId| {
        cars.iter()
            .find(|(vehicle, _)| vehicle.slot == slot)
            .map(|(_, transform)| transform.translation())
    };
    for cue in cues.read() {
        let FxCue::Hit {
            victim,
            by,
            source,
            amount,
            point,
            killed,
            ..
        } = *cue
        else {
            continue;
        };
        if roster.is_me(victim) {
            // Fire has no side it comes from.
            if source != DamageSource::Fire {
                let at = place(victim).unwrap_or(point);
                let from = by.and_then(place).filter(|_| by != Some(victim));
                hits.taken(&eye, at, from.unwrap_or(point), amount);
            }
        } else if by.is_some_and(|by| roster.is_me(by)) {
            // Somebody who burns loses health ten times a second. That counts, but it is not a hit.
            let mark = source != DamageSource::Fire;
            hits.landed(victim, point, amount, killed, mark);
        }
    }
    for tally in &mut hits.tallies {
        if let Some(at) = place(tally.victim) {
            tally.point = at;
        }
    }
}

pub fn draw(
    mut canvas: Canvas,
    eye: Res<Eye>,
    hits: Res<Hits>,
    cars: Query<&GlobalTransform, With<LocalVehicle>>,
) {
    for tally in &hits.tallies {
        let Some(at) = eye.visible(tally.point + Vec3::Y * 3.5, 30.0) else {
            continue;
        };
        let life = tally.age / TALLY_TIME;
        let pop = 1.0 + 0.5 * (1.0 - tally.age / 0.12).max(0.0);
        let size = (26.0 + tally.amount * 0.12).min(44.0);
        let mut spot = canvas.spot(at + Vec2::new(34.0, -30.0 - 26.0 * life));
        let mut pen = spot.faded(3.0 * (1.0 - life));
        let color = if tally.killed { YELLOW } else { WHITE };
        let text = format!("{:.0}", tally.amount.max(1.0));
        let paint = Paint::sticker(color, 4.0);
        pen.sized(pop)
            .text(&text, Vec2::ZERO, size, Face::Display, Align::Left, paint);
    }

    let mut pen = canvas.spot(eye.center());
    if hits.kill > 0.0 {
        let life = 1.0 - hits.kill / KILL_TIME;
        let size = 74.0 * (1.0 + 0.6 * (1.0 - life * 5.0).max(0.0));
        let paint = Paint::flat(RED_LIT).rim(4.0);
        pen.faded(2.0 * (1.0 - life))
            .icon(Icon::Cross, Vec2::ZERO, size, 0.0, paint);
    } else if hits.mark > 0.0 {
        let life = 1.0 - hits.mark / MARK_TIME;
        let reach = 15.0 + 7.0 * hits.weight + 8.0 * (1.0 - life);
        let paint = Paint::flat(WHITE).rim(3.0);
        let mut pen = pen.faded(1.6 * (1.0 - life));
        for corner in 0..4 {
            let out = compass(45.0 + corner as f32 * 90.0);
            pen.line(
                out * reach,
                out * (reach + 13.0 + 6.0 * hits.weight),
                5.0,
                paint,
            );
        }
    }

    let Ok(me) = cars.single() else {
        return;
    };
    for hurt in &hits.hurts {
        let angle = eye.bearing(me.translation(), hurt.from);
        let sweep = (26.0 + hurt.amount * 0.9).min(80.0);
        let width = (12.0 + hurt.amount * 0.12).min(22.0);
        let fresh = 1.0 - hurt.age / HURT_TIME;
        let mut pen = pen.faded(1.4 * fresh);
        let paint = Paint::flat(RED).rim(3.5);
        pen.arc(
            Vec2::ZERO,
            HURT_RADIUS,
            width,
            angle - sweep / 2.0,
            sweep,
            None,
            paint,
        );
        let tip = compass(angle) * (HURT_RADIUS + width / 2.0 + 17.0);
        pen.icon(Icon::Arrow, tip, 27.0, angle, paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_of_nails_is_one_number() {
        let mut hits = Hits::default();
        for _ in 0..10 {
            hits.landed(SlotId(3), Vec3::ZERO, 3.0, false, true);
            hits.pass(0.07);
        }
        assert_eq!(hits.tallies.len(), 1);
        assert!((hits.tallies[0].amount - 30.0).abs() < 1e-3);
        hits.landed(SlotId(3), Vec3::ZERO, 3.0, true, true);
        hits.landed(SlotId(4), Vec3::ZERO, 5.0, false, false);
        assert_eq!(hits.tallies.len(), 2);
        hits.pass(TALLY_TIME);
        assert!(hits.tallies.is_empty() && hits.mark == 0.0);
    }

    #[test]
    fn damage_from_one_side_is_one_arc() {
        let eye = Eye::default();
        let mut hits = Hits::default();
        hits.taken(&eye, Vec3::ZERO, Vec3::new(0.0, 0.0, -50.0), 5.0);
        hits.taken(&eye, Vec3::ZERO, Vec3::new(4.0, 0.0, -50.0), 5.0);
        assert_eq!(hits.hurts.len(), 1);
        assert_eq!(hits.hurts[0].amount, 10.0);
    }
}
