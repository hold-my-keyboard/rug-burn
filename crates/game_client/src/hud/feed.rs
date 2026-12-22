//! Kill feed, top right: who wrecked whom with what.

use super::ink::{Align, Cells, Face, Icon, Paint, Pen};
use super::roster::Roster;
use super::stage::{Anchor, Canvas};
use super::weapons::LEAN;
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::prelude::*;
use std::collections::VecDeque;

/// Lines on screen at once, and how long one stays.
const LINES: usize = 5;
const STAY: f32 = 6.5;
const FADE: f32 = 0.5;
/// Air between the widest line and the match bar, and how fast the lines sink below it when there is
/// no room beside it.
const AIR: f32 = 14.0;
const SINK_RATE: f32 = 12.0;
const PITCH: f32 = 46.0;
const HEIGHT: f32 = 36.0;
const TEXT: f32 = 23.0;
/// Between the words of a line, at its ends, and the size of the weapon.
const GAP: f32 = 10.0;
const EDGE: f32 = 18.0;
const ICON: f32 = 27.0;

/// One name with its colour.
type Name = (String, Color);

struct Line {
    left: Vec<Name>,
    icon: Option<Icon>,
    right: Name,
    /// The player had a part in it.
    mine: bool,
    age: f32,
    /// Row it is drawn in; slides down when a new line comes in on top.
    row: f32,
}

impl Line {
    /// The left side as it is written.
    fn names(&self) -> Vec<Name> {
        let left = self.left.iter().enumerate();
        left.map(|(index, (name, color))| match index {
            0 => (name.clone(), *color),
            _ => (format!("+ {name}"), *color),
        })
        .collect()
    }

    /// Length of its plate.
    fn width(&self, pen: &mut Pen) -> f32 {
        let mut width = pen.width(&self.right.0, TEXT, Face::Bold) + 2.0 * EDGE;
        if self.icon.is_some() {
            width += ICON + GAP;
        }
        for (name, _) in &self.names() {
            width += pen.width(name, TEXT, Face::Bold) + GAP;
        }
        width
    }
}

#[derive(Resource, Default)]
pub struct Feed(VecDeque<Line>);

impl Feed {
    fn push(&mut self, left: Vec<Name>, icon: Option<Icon>, right: Name, mine: bool) {
        self.0.push_front(Line {
            left,
            icon,
            right,
            mine,
            age: 0.0,
            row: -1.0,
        });
        self.0.truncate(LINES);
    }

    fn listen(&mut self, cue: &FxCue, roster: &Roster) {
        let name = |slot: SlotId| (roster.name(slot).to_owned(), roster.list_color(slot));
        match *cue {
            FxCue::Wrecked {
                slot, by, source, ..
            } => {
                let killer = by.filter(|by| *by != slot);
                let mine = roster.is_me(slot) || killer.is_some_and(|by| roster.is_me(by));
                let left = killer.map(name).into_iter().collect();
                self.push(left, Some(Icon::source(source)), name(slot), mine);
            }
            // The assist follows the wreck it belongs to in the same tick.
            FxCue::Assist { slot, victim } => {
                let victim = roster.name(victim);
                let line = self.0.iter_mut().find(|line| line.right.0 == victim);
                if let Some(line) = line.filter(|line| line.left.len() == 1) {
                    line.left.push(name(slot));
                    line.mine |= roster.is_me(slot);
                }
            }
            FxCue::Announce(Announcement::Joined { slot }) => {
                let (who, color) = name(slot);
                self.push(
                    vec![(who, color)],
                    None,
                    ("joined".into(), PAPER_DIM),
                    false,
                );
            }
            FxCue::Announce(Announcement::Left { slot }) => {
                let right = ("takes over a seat".into(), PAPER_DIM);
                self.push(vec![name(slot)], None, right, false);
            }
            _ => {}
        }
    }
}

pub fn listen(mut cues: MessageReader<FxCue>, roster: Res<Roster>, mut feed: ResMut<Feed>) {
    for cue in cues.read() {
        feed.listen(cue, &roster);
    }
}

pub fn draw(mut canvas: Canvas, mut feed: ResMut<Feed>, mut sunk: Local<f32>) {
    let dt = canvas.stage.dt;
    for (index, line) in feed.0.iter_mut().enumerate() {
        line.age += dt;
        line.row += (index as f32 - line.row) * (1.0 - (-dt * 16.0).exp());
    }
    feed.0.retain(|line| line.age < STAY);
    if canvas.stage.minimal {
        return;
    }
    // The longest line decides for all of them. Once they have sunk they stay down until the last one
    // has gone: a list that jumps up and down cannot be read.
    if feed.0.is_empty() {
        *sunk = 0.0;
    }
    let mut corner = canvas.hung(Anchor::TopRight);
    let longest = feed.0.iter().map(|line| line.width(&mut corner));
    let longest = longest.fold(0.0, f32::max);
    let below = canvas.stage.below_bar(longest + AIR);
    if below > *sunk {
        *sunk += (below - *sunk) * (1.0 - (-dt * SINK_RATE).exp());
    }
    let top = 24.0 + *sunk;
    let mut corner = canvas.hung(Anchor::TopRight);
    for line in &feed.0 {
        let arrive = (1.0 - line.age / 0.18).max(0.0);
        let mut row = corner.at(Vec2::new(60.0 * arrive, top + line.row.max(-0.4) * PITCH));
        let mut pen = row.faded(((STAY - line.age) / FADE).min(1.0 - arrive));
        write(&mut pen, line);
    }
}

fn write(pen: &mut Pen, line: &Line) {
    // Written from the right edge to the left; the plate goes below, so its width comes first.
    let area = Rect::new(-line.width(pen), -HEIGHT / 2.0, 0.0, HEIGHT / 2.0);
    if line.mine {
        pen.plate(area, 8.0, LEAN, NIGHT);
    } else {
        let paint = Paint::flat(NIGHT.with_alpha(0.78));
        pen.bar(area, 8.0, LEAN, 1.0, Cells::default(), paint);
    }
    let mut x = -EDGE;
    let right = Paint::flat(line.right.1);
    x -= pen.text(
        &line.right.0,
        Vec2::new(x, 0.0),
        TEXT,
        Face::Bold,
        Align::Right,
        right,
    );
    if let Some(icon) = line.icon {
        x -= GAP + ICON / 2.0;
        pen.icon(icon, Vec2::new(x, 0.0), ICON, 0.0, Paint::flat(WHITE));
        x -= ICON / 2.0;
    }
    for (name, color) in line.names().iter().rev() {
        x -= GAP;
        let paint = Paint::flat(*color);
        x -= pen.text(
            name,
            Vec2::new(x, 0.0),
            TEXT,
            Face::Bold,
            Align::Right,
            paint,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::super::ink::Ink;
    use super::super::roster::tests::roster;
    use super::*;

    fn wrecked(slot: u8, by: Option<u8>) -> FxCue {
        FxCue::Wrecked {
            slot: SlotId(slot),
            by: by.map(SlotId),
            source: DamageSource::Ram,
            point: Vec3::ZERO,
        }
    }

    #[test]
    fn wrecks_and_helpers_become_one_line() {
        let roster = roster(false);
        let mut feed = Feed::default();
        feed.listen(&wrecked(2, Some(1)), &roster);
        let assist = FxCue::Assist {
            slot: SlotId(0),
            victim: SlotId(2),
        };
        feed.listen(&assist, &roster);
        assert_eq!(feed.0.len(), 1);
        let line = &feed.0[0];
        assert_eq!(line.left.len(), 2);
        assert_eq!(line.right.0, "Driver 2");
        assert!(line.mine, "the player helped");
        assert!(line.names()[1].0.starts_with("+ "));
        // Its plate is as long as all of its words, or it would run into the match bar unnoticed.
        let mut ink = Ink::new();
        let mut pen = ink.pen(Vec2::ZERO, 1.0, 1.0);
        let name = pen.width("Driver 2", TEXT, Face::Bold);
        let length = line.width(&mut pen);
        assert!(
            length > 3.0 * name + ICON,
            "{length} for three times {name}"
        );
    }

    #[test]
    fn a_fall_has_no_killer() {
        let roster = roster(false);
        let mut feed = Feed::default();
        feed.listen(&wrecked(3, None), &roster);
        feed.listen(&wrecked(3, Some(3)), &roster);
        assert!(feed.0.iter().all(|line| line.left.is_empty() && !line.mine));
        for _ in 0..9 {
            feed.listen(&wrecked(1, Some(0)), &roster);
        }
        assert_eq!(feed.0.len(), LINES);
    }
}
