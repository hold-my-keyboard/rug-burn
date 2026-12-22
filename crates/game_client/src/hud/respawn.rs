//! While the player waits for a new car: who did it, with what, and how long it takes.

use super::ink::{Align, Face, Icon, Paint};
use super::roster::Roster;
use super::stage::{Anchor, Canvas};
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::prelude::*;

#[derive(Default)]
pub struct Grave {
    by: Option<SlotId>,
    source: Option<DamageSource>,
    /// Longest wait seen, to know how full the ring is.
    wait: f32,
    age: f32,
}

pub fn draw(
    mut canvas: Canvas,
    mut cues: MessageReader<FxCue>,
    mut grave: Local<Grave>,
    roster: Res<Roster>,
    state: Res<MatchState>,
    own: Query<(), With<LocalVehicle>>,
    others: Query<(&Vehicle, &Health)>,
) {
    for cue in cues.read() {
        if let FxCue::Wrecked {
            slot, by, source, ..
        } = *cue
            && roster.is_me(slot)
        {
            *grave = Grave {
                by: by.filter(|by| *by != slot),
                source: Some(source),
                ..default()
            };
        }
    }
    let Some(me) = roster.my_seat() else {
        return;
    };
    if !own.is_empty() || state.phase != MatchPhase::Live || me.respawn <= 0.0 {
        return;
    }
    grave.age += canvas.stage.dt;
    grave.wait = grave.wait.max(me.respawn);
    let mut bottom = canvas.hung(Anchor::Bottom);
    let mut card = bottom.at(Vec2::new(0.0, -62.0));
    let mut pen = card.faded(grave.age * 5.0);
    let area = Rect::from_center_size(Vec2::new(0.0, 0.0), Vec2::new(560.0, 104.0));
    pen.plate(area, 12.0, 0.0, NIGHT);

    let ring = Vec2::new(area.max.x - 56.0, 0.0);
    let share = (me.respawn / grave.wait.max(0.01)).clamp(0.0, 1.0);
    let track = Paint::flat(WHITE.with_alpha(0.14));
    pen.arc(ring, 34.0, 8.0, 0.0, 360.0, None, track);
    pen.arc(
        ring,
        34.0,
        8.0,
        0.0,
        360.0 * share,
        None,
        Paint::flat(YELLOW),
    );
    let number = format!("{:.0}", me.respawn.ceil());
    pen.text(
        &number,
        ring,
        36.0,
        Face::Display,
        Align::Center,
        Paint::flat(WHITE),
    );

    let icon = grave.source.map_or(Icon::Burst, Icon::source);
    let at = Vec2::new(area.min.x + 56.0, 0.0);
    pen.icon(icon, at, 58.0, 0.0, Paint::flat(WHITE));
    let left = area.min.x + 104.0;
    let (title, name, color) = match grave.by {
        Some(by) => ("WRECKED BY", roster.name(by), roster.color(by)),
        None => ("WRECKED", "All by yourself", PAPER),
    };
    let paint = Paint::flat(PAPER_DIM);
    pen.text(
        title,
        Vec2::new(left, -31.0),
        22.0,
        Face::Display,
        Align::Left,
        paint,
    );
    let at = Vec2::new(left, 1.0);
    pen.text(name, at, 34.0, Face::Bold, Align::Left, Paint::flat(color));
    // How much was missing: the answer to "was it close?".
    let health = grave
        .by
        .and_then(|by| others.iter().find(|(vehicle, _)| vehicle.slot == by))
        .map(|(vehicle, health)| (vehicle.spec().name, health.share()));
    if let Some((car, share)) = health {
        let text = format!("{car}, {:.0} % left", (share * 100.0).ceil());
        let at = Vec2::new(left, 36.0);
        pen.text(
            &text,
            at,
            20.0,
            Face::Bold,
            Align::Left,
            Paint::flat(PAPER_DIM),
        );
    }
}
