//! The voice of the match: countdown, streaks, lead changes, laps, zones, the final whistle.

use super::ink::{Align, Face, Icon, Paint};
use super::roster::{Roster, ordinal, team_color};
use super::scoreboard::Board;
use super::stage::{Anchor, Canvas};
use crate::ui::color::*;
use bevy::prelude::*;
use core_sim::modes::TEAM_NAMES;
use core_sim::prelude::*;
use std::collections::VecDeque;

/// Seconds one line stays, and how much sooner it goes when another one waits. Long enough to read
/// two short lines, no longer: they hang over the road.
const STAY: f32 = 1.7;
const STAY_BUSY: f32 = 1.0;
/// Lines that wait longer than this are old news.
const STALE: f32 = 4.0;
/// Middle of the first line below the top edge, right under the match bar, and the size of the
/// second line and its place below the first one.
const TOP: f32 = 150.0;
const DETAIL: f32 = 30.0;
const DETAIL_BELOW: f32 = 24.0;
/// The line about the player's own wreck, below the crosshair.
const CONFIRM_TIME: f32 = 1.7;
/// Where it says so, below the middle of the screen: between the crosshair and the car.
const CONFIRM: f32 = -50.0;
/// The numbers before the start and the GO! stand above the crosshair, clear of the cars ahead.
const START: f32 = -330.0;

#[derive(Clone, Debug, PartialEq)]
struct Shout {
    text: String,
    detail: String,
    color: Color,
    /// Bigger, and jumps the queue.
    loud: bool,
}

impl Shout {
    fn new(text: impl Into<String>, detail: impl Into<String>, color: Color) -> Self {
        Self {
            text: text.into(),
            detail: detail.into(),
            color,
            loud: false,
        }
    }

    fn loud(self) -> Self {
        Self { loud: true, ..self }
    }

    /// Height of the letters of the first line.
    fn size(&self) -> f32 {
        if self.loud { 88.0 } else { 62.0 }
    }
}

struct Confirm {
    name: String,
    color: Color,
    icon: Icon,
    age: f32,
}

#[derive(Resource, Default)]
pub struct Announcer {
    /// What is on screen, and for how long.
    now: Option<(Shout, f32)>,
    /// What waits, and for how long.
    next: VecDeque<(Shout, f32)>,
    go: f32,
    confirm: Option<Confirm>,
}

/// What a streak is called.
fn streak_name(count: u8) -> &'static str {
    match count {
        0..=2 => "DOUBLE WRECK",
        3 => "HAT TRICK",
        4 => "TOY BREAKER",
        5 => "RAMPAGE",
        6..=7 => "UNSTOPPABLE",
        8..=9 => "NIGHTMARE",
        _ => "MONSTER UNDER THE BED",
    }
}

fn zone_name(arena: &ArenaInfo, spot: u8) -> String {
    let zone = arena.zones.get(usize::from(spot));
    zone.map_or_else(|| "NEW SPOT".into(), |z| z.name.to_uppercase())
}

/// The words for an announcement, or nothing for those that are shown elsewhere.
fn words(
    what: Announcement,
    roster: &Roster,
    state: &MatchState,
    config: &MatchConfig,
    arena: &ArenaInfo,
) -> Option<Shout> {
    let name = |slot: SlotId| roster.name(slot).to_uppercase();
    let color = |slot: SlotId| roster.color(slot);
    let me = |slot: SlotId| roster.is_me(slot);
    let team = |team: u8| TEAM_NAMES[usize::from(team) & 1].to_uppercase();
    Some(match what {
        Announcement::Countdown(_) | Announcement::Go => return None,
        Announcement::Joined { .. } | Announcement::Left { .. } => return None,
        Announcement::FirstWreck { by } => Shout::new("FIRST WRECK", name(by), color(by)),
        Announcement::Streak { by, count } => {
            let detail = format!("{}: {count} IN A ROW", name(by));
            Shout::new(streak_name(count), detail, color(by))
        }
        Announcement::StreakEnded { of, by, count } => {
            let detail = match by {
                Some(by) if by != of => format!("{} STOPS {} AT {count}", name(by), name(of)),
                _ => format!("{} IS OUT AT {count}", name(of)),
            };
            Shout::new("STREAK OVER", detail, by.map_or(PAPER, color))
        }
        Announcement::LeadTaken { by } if me(by) => Shout::new("YOU TAKE THE LEAD", "", YELLOW),
        Announcement::LeadTaken { by } => Shout::new("NEW LEADER", name(by), color(by)),
        Announcement::TeamLeadTaken { team: t } => {
            Shout::new(format!("{} LEADS", team(t)), "", team_color(t))
        }
        Announcement::ZoneMoving => Shout::new(
            "THE ZONE MOVES",
            format!("NEXT: {}", zone_name(arena, state.next_zone)),
            YELLOW,
        ),
        Announcement::ZoneMoved { spot } => {
            Shout::new(zone_name(arena, spot), "THE NEW ZONE", YELLOW).loud()
        }
        Announcement::ZoneTaken { team: t } => Shout::new("ZONE TAKEN", team(t), team_color(t)),
        Announcement::ZoneCaptured { by } if me(by) => Shout::new("THE ZONE IS YOURS", "", YELLOW),
        Announcement::ZoneCaptured { by } => Shout::new("ZONE TAKEN", name(by), color(by)),
        Announcement::Lap { by, lap } if me(by) => {
            let best = roster.seat(by).map_or(0.0, |s| s.score.best_lap);
            let detail = if best > 0.0 {
                format!("BEST LAP {}", lap_time(best))
            } else {
                String::new()
            };
            // The message names the lap that begins now.
            Shout::new(format!("LAP {}", lap.min(config.laps)), detail, YELLOW)
        }
        Announcement::FinalLap { by } if me(by) => Shout::new("FINAL LAP", "", YELLOW).loud(),
        // Only the player's own laps are news.
        Announcement::Lap { .. } | Announcement::FinalLap { .. } => return None,
        Announcement::FastestLap { by } => {
            let best = roster.seat(by).map_or(0.0, |s| s.score.best_lap);
            Shout::new(
                "FASTEST LAP",
                format!("{} {}", name(by), lap_time(best)),
                color(by),
            )
        }
        Announcement::OneMinuteLeft => {
            let double = state.wreck_value(config) > 1;
            let detail = if double { "WRECKS COUNT DOUBLE" } else { "" };
            Shout::new("ONE MINUTE LEFT", detail, RED_LIT).loud()
        }
        Announcement::SuddenDeath => {
            Shout::new("SUDDEN DEATH", "THE NEXT LEAD WINS", RED_LIT).loud()
        }
        Announcement::Finished { by, place } if me(by) => {
            let place = ordinal(place.into()).to_uppercase();
            Shout::new(format!("YOU ARE {place}"), "FINISHED", YELLOW).loud()
        }
        Announcement::Finished { by, place: 1 } => {
            let detail = format!("{:.0} SECONDS TO GET HOME", state.clock);
            Shout::new(format!("{} WINS", name(by)), detail, color(by)).loud()
        }
        Announcement::Finished { .. } => return None,
        Announcement::MatchOver { winner, team: t } => {
            final_words(winner, t, config.mode, roster).loud()
        }
    })
}

fn final_words(winner: Option<SlotId>, team: Option<u8>, mode: GameMode, roster: &Roster) -> Shout {
    let win = |detail: &str| Shout::new("VICTORY", detail, YELLOW);
    match (winner, team) {
        (_, Some(team)) => {
            let detail = format!("{} WINS", TEAM_NAMES[usize::from(team) & 1].to_uppercase());
            match roster.my_team() {
                Some(mine) if mine == team => win(&detail),
                Some(_) => Shout::new("DEFEAT", detail, PAPER),
                None => Shout::new("MATCH OVER", detail, team_color(team)),
            }
        }
        (Some(winner), _) if roster.is_me(winner) => win(match mode {
            GameMode::RaceToKill => "FIRST ACROSS THE LINE",
            GameMode::KingOfTheDresser => "KING OF THE DRESSER",
            GameMode::Deathmatch | GameMode::TeamDemolition => "TOUGHEST TOY IN THE ROOM",
        }),
        (Some(winner), _) => {
            let detail = format!("{} WINS", roster.name(winner).to_uppercase());
            Shout::new("MATCH OVER", detail, roster.color(winner))
        }
        _ => Shout::new("MATCH OVER", "NOBODY WINS", PAPER),
    }
}

/// 0:42.31 like a stopwatch.
pub fn lap_time(seconds: f32) -> String {
    let hundredths = (seconds.max(0.0) * 100.0).round() as u32;
    let (minutes, rest) = (hundredths / 6000, hundredths % 6000);
    format!("{minutes}:{:02}.{:02}", rest / 100, rest % 100)
}

impl Announcer {
    fn say(&mut self, shout: Shout) {
        if shout.loud {
            // Loud news end what is on screen, except another loud one.
            if let Some((now, age)) = &mut self.now
                && !now.loud
            {
                *age = age.max(STAY);
            }
            let after = self.next.iter().take_while(|(s, _)| s.loud).count();
            self.next.insert(after, (shout, 0.0));
        } else {
            self.next.push_back((shout, 0.0));
        }
    }

    fn pass(&mut self, dt: f32) {
        self.go = (self.go - dt).max(0.0);
        if let Some(confirm) = &mut self.confirm {
            confirm.age += dt;
        }
        self.confirm.take_if(|c| c.age > CONFIRM_TIME);
        for (_, waited) in &mut self.next {
            *waited += dt;
        }
        self.next.retain(|(s, waited)| s.loud || *waited < STALE);
        let stay = if self.next.is_empty() {
            STAY
        } else {
            STAY_BUSY
        };
        if let Some((_, age)) = &mut self.now {
            *age += dt;
        }
        self.now.take_if(|(_, age)| *age >= stay);
        if self.now.is_none() {
            self.now = self.next.pop_front().map(|(shout, _)| (shout, 0.0));
        }
    }

    /// The part of the window that the words cover, in its pixels. Marks keep out of it.
    pub fn covers(&self, canvas: &mut Canvas) -> Option<Rect> {
        let (shout, _) = self.now.as_ref()?;
        let size = shout.size();
        let mut pen = canvas.hung(Anchor::Top);
        let words = pen.width(&shout.text, size, Face::Display);
        let detail = pen.width(&shout.detail, DETAIL, Face::Display);
        let half = words.max(detail) / 2.0;
        let below = if shout.detail.is_empty() {
            0.0
        } else {
            DETAIL_BELOW + DETAIL / 2.0
        };
        let (top, scale) = (canvas.stage.point(Anchor::Top), canvas.stage.scale);
        Some(Rect::from_corners(
            top + Vec2::new(-half, TOP - size / 2.0) * scale,
            top + Vec2::new(half, TOP + size / 2.0 + below) * scale,
        ))
    }
}

const GO_TIME: f32 = 0.9;

pub fn listen(
    mut cues: MessageReader<FxCue>,
    canvas: Canvas,
    roster: Res<Roster>,
    state: Res<MatchState>,
    config: Res<MatchConfig>,
    arena: Res<ArenaInfo>,
    mut announcer: ResMut<Announcer>,
) {
    if state.phase == MatchPhase::Countdown {
        // Nothing of the last match is left.
        *announcer = Announcer::default();
    }
    announcer.pass(canvas.stage.dt);
    for cue in cues.read() {
        match *cue {
            FxCue::Announce(Announcement::Go) => announcer.go = GO_TIME,
            FxCue::Announce(what) => {
                if let Some(shout) = words(what, &roster, &state, &config, &arena) {
                    announcer.say(shout);
                }
            }
            FxCue::Wrecked {
                slot,
                by: Some(by),
                source,
                ..
            } if roster.is_me(by) && slot != by => {
                announcer.confirm = Some(Confirm {
                    name: roster.name(slot).to_uppercase(),
                    color: roster.color(slot),
                    icon: Icon::source(source),
                    age: 0.0,
                });
            }
            _ => {}
        }
    }
}

/// Overshoots a little and settles at 1: a line lands like a sticker slapped on.
fn punch(age: f32) -> f32 {
    1.0 + 0.9 * (-age * 16.0).exp() * (age * 26.0).cos()
}

pub fn draw(
    mut canvas: Canvas,
    announcer: Res<Announcer>,
    state: Res<MatchState>,
    board: Res<Board>,
) {
    // The scoreboard lies over the same place, and the words would stick out behind it.
    if board.0 > 0.0 {
        return;
    }
    if state.phase == MatchPhase::Countdown && state.clock > 0.0 {
        let number = state.clock.ceil();
        let age = number - state.clock;
        let mut middle = canvas.hung(Anchor::Center);
        let mut pen = middle.at(Vec2::new(0.0, START));
        let paint = Paint::sticker(YELLOW, 12.0).to(ORANGE);
        let mut pen = pen.faded((1.0 - age) * 5.0);
        let text = format!("{number:.0}");
        pen.sized(punch(age)).text(
            &text,
            Vec2::ZERO,
            230.0,
            Face::Display,
            Align::Center,
            paint,
        );
    }
    if announcer.go > 0.0 {
        let age = GO_TIME - announcer.go;
        let mut middle = canvas.hung(Anchor::Center);
        let mut pen = middle.at(Vec2::new(0.0, START));
        let mut pen = pen.faded(announcer.go * 4.0);
        let paint = Paint::sticker(MINT, 12.0);
        let size = punch(age) + age * 0.25;
        pen.sized(size).text(
            "GO!",
            Vec2::ZERO,
            230.0,
            Face::Display,
            Align::Center,
            paint,
        );
    }
    if let Some((shout, age)) = &announcer.now {
        let mut top = canvas.hung(Anchor::Top);
        let mut line = top.at(Vec2::new(0.0, TOP));
        let mut pen = line.faded((STAY - age) * 6.0);
        let size = shout.size();
        let paint = Paint::sticker(shout.color, size * 0.09);
        let mut big = pen.sized(punch(*age));
        big.text(
            &shout.text,
            Vec2::ZERO,
            size,
            Face::Display,
            Align::Center,
            paint,
        );
        if !shout.detail.is_empty() {
            let mut below = pen.faded((age - 0.1) * 8.0);
            let at = Vec2::new(0.0, size * 0.5 + DETAIL_BELOW);
            let paint = Paint::sticker(WHITE, 5.0);
            below.text(
                &shout.detail,
                at,
                DETAIL,
                Face::Display,
                Align::Center,
                paint,
            );
        }
    }
    if let Some(confirm) = &announcer.confirm {
        let mut middle = canvas.hung(Anchor::Center);
        let mut spot = middle.at(Vec2::new(0.0, CONFIRM));
        let mut faded = spot.faded((CONFIRM_TIME - confirm.age) * 5.0);
        let mut pen = faded.sized(punch(confirm.age));
        let size = 32.0;
        let wrecked = pen.width("WRECKED ", size, Face::Display);
        let whole = wrecked + pen.width(&confirm.name, size, Face::Display) + 44.0;
        let left = -whole / 2.0;
        let icon = Paint::sticker(WHITE, 4.0);
        pen.icon(confirm.icon, Vec2::new(left + 16.0, 0.0), 34.0, 0.0, icon);
        let paint = Paint::sticker(WHITE, 4.5);
        let at = Vec2::new(left + 44.0, 0.0);
        pen.text("WRECKED", at, size, Face::Display, Align::Left, paint);
        let at = at + Vec2::X * wrecked;
        let paint = Paint::sticker(confirm.color, 4.5);
        pen.text(&confirm.name, at, size, Face::Display, Align::Left, paint);
    }
}

#[cfg(test)]
mod tests {
    use super::super::roster::tests::roster;
    use super::*;

    fn say(what: Announcement, teams: bool) -> Option<Shout> {
        let config = MatchConfig::for_mode(if teams {
            GameMode::TeamDemolition
        } else {
            GameMode::Deathmatch
        });
        words(
            what,
            &roster(teams),
            &MatchState::default(),
            &config,
            &ArenaInfo::default(),
        )
    }

    #[test]
    fn news_about_the_player_are_personal() {
        let (me, other) = (SlotId(0), SlotId(1));
        let mine = say(Announcement::LeadTaken { by: me }, false).unwrap();
        assert_eq!(mine.text, "YOU TAKE THE LEAD");
        let theirs = say(Announcement::LeadTaken { by: other }, false).unwrap();
        assert_eq!(theirs.detail, "DRIVER 1");
        assert!(say(Announcement::Lap { by: other, lap: 1 }, false).is_none());
        let over = Announcement::MatchOver {
            winner: None,
            team: Some(0),
        };
        assert_eq!(say(over, true).unwrap().text, "VICTORY");
        let over = Announcement::MatchOver {
            winner: None,
            team: Some(1),
        };
        assert_eq!(say(over, true).unwrap().text, "DEFEAT");
    }

    #[test]
    fn loud_lines_jump_the_queue_and_old_news_are_dropped() {
        let mut announcer = Announcer::default();
        let quiet = |text: &str| Shout::new(text, "", WHITE);
        announcer.say(quiet("a"));
        announcer.pass(0.01);
        announcer.say(quiet("b"));
        announcer.say(quiet("c").loud());
        announcer.pass(0.01);
        assert_eq!(announcer.now.as_ref().unwrap().0.text, "c");
        announcer.pass(STAY);
        assert_eq!(announcer.now.as_ref().unwrap().0.text, "b");
        announcer.say(quiet("d"));
        announcer.pass(STALE + 0.1);
        assert!(announcer.now.is_none() && announcer.next.is_empty());
    }

    #[test]
    fn a_punch_settles() {
        assert!(punch(0.0) > 1.8);
        assert!((punch(0.6) - 1.0).abs() < 0.01);
        assert_eq!(lap_time(42.306), "0:42.31");
        assert_eq!(lap_time(59.999), "1:00.00");
    }
}
