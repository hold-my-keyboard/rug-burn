//! The whole table, while Tab is held and when the match is over.

use super::announcer::lap_time;
use super::ink::{Align, Cells, Face, Icon, Paint, Pen};
use super::match_bar::fit;
use super::roster::{Roster, SeatView, team_color};
use super::stage::{Anchor, Canvas};
use bevy::prelude::*;
use client_base::input::{Action, Controls};
use client_ui::{color::*, edge};
use core_sim::modes::TEAM_NAMES;
use core_sim::prelude::*;
use leafwing_input_manager::prelude::*;

const WIDTH: f32 = 1060.0;
const ROW: f32 = 45.0;
const HEAD: f32 = 118.0;
/// Room for the name of a team over its drivers.
const BANNER: f32 = 46.0;
/// Seconds the card takes to open.
const OPEN_TIME: f32 = 0.12;

/// One column: heading, right edge measured from the left of the card, and the cell.
type Column = (&'static str, f32, fn(&SeatView) -> String);

fn columns(mode: GameMode) -> &'static [Column] {
    const WRECKS: fn(&SeatView) -> String = |s| s.score.wrecks.to_string();
    const LOST: fn(&SeatView) -> String = |s| s.score.deaths.to_string();
    const HELP: fn(&SeatView) -> String = |s| s.score.assists.to_string();
    const POINTS: fn(&SeatView) -> String = |s| s.score.points.to_string();
    match mode {
        GameMode::Deathmatch | GameMode::TeamDemolition => &[
            ("Lost", 740.0, LOST),
            ("Assists", 850.0, HELP),
            ("Streak", 940.0, |s| s.score.best_streak.to_string()),
            ("Wrecks", 1032.0, WRECKS),
        ],
        GameMode::KingOfTheDresser => &[
            ("Lost", 740.0, LOST),
            ("Assists", 850.0, HELP),
            ("Wrecks", 940.0, WRECKS),
            ("Seconds", 1032.0, POINTS),
        ],
        GameMode::RaceToKill => &[
            ("Wrecks", 740.0, WRECKS),
            ("Best lap", 860.0, |s| match s.score.best_lap {
                best if best > 0.0 => lap_time(best),
                _ => "-".into(),
            }),
            ("Lap", 924.0, |s| (s.score.lap + 1).to_string()),
            ("Time", 1032.0, race_time),
        ],
    }
}

/// The finish time, or how far behind.
fn race_time(seat: &SeatView) -> String {
    let score = &seat.score;
    if score.finish > 0 {
        lap_time(score.finish_time)
    } else if score.gap > 0.05 {
        format!("+{:.1}", score.gap)
    } else {
        "-".into()
    }
}

/// How far the card is open, 0 to 1.
#[derive(Resource, Default)]
pub struct Board(pub f32);

pub fn draw(
    mut canvas: Canvas,
    mut board: ResMut<Board>,
    controls: Query<&ActionState<Action>, With<Controls>>,
    roster: Res<Roster>,
    state: Res<MatchState>,
    config: Res<MatchConfig>,
) {
    let asked = controls
        .iter()
        .any(|actions| actions.pressed(&Action::Scoreboard));
    let step = canvas.stage.dt.max(1.0 / 240.0) / OPEN_TIME;
    let open = (board.0 + if asked { step } else { -step }).clamp(0.0, 1.0);
    board.0 = open;
    if open <= 0.0 || state.phase == MatchPhase::Idle {
        return;
    }
    let teams = config.has_teams();
    let height = height(roster.len(), teams);
    let mut middle = canvas.hung(Anchor::Center);
    let mut card = middle.at(Vec2::new(-WIDTH / 2.0, -height / 2.0 + 20.0 * (1.0 - open)));
    let mut pen = card.faded(open);
    let area = Rect::new(0.0, 0.0, WIDTH, height);
    let paper = Paint::sticker(PAPER, edge::HEAVY).drop(9.0);
    pen.slab(area, 22.0, paper);
    let title = config.mode.label();
    let ink = Paint::flat(INK);
    pen.text(
        title,
        Vec2::new(30.0, 42.0),
        46.0,
        Face::Display,
        Align::Left,
        ink,
    );
    let goal = goal(&config);
    let soft = Paint::flat(INK_SOFT);
    pen.text(
        &goal,
        Vec2::new(WIDTH - 30.0, 42.0),
        24.0,
        Face::Bold,
        Align::Right,
        soft,
    );
    let columns = columns(config.mode);
    for (heading, x, _) in columns {
        let at = Vec2::new(*x, HEAD - 20.0);
        pen.text(heading, at, 20.0, Face::Bold, Align::Right, soft);
    }

    let ranking = roster.ranking();
    let mut y = HEAD;
    if !teams {
        for (place, seat) in ranking.into_iter().enumerate() {
            row(&mut pen, y, place + 1, seat, &roster, columns);
            y += ROW;
        }
        return;
    }
    let first = u8::from(state.team_score[1] > state.team_score[0]);
    for team in [first, 1 - first] {
        let banner = Rect::new(18.0, y, WIDTH - 18.0, y + BANNER - 8.0);
        pen.slab(banner, 8.0, Paint::sticker(team_color(team), edge::NORMAL));
        let line = banner.center().y;
        let at = Vec2::new(36.0, line);
        let name = TEAM_NAMES[usize::from(team)].to_uppercase();
        pen.text(&name, at, 26.0, Face::Display, Align::Left, ink);
        let score = state.team_score[usize::from(team)].to_string();
        let at = Vec2::new(columns[columns.len() - 1].1, line);
        pen.text(&score, at, 32.0, Face::Display, Align::Right, ink);
        y += BANNER;
        let drivers = ranking.iter().filter(|seat| seat.team == team);
        for (place, seat) in drivers.enumerate() {
            row(&mut pen, y, place + 1, seat, &roster, columns);
            y += ROW;
        }
    }
}

/// Height of the whole card.
fn height(rows: usize, teams: bool) -> f32 {
    HEAD + rows as f32 * ROW + 20.0 + if teams { 2.0 * BANNER } else { 0.0 }
}

fn goal(config: &MatchConfig) -> String {
    let limit = config.score_limit;
    match config.mode {
        GameMode::RaceToKill => format!("{} laps", config.laps),
        _ if limit == 0 => "Best score at the buzzer".into(),
        GameMode::KingOfTheDresser => format!("First to {limit} seconds"),
        _ => format!("First to {limit} wrecks"),
    }
}

fn row(pen: &mut Pen, y: f32, place: usize, seat: &SeatView, roster: &Roster, columns: &[Column]) {
    let mine = roster.is_me(seat.slot);
    let area = Rect::new(18.0, y + 2.0, WIDTH - 18.0, y + ROW - 2.0);
    if mine {
        pen.slab(area, 8.0, Paint::sticker(YELLOW, 3.0));
    } else if place % 2 == 1 {
        pen.bar(
            area,
            8.0,
            0.0,
            1.0,
            Cells::default(),
            Paint::flat(PAPER_DIM.with_alpha(0.55)),
        );
    }
    let line = area.center().y;
    let ink = Paint::flat(INK);
    let at = |x: f32| Vec2::new(x, line);
    pen.text(
        &place.to_string(),
        at(66.0),
        28.0,
        Face::Display,
        Align::Right,
        ink,
    );
    let icon = if seat.bot { Icon::Robot } else { Icon::Person };
    pen.icon(icon, at(96.0), 26.0, 0.0, Paint::flat(INK_SOFT));
    // Out of the game for a moment: a wreck has no car.
    let waiting = seat.respawn > 0.0 && seat.score.finish == 0;
    let name = fit(pen, &seat.name, 26.0, 270.0);
    pen.text(&name, at(122.0), 26.0, Face::Bold, Align::Left, ink);
    let car = Paint::flat(INK_SOFT);
    pen.text(
        seat.shell.spec().name,
        at(420.0),
        22.0,
        Face::Bold,
        Align::Left,
        car,
    );
    if waiting {
        pen.icon(Icon::Burst, at(400.0), 22.0, 0.0, Paint::flat(RED));
    }
    let last = columns.len() - 1;
    for (index, (_, x, cell)) in columns.iter().enumerate() {
        let (size, face) = if index == last {
            (28.0, Face::Display)
        } else {
            (24.0, Face::Bold)
        };
        pen.text(&cell(seat), at(*x), size, face, Align::Right, ink);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_a_table_that_fits_the_card() {
        for mode in GameMode::ALL {
            let columns = columns(mode);
            assert!(columns.is_sorted_by(|a, b| a.1 < b.1));
            assert!(
                columns
                    .iter()
                    .all(|(_, x, _)| (600.0..WIDTH - 20.0).contains(x))
            );
            assert!(!goal(&MatchConfig::for_mode(mode)).is_empty());
        }
        // The biggest match in two teams still fits the screen.
        assert!(height(core_sim::vehicle::MAX_SLOTS, true) < 1000.0);
    }
}
