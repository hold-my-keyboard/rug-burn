//! Missiles on their way to the player: an arrow around the crosshair, a mark on the missile, and a
//! warning when a seeker locks on.

use super::eye::{Eye, compass};
use super::ink::{Align, Face, Icon, Paint};
use super::roster::Roster;
use super::stage::Canvas;
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::prelude::*;

/// The arrows sit on a circle of this size around the crosshair, below the clock.
const RADIUS: f32 = 215.0;
/// How far below the crosshair the words stand, over the roof of the own car.
const WORDS: f32 = 178.0;
/// Seconds the warning of a new lock stays.
const WARNING: f32 = 1.4;

#[derive(Default)]
pub struct Warning {
    left: f32,
}

pub fn draw(
    mut canvas: Canvas,
    mut cues: MessageReader<FxCue>,
    mut warning: Local<Warning>,
    eye: Res<Eye>,
    roster: Res<Roster>,
    shots: Query<(&Projectile, &GlobalTransform)>,
    cars: Query<&GlobalTransform, With<LocalVehicle>>,
) {
    let (now, dt) = (canvas.stage.now, canvas.stage.dt);
    warning.left = (warning.left - dt).max(0.0);
    for cue in cues.read() {
        if let FxCue::LockOn { target, .. } = *cue
            && roster.is_me(target)
        {
            warning.left = WARNING;
        }
    }
    let Ok(me) = cars.single() else {
        warning.left = 0.0;
        return;
    };
    let me = me.translation();
    let mut closest = f32::INFINITY;
    for (shot, place) in &shots {
        let hunts_me = shot.kind == ProjectileKind::Missile && shot.target == roster.me;
        if !hunts_me || roster.is_me(shot.owner) {
            continue;
        }
        let at = place.translation();
        let distance = at.distance(me);
        closest = closest.min(distance);
        // The nearer, the faster it blinks.
        let rate = (240.0 / distance.max(15.0)).clamp(2.0, 12.0);
        let color = if (now * rate).fract() < 0.5 {
            RED
        } else {
            WHITE
        };
        if let Some(spot) = eye.visible(at, 40.0) {
            let mut pen = canvas.spot(spot);
            pen.arc(
                Vec2::ZERO,
                24.0,
                5.0,
                0.0,
                360.0,
                None,
                Paint::flat(color).rim(3.0),
            );
        }
        let angle = eye.bearing(me, at);
        let mut pen = canvas.spot(eye.sight());
        let paint = Paint::sticker(color, 4.0);
        pen.icon(
            Icon::Missile,
            compass(angle) * RADIUS,
            38.0,
            angle + 135.0,
            paint,
        );
        pen.icon(
            Icon::Arrow,
            compass(angle) * (RADIUS + 42.0),
            34.0,
            angle,
            paint,
        );
    }
    if warning.left > 0.0 || closest.is_finite() {
        let text = if closest.is_finite() {
            "MISSILE!"
        } else {
            "LOCKED ON"
        };
        let mut pen = canvas.spot(eye.sight());
        if (now * 5.0).fract() < 0.7 {
            let (at, paint) = (Vec2::new(0.0, WORDS), Paint::sticker(RED_LIT, 5.0));
            pen.text(text, at, 34.0, Face::Display, Align::Center, paint);
        }
    }
}
