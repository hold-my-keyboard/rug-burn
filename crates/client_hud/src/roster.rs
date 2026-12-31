//! Who is who: names, sides, colours and scores of all seats, by slot.

use bevy::prelude::*;
use client_base::prefs::HudPrefs;
use client_ui::color::*;
use core_sim::prelude::*;
use std::cmp::Reverse;

/// Whose side somebody is on, as the player at this screen sees it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Me,
    Friend,
    Foe,
}

#[derive(Clone, Debug)]
pub struct SeatView {
    pub slot: SlotId,
    pub name: String,
    pub team: u8,
    pub bot: bool,
    pub shell: Shell,
    pub score: Score,
    /// Seconds until the next car.
    pub respawn: f32,
}

#[derive(Resource, Default)]
pub struct Roster {
    seats: Vec<SeatView>,
    pub me: Option<SlotId>,
    my_team: Option<u8>,
    pub color_blind: bool,
}

/// Team colours as light: the same hues as the paint of the cars, bright enough for text on a dark
/// plate. Orange and blue stay apart for every kind of colour blindness.
pub fn team_color(team: u8) -> Color {
    [ORANGE_LIT, BLUE_LIT][usize::from(team) & 1]
}

impl Roster {
    pub fn seat(&self, slot: SlotId) -> Option<&SeatView> {
        self.seats.iter().find(|seat| seat.slot == slot)
    }

    pub fn my_seat(&self) -> Option<&SeatView> {
        self.seat(self.me?)
    }

    pub fn my_team(&self) -> Option<u8> {
        self.my_team
    }

    pub fn name(&self, slot: SlotId) -> &str {
        self.seat(slot).map_or("Somebody", |seat| &seat.name)
    }

    pub fn is_me(&self, slot: SlotId) -> bool {
        self.me == Some(slot)
    }

    pub fn side(&self, slot: SlotId) -> Side {
        if self.is_me(slot) {
            Side::Me
        } else if self.my_team.is_some() && self.seat(slot).map(|s| s.team) == self.my_team {
            Side::Friend
        } else {
            Side::Foe
        }
    }

    /// Yellow is always the player. Teams have their paint. Without teams everybody else is red, or
    /// orange for eyes that cannot tell red from green.
    pub fn color(&self, slot: SlotId) -> Color {
        if self.is_me(slot) {
            return YELLOW;
        }
        match (self.my_team, self.seat(slot)) {
            (Some(_), Some(seat)) => team_color(seat.team),
            _ if self.color_blind => ORANGE_LIT,
            _ => RED_LIT,
        }
    }

    /// The same for lists of names: without teams only the player stands out, the rest is quiet.
    pub fn list_color(&self, slot: SlotId) -> Color {
        if self.my_team.is_none() && !self.is_me(slot) {
            PAPER
        } else {
            self.color(slot)
        }
    }

    /// Everybody, best first.
    pub fn ranking(&self) -> Vec<&SeatView> {
        let mut seats: Vec<&SeatView> = self.seats.iter().collect();
        // Before the first ranking of a match all ranks are zero.
        seats.sort_by_key(|s| (s.score.rank, Reverse(s.score.points), s.slot));
        seats
    }

    pub fn len(&self) -> usize {
        self.seats.len()
    }

    /// Good, worrying, bad. Without red and green for those who mix them up.
    pub fn health_color(&self, share: f32) -> Color {
        let (good, bad) = if self.color_blind {
            (BLUE_LIT, ORANGE)
        } else {
            (MINT, RED)
        };
        if share > 0.6 {
            good
        } else if share > 0.3 {
            YELLOW
        } else {
            bad
        }
    }
}

pub fn read_seats(
    seats: Query<(
        &Combatant,
        &Score,
        &RespawnTimer,
        &Loadout,
        Has<LocalPlayer>,
    )>,
    config: Res<MatchConfig>,
    prefs: Res<HudPrefs>,
    mut roster: ResMut<Roster>,
) {
    let roster = &mut *roster;
    roster.color_blind = prefs.color_blind;
    roster.me = None;
    roster.my_team = None;
    roster
        .seats
        .retain(|old| seats.iter().any(|(seat, ..)| seat.slot == old.slot));
    for (seat, score, respawn, loadout, local) in &seats {
        if local {
            roster.me = Some(seat.slot);
            roster.my_team = config.has_teams().then_some(seat.team);
        }
        let known = roster.seats.iter_mut().find(|old| old.slot == seat.slot);
        if let Some(old) = known {
            if old.name != seat.name {
                old.name.clone_from(&seat.name);
            }
            old.team = seat.team;
            old.bot = seat.bot.is_some();
            old.shell = loadout.shell;
            old.score = *score;
            old.respawn = respawn.0;
        } else {
            roster.seats.push(SeatView {
                slot: seat.slot,
                name: seat.name.clone(),
                team: seat.team,
                bot: seat.bot.is_some(),
                shell: loadout.shell,
                score: *score,
                respawn: respawn.0,
            });
        }
    }
}

/// 1st, 2nd, 3rd, 4th.
pub fn ordinal(place: usize) -> String {
    let ending = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    format!("{place}{ending}")
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A match with four seats; slot 0 is the player, even slots are team 0.
    pub fn roster(teams: bool) -> Roster {
        let seats = (0..4)
            .map(|slot| SeatView {
                slot: SlotId(slot),
                name: format!("Driver {slot}"),
                team: slot % 2,
                bot: slot > 0,
                shell: Shell::Brickhouse,
                score: Score {
                    points: 4 - u32::from(slot),
                    ..default()
                },
                respawn: 0.0,
            })
            .collect();
        Roster {
            seats,
            me: Some(SlotId(0)),
            my_team: teams.then_some(0),
            color_blind: false,
        }
    }

    #[test]
    fn sides_need_teams() {
        let solo = roster(false);
        assert_eq!(solo.side(SlotId(0)), Side::Me);
        assert_eq!(solo.side(SlotId(2)), Side::Foe);
        let teams = roster(true);
        assert_eq!(teams.side(SlotId(2)), Side::Friend);
        assert_eq!(teams.side(SlotId(3)), Side::Foe);
        assert_eq!(teams.color(SlotId(2)), ORANGE_LIT);
        assert_eq!(teams.color(SlotId(3)), BLUE_LIT);
        assert_eq!(teams.color(SlotId(0)), YELLOW);
    }

    #[test]
    fn color_blind_colours_do_without_red_and_green() {
        let mut roster = roster(false);
        roster.color_blind = true;
        let used = [1.0, 0.5, 0.1].map(|share| roster.health_color(share));
        assert!(!used.contains(&RED) && !used.contains(&MINT));
        assert_eq!(roster.color(SlotId(1)), ORANGE_LIT);
    }

    #[test]
    fn places_are_spelled_right() {
        let all: Vec<String> = [1, 2, 3, 4, 11, 12, 13, 21].map(ordinal).into();
        assert_eq!(
            all,
            ["1st", "2nd", "3rd", "4th", "11th", "12th", "13th", "21st"]
        );
    }
}
