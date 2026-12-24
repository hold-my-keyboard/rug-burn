//! Top centre: the clock, and whatever tells who is winning in this mode.

use super::announcer::lap_time;
use super::ink::{Align, Cells, Face, Icon, Paint, Pen};
use super::roster::{Roster, ordinal, team_color};
use super::stage::{Anchor, Canvas};
use super::weapons::LEAN;
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::modes::TEAM_NAMES;
use core_sim::prelude::*;

/// From here on the clock is red.
const HURRY: f32 = 30.0;
/// Middle of the row below the top edge.
const ROW: f32 = 18.0;
/// The wrong-way sign hangs this far below the bar, clear of both lines of the announcer and of the
/// crosshair.
const SIGN: f32 = 245.0;
const CLOCK: Vec2 = Vec2::new(150.0, 56.0);
const SIDE_HEIGHT: f32 = 46.0;
/// The plates at both sides begin here, measured from the middle.
const SIDE: f32 = 94.0;
/// Length of a team's box, and the size of the name in it. Both names fit beside a score of three
/// digits.
const TEAM_WIDTH: f32 = 262.0;
const TEAM_TEXT: f32 = 21.0;

pub fn draw(
    mut canvas: Canvas,
    state: Res<MatchState>,
    config: Res<MatchConfig>,
    arena: Res<ArenaInfo>,
    roster: Res<Roster>,
) {
    if !matches!(state.phase, MatchPhase::Live | MatchPhase::Over) {
        return;
    }
    let now = canvas.stage.now;
    let mut top = canvas.hung(Anchor::Top);
    let mut pen = top.at(Vec2::new(0.0, ROW));
    let bar = Bar {
        state: &state,
        config: &config,
        arena: &arena,
        roster: &roster,
        now,
    };
    let racing = config.mode == GameMode::RaceToKill;
    match (config.has_teams(), racing) {
        (true, _) => bar.teams(&mut pen),
        (_, true) => bar.race(&mut pen),
        _ => bar.solo(&mut pen),
    }
    if config.mode == GameMode::KingOfTheDresser {
        bar.zone(&mut pen);
    }
    bar.clock(&mut pen);
}

struct Bar<'a> {
    state: &'a MatchState,
    config: &'a MatchConfig,
    arena: &'a ArenaInfo,
    roster: &'a Roster,
    now: f32,
}

impl Bar<'_> {
    fn clock(&self, pen: &mut Pen) {
        let state = self.state;
        let racing = self.config.mode == GameMode::RaceToKill;
        let hurry = state.sudden_death || state.closing || state.clock <= HURRY;
        let area = Rect::from_center_size(Vec2::ZERO, CLOCK);
        pen.plate(area, 10.0, LEAN, if hurry { RED } else { NIGHT });
        let mut text = clock(state.clock);
        if racing && !state.closing {
            // A race is about the lap; the time limit only matters at the very end.
            if let Some(me) = self.roster.my_seat() {
                let lap = state.elapsed - me.score.lap_started;
                text = clock_up(if me.score.finish > 0 {
                    me.score.finish_time
                } else {
                    lap
                });
            }
        }
        let beat = if hurry {
            1.0 + 0.1 * (1.0 - self.now.fract()).powi(4)
        } else {
            1.0
        };
        let paint = Paint::flat(WHITE);
        pen.sized(beat)
            .text(&text, Vec2::ZERO, 42.0, Face::Display, Align::Center, paint);
        let double = state.wreck_value(self.config) > 1;
        if double {
            let mut tag = pen.at(Vec2::new(0.0, 47.0));
            let paint = Paint::sticker(YELLOW, 4.0);
            tag.text(
                "DOUBLE POINTS",
                Vec2::ZERO,
                22.0,
                Face::Display,
                Align::Center,
                paint,
            );
        }
    }

    /// The player on the left, the one to beat (or the one behind) on the right.
    fn solo(&self, pen: &mut Pen) {
        let ranking = self.roster.ranking();
        let Some(place) = ranking.iter().position(|s| self.roster.is_me(s.slot)) else {
            return;
        };
        let mine = ranking[place];
        let area = Rect::new(-SIDE - 176.0, -SIDE_HEIGHT / 2.0, -SIDE, SIDE_HEIGHT / 2.0);
        pen.plate(area, 8.0, LEAN, NIGHT);
        let points = Paint::flat(WHITE);
        let at = Vec2::new(area.max.x - 16.0, 0.0);
        let text = mine.score.points.to_string();
        pen.text(&text, at, 34.0, Face::Display, Align::Right, points);
        let at = Vec2::new(area.min.x + 20.0, 0.0);
        let color = if place == 0 { YELLOW } else { PAPER };
        pen.text(
            &ordinal(place + 1),
            at,
            32.0,
            Face::Display,
            Align::Left,
            Paint::flat(color),
        );

        let Some(rival) = ranking.get(usize::from(place == 0)) else {
            return;
        };
        let area = Rect::new(SIDE, -SIDE_HEIGHT / 2.0, SIDE + 256.0, SIDE_HEIGHT / 2.0);
        pen.plate(area, 8.0, LEAN, NIGHT);
        let at = Vec2::new(area.min.x + 16.0, 0.0);
        let text = rival.score.points.to_string();
        let width = pen.text(&text, at, 34.0, Face::Display, Align::Left, points);
        let at = Vec2::new(at.x + width + 14.0, 0.0);
        let name = fit(pen, &rival.name, 22.0, area.max.x - at.x - 14.0);
        let color = Paint::flat(self.roster.list_color(rival.slot));
        pen.text(&name, at, 22.0, Face::Bold, Align::Left, color);
    }

    /// A box in the colour of each team: its points at the clock, its name at the outer end. It fills
    /// up from the clock outwards.
    fn teams(&self, pen: &mut Pen) {
        let limit = self.config.score_limit.max(1) as f32;
        for team in 0..2u8 {
            let own = self.roster.my_team() == Some(team);
            let side = if team == 0 { -1.0 } else { 1.0 };
            let score = self.state.team_score[usize::from(team)];
            let area = Rect::from_corners(
                Vec2::new(side * SIDE, -SIDE_HEIGHT / 2.0),
                Vec2::new(side * (SIDE + TEAM_WIDTH), SIDE_HEIGHT / 2.0),
            );
            let color = team_color(team);
            // Dark enough for white letters, and still the colour of the team before the first point.
            pen.plate(area, 8.0, LEAN, color.mix(&NIGHT, 0.62));
            let share = (score as f32 / limit).min(1.0);
            let inner = area.inflate(-5.0);
            if self.config.score_limit > 0 && share > 0.0 {
                let mut fill = inner;
                let length = inner.width() * share;
                if team == 0 {
                    fill.min.x = inner.max.x - length;
                } else {
                    fill.max.x = inner.min.x + length;
                }
                pen.bar(fill, 5.0, LEAN, 1.0, Cells::default(), Paint::flat(color));
            }
            let (align, x) = if team == 0 {
                (Align::Right, area.max.x - 18.0)
            } else {
                (Align::Left, area.min.x + 18.0)
            };
            let paint = Paint::flat(WHITE).rim(4.0);
            let used = pen.text(
                &score.to_string(),
                Vec2::new(x, 0.0),
                38.0,
                Face::Display,
                align,
                paint,
            );
            let (align, x) = if team == 0 {
                (Align::Left, area.min.x + 20.0)
            } else {
                (Align::Right, area.max.x - 20.0)
            };
            let name = fit(pen, &team_name(team), TEAM_TEXT, name_room(used));
            let paint = Paint::flat(if own { YELLOW } else { WHITE }).rim(3.5);
            pen.text(
                &name,
                Vec2::new(x, 0.0),
                TEAM_TEXT,
                Face::Bold,
                align,
                paint,
            );
            // The plate of the capture zone hangs there when there is one.
            if own && self.config.mode != GameMode::KingOfTheDresser {
                let mut tag = pen.at(Vec2::new(area.center().x, 40.0));
                let paint = Paint::sticker(YELLOW, 4.0);
                tag.icon(Icon::Car, Vec2::new(-70.0, 0.0), 24.0, 0.0, paint);
                let at = Vec2::new(12.0, 0.0);
                tag.text("YOUR TEAM", at, 20.0, Face::Display, Align::Center, paint);
            }
        }
    }

    fn zone(&self, pen: &mut Pen) {
        let state = self.state;
        let Some(zone) = self.arena.zones.get(usize::from(state.zone)) else {
            return;
        };
        let (words, color) = zone_state(state, self.roster);
        let blink = state.zone_contested && (self.now * 4.0).fract() < 0.5;
        let color = if blink { WHITE } else { color };
        let name = zone.name.to_uppercase();
        let name_width = pen.width(&name, 24.0, Face::Display);
        // Room for the longest word it has to say, so that the plate keeps its size.
        let words = fit(pen, &words, 20.0, 170.0);
        let room =
            pen.width(&words, 20.0, Face::Bold)
                .max(pen.width("contested", 20.0, Face::Bold));
        let timer_width = pen.width("0:00", 24.0, Face::Display);
        let width = 58.0 + name_width + 14.0 + room + 22.0 + timer_width + 18.0;
        let area = Rect::from_center_size(Vec2::new(0.0, 58.0), Vec2::new(width, 44.0));
        pen.plate(area, 8.0, LEAN, NIGHT);
        let icon = Vec2::new(area.min.x + 32.0, 58.0);
        pen.icon(Icon::Crown, icon, 30.0, 0.0, Paint::flat(color));
        let at = Vec2::new(area.min.x + 58.0, 58.0);
        pen.text(
            &name,
            at,
            24.0,
            Face::Display,
            Align::Left,
            Paint::flat(WHITE),
        );
        let moving = state.zone_warning();
        let timer = clock(state.zone_clock);
        let paint = Paint::flat(if moving { RED_LIT } else { PAPER_DIM });
        let right = Vec2::new(area.max.x - 18.0, 58.0);
        pen.text(&timer, right, 24.0, Face::Display, Align::Right, paint);
        let at = Vec2::new(at.x + name_width + 14.0, 58.0);
        pen.text(
            &words,
            at,
            20.0,
            Face::Bold,
            Align::Left,
            Paint::flat(color),
        );
    }

    fn race(&self, pen: &mut Pen) {
        let Some(me) = self.roster.my_seat() else {
            return;
        };
        let score = &me.score;
        let area = Rect::new(-SIDE - 190.0, -SIDE_HEIGHT / 2.0, -SIDE, SIDE_HEIGHT / 2.0);
        pen.plate(area, 8.0, LEAN, NIGHT);
        let place = usize::from(score.rank.max(1));
        let color = if place == 1 { YELLOW } else { WHITE };
        let at = Vec2::new(area.min.x + 22.0, 0.0);
        let used = pen.text(
            &ordinal(place),
            at,
            40.0,
            Face::Display,
            Align::Left,
            Paint::flat(color),
        );
        let of = format!("of {}", self.roster.len());
        let at = Vec2::new(at.x + used + 10.0, 5.0);
        pen.text(
            &of,
            at,
            22.0,
            Face::Bold,
            Align::Left,
            Paint::flat(PAPER_DIM),
        );

        let area = Rect::new(SIDE, -SIDE_HEIGHT / 2.0, SIDE + 190.0, SIDE_HEIGHT / 2.0);
        pen.plate(area, 8.0, LEAN, NIGHT);
        let lap = (score.lap + 1).min(self.config.laps);
        let last = lap == self.config.laps && self.config.laps > 1;
        let color = if last { YELLOW } else { WHITE };
        let text = format!("LAP {lap}/{}", self.config.laps);
        let at = area.center();
        pen.text(
            &text,
            at,
            32.0,
            Face::Display,
            Align::Center,
            Paint::flat(color),
        );

        let gates = self.arena.checkpoints.len();
        if gates > 1 && score.finish == 0 {
            self.gates(pen, usize::from(score.gate), gates);
        }
        if score.wrong_way && score.finish == 0 {
            self.wrong_way(pen);
        }
        let below = Vec2::new(-SIDE - 95.0, 42.0);
        if score.gap > 0.05 && place > 1 {
            let paint = Paint::sticker(WHITE, 4.0);
            let text = format!("+{:.1} s", score.gap);
            pen.text(&text, below, 22.0, Face::Display, Align::Center, paint);
        }
        if score.best_lap > 0.0 {
            let at = Vec2::new(SIDE + 95.0, 42.0);
            let text = format!("BEST {}", lap_time(score.best_lap));
            pen.text(
                &text,
                at,
                20.0,
                Face::Display,
                Align::Center,
                Paint::sticker(WHITE, 4.0),
            );
        }
    }

    /// A road sign that swings between two sizes until the driver has turned round.
    fn wrong_way(&self, pen: &mut Pen) {
        const TEXT: f32 = 40.0;
        let beat = 1.0 + 0.04 * (self.now * 9.0).sin();
        let mut sign = pen.at(Vec2::new(0.0, SIGN));
        let mut sign = sign.sized(beat);
        let half = sign.width("WRONG WAY", TEXT, Face::Display) / 2.0;
        let area = Rect::from_center_half_size(Vec2::ZERO, Vec2::new(half + 78.0, 36.0));
        sign.slab(area, 12.0, Paint::sticker(RED, 5.0));
        let words = Paint::flat(WHITE);
        sign.text(
            "WRONG WAY",
            Vec2::ZERO,
            TEXT,
            Face::Display,
            Align::Center,
            words,
        );
        // Two arrows run down: back to where you came from.
        let run = (self.now * 1.6).fract() * 10.0 - 5.0;
        for side in [-1.0, 1.0] {
            let at = Vec2::new(side * (half + 42.0), run);
            sign.icon(Icon::Arrow, at, 38.0, 180.0, words);
        }
    }

    /// One bead per gate below the clock; the next one is big.
    fn gates(&self, pen: &mut Pen, next: usize, count: usize) {
        let pitch = (260.0 / count as f32).min(26.0);
        // Gate 0 is the finish line and closes the lap, so it is the last bead.
        let done = (next + count - 1) % count;
        for index in 0..count {
            let x = (index as f32 - (count as f32 - 1.0) / 2.0) * pitch;
            let at = Vec2::new(x, 46.0);
            if index == done {
                let beat = 1.0 + 0.15 * (self.now * 7.0).sin();
                pen.disc(at, 7.0 * beat, Paint::flat(ORANGE_LIT).rim(3.0));
            } else {
                let color = if index < done { YELLOW } else { GREY };
                pen.disc(at, 4.0, Paint::flat(color).rim(2.5));
            }
        }
    }
}

/// What is left for the name of a team in its box when the score takes this much.
fn name_room(score: f32) -> f32 {
    TEAM_WIDTH - score - 50.0
}

/// The name of a team without the word that both have in common.
fn team_name(team: u8) -> String {
    let name = TEAM_NAMES[usize::from(team) & 1];
    name.trim_start_matches("Team ").to_uppercase()
}

/// Who holds the capture zone, in a word and in a colour.
pub fn zone_state(state: &MatchState, roster: &Roster) -> (String, Color) {
    if state.zone_contested {
        return ("contested".into(), RED_LIT);
    }
    if let Some(team) = state.zone_team {
        let mine = roster.my_team() == Some(team);
        let words = if mine { "yours" } else { "theirs" };
        return (words.into(), team_color(team));
    }
    match state.zone_owner {
        Some(slot) if roster.is_me(slot) => ("yours".into(), YELLOW),
        Some(slot) => (roster.name(slot).to_owned(), roster.color(slot)),
        None => ("free".into(), PAPER),
    }
}

/// Minutes and seconds, rounded up like every countdown.
pub fn clock(seconds: f32) -> String {
    let seconds = seconds.max(0.0).ceil() as u32;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// Minutes, seconds and tenths of a running stopwatch.
fn clock_up(seconds: f32) -> String {
    let tenths = (seconds.max(0.0) * 10.0) as u32;
    let (minutes, rest) = (tenths / 600, tenths % 600);
    format!("{minutes}:{:02}.{}", rest / 10, rest % 10)
}

/// Cuts a text that is too long for its place and marks the cut.
pub fn fit(pen: &mut Pen, text: &str, size: f32, room: f32) -> String {
    if pen.width(text, size, Face::Bold) <= room {
        return text.to_owned();
    }
    let mut short: Vec<char> = text.chars().collect();
    while short.pop().is_some() {
        let candidate: String = short.iter().collect::<String>().trim_end().to_owned() + ".";
        if pen.width(&candidate, size, Face::Bold) <= room {
            return candidate;
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::super::ink::Ink;
    use super::*;

    #[test]
    fn the_clock_shows_zero_only_at_the_end() {
        assert_eq!(clock(360.0), "6:00");
        assert_eq!(clock(59.2), "1:00");
        assert_eq!(clock(0.4), "0:01");
        assert_eq!(clock(0.0), "0:00");
        assert_eq!(clock_up(83.27), "1:23.2");
    }

    #[test]
    fn long_names_are_cut_to_the_room_there_is() {
        let mut ink = Ink::new();
        let mut pen = ink.pen(Vec2::ZERO, 1.0, 1.0);
        assert_eq!(fit(&mut pen, "Dustbin", 22.0, 200.0), "Dustbin");
        let cut = fit(&mut pen, "Corporal Crumb the Third", 22.0, 120.0);
        assert!(cut.ends_with('.') && cut.len() < 14, "{cut}");
        assert!(pen.width(&cut, 22.0, Face::Bold) <= 120.0);
        assert_eq!(fit(&mut pen, "Dustbin", 22.0, 2.0), "");
    }

    #[test]
    fn both_teams_have_a_name_that_fits_beside_a_long_score() {
        let mut ink = Ink::new();
        let mut pen = ink.pen(Vec2::ZERO, 1.0, 1.0);
        let score = pen.width("188", 38.0, Face::Display);
        assert!(score > 0.0);
        let names = [team_name(0), team_name(1)];
        assert_ne!(names[0], names[1]);
        for name in names {
            assert!(!name.is_empty() && !name.contains("TEAM"), "{name}");
            let whole = fit(&mut pen, &name, TEAM_TEXT, name_room(score));
            assert_eq!(whole, name, "cut off");
        }
    }
}
