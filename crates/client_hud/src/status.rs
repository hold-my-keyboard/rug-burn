//! What is wrong (or very right) with the car, with the time it lasts. Bottom centre.

use super::ink::{Align, Face, Icon, Paint};
use super::stage::{Anchor, Canvas};
use bevy::prelude::*;
use client_ui::color::*;
use core_sim::prelude::*;

const RADIUS: f32 = 27.0;
const PITCH: f32 = 104.0;

struct Effect {
    icon: Icon,
    label: &'static str,
    color: Color,
    /// Seconds left; 0 = not there.
    left: f32,
}

fn effects(status: &Status, loadout: &Loadout) -> [Effect; 10] {
    let flat = if status.popped != 0 { 1.0 } else { 0.0 };
    // The shield of a new car ends with its first shot, the one from a pickup does not.
    let (shield, strength) = if status.star {
        ("SHIELD", MINT)
    } else {
        ("NEW CAR", PAPER)
    };
    let effect = |icon, label, color, left| Effect {
        icon,
        label,
        color,
        left,
    };
    [
        effect(Icon::Shield, shield, strength, status.shielded),
        effect(Icon::Bolt, "CHARGED", YELLOW, status.overcharge),
        effect(
            Icon::primary(loadout.primary),
            "SUPERCHARGED",
            YELLOW,
            status.super_gun,
        ),
        effect(
            Icon::secondary(loadout.secondary),
            "SUPERCHARGED",
            ORANGE_LIT,
            status.super_item,
        ),
        effect(Icon::Emp, "NO POWER", BLUE_LIT, status.emp),
        effect(Icon::Fire, "ON FIRE", ORANGE, status.burning),
        effect(Icon::Glue, "STUCK", PAPER, status.glued),
        effect(Icon::Oil, "SLIPPERY", GREY, status.oiled),
        effect(Icon::FlatTire, "FLAT TYRE", RED_LIT, flat),
        effect(
            Icon::Crush,
            "SQUASHED",
            RED_LIT,
            if status.squash > 0.15 { 1.0 } else { 0.0 },
        ),
    ]
}

/// Longest time seen of each effect, to know how full its ring is.
#[derive(Default)]
pub struct Peaks([f32; 10]);

pub fn draw(
    mut canvas: Canvas,
    mut peaks: Local<Peaks>,
    cars: Query<(&Status, &Loadout), With<LocalVehicle>>,
) {
    let Ok((status, loadout)) = cars.single() else {
        *peaks = Peaks::default();
        return;
    };
    let now = canvas.stage.now;
    let all = effects(status, loadout);
    let mut shown = Vec::with_capacity(all.len());
    for (effect, peak) in all.into_iter().zip(&mut peaks.0) {
        if effect.left <= 0.0 {
            *peak = 0.0;
            continue;
        }
        *peak = peak.max(effect.left);
        shown.push((effect.left / *peak, effect));
    }
    let width = PITCH * (shown.len() as f32 - 1.0);
    let height = -52.0 - canvas.stage.above_plates(width + PITCH);
    let mut bottom = canvas.instrument(Anchor::Bottom);
    for (index, (share, effect)) in shown.into_iter().enumerate() {
        let mut pen = bottom.at(Vec2::new(index as f32 * PITCH - width / 2.0, height));
        let area = Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(RADIUS));
        pen.plate(area, RADIUS, 0.0, NIGHT);
        // Blinks when it is about to end.
        let ending = effect.left < 1.0 && share < 0.99 && (now * 6.0).fract() < 0.4;
        let color = if ending { WHITE } else { effect.color };
        pen.icon(effect.icon, Vec2::ZERO, 30.0, 0.0, Paint::flat(color));
        pen.arc(
            Vec2::ZERO,
            RADIUS + 1.0,
            7.0,
            0.0,
            360.0 * share,
            None,
            Paint::flat(color),
        );
        let at = Vec2::new(0.0, RADIUS + 20.0);
        let paint = Paint::sticker(WHITE, 4.0);
        pen.text(effect.label, at, 18.0, Face::Display, Align::Center, paint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_healthy_car_has_no_effects() {
        assert!(
            effects(&Status::default(), &Loadout::stock(Shell::Brickhouse))
                .iter()
                .all(|e| e.left <= 0.0)
        );
        let hurt = Status {
            burning: 2.0,
            popped: 0b10,
            ..default()
        };
        let labels: Vec<_> = effects(&hurt, &Loadout::stock(Shell::Brickhouse))
            .into_iter()
            .filter(|e| e.left > 0.0)
            .map(|e| e.label)
            .collect();
        assert_eq!(labels, ["ON FIRE", "FLAT TYRE"]);
    }

    #[test]
    fn a_shield_that_survives_a_shot_looks_different() {
        let shield = |star| {
            let status = Status {
                shielded: 2.0,
                star,
                ..default()
            };
            let all = effects(&status, &Loadout::stock(Shell::Brickhouse));
            let shown = all.into_iter().find(|e| e.left > 0.0).unwrap();
            (shown.label, shown.color)
        };
        let (picked_up, new_car) = (shield(true), shield(false));
        assert!(picked_up.0 != new_car.0 && picked_up.1 != new_car.1);
    }
}
