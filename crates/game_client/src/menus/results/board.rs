//! The table of everybody's numbers, and the prizes.

use super::Report;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::ScrollArea;
use core_sim::modes::{Award, AwardKind, TEAM_COLORS};
use core_sim::prelude::*;

const TABLE_WIDTH: f32 = 720.0;
/// Prizes on show, side by side under the podium.
const MOST_AWARDS: usize = 3;
/// Height of a line of the table: twelve fit without scrolling.
const LINE: f32 = 46.0;

/// A column of the table: title, width, and what it says about a seat.
struct Column {
    title: &'static str,
    width: f32,
    cell: fn(&SeatResult) -> String,
}

fn clock(seconds: f32) -> String {
    format!("{}:{:04.1}", seconds as u32 / 60, seconds % 60.0)
}

const WRECKS: Column = Column {
    title: "WRECKS",
    width: 88.0,
    cell: |s| s.score.wrecks.to_string(),
};
const LOSSES: Column = Column {
    title: "LOSSES",
    width: 88.0,
    cell: |s| s.score.deaths.to_string(),
};
const DAMAGE: Column = Column {
    title: "DAMAGE",
    width: 96.0,
    cell: |s| format!("{:.0}", s.stats.damage_dealt),
};
const AIM: Column = Column {
    title: "AIM",
    width: 72.0,
    cell: |s| {
        s.stats
            .accuracy()
            .map_or_else(|| "-".into(), |a| format!("{:.0}%", a * 100.0))
    },
};

fn columns(mode: GameMode) -> [Column; 4] {
    match mode {
        GameMode::Deathmatch | GameMode::TeamDemolition => [WRECKS, LOSSES, DAMAGE, AIM],
        GameMode::KingOfTheDresser => [
            Column {
                title: "ZONE",
                width: 88.0,
                cell: |s| format!("{} s", s.score.points),
            },
            WRECKS,
            LOSSES,
            DAMAGE,
        ],
        GameMode::RaceToKill => [
            Column {
                title: "TIME",
                width: 112.0,
                cell: |s| {
                    if s.score.finish > 0 {
                        clock(s.score.finish_time)
                    } else {
                        format!("lap {}", s.score.lap + 1)
                    }
                },
            },
            Column {
                title: "BEST LAP",
                width: 104.0,
                cell: |s| {
                    if s.score.best_lap > 0.0 {
                        clock(s.score.best_lap)
                    } else {
                        "-".into()
                    }
                },
            },
            WRECKS,
            LOSSES,
        ],
    }
}

pub(super) fn table(report: &Report) -> impl Bundle + use<> {
    let Report(results, me) = report;
    let head = line(
        "",
        "",
        columns(results.mode)
            .iter()
            .map(|c| (c.title.to_owned(), c.width))
            .collect(),
        Look::Head,
        None,
    );
    let rows: Vec<_> = results
        .seats
        .iter()
        .map(|seat| {
            line(
                &seat.place.to_string(),
                &seat.name,
                columns(results.mode)
                    .iter()
                    .map(|c| ((c.cell)(seat), c.width))
                    .collect(),
                if Some(seat.slot) == *me {
                    Look::Mine
                } else {
                    Look::Plain
                },
                results.has_teams.then_some(seat.team),
            )
        })
        .collect();
    (
        SlideIn::from_right(0.1),
        card_with(|node| {
            node.width = px(TABLE_WIDTH);
            node.max_height = percent(100);
            node.align_self = AlignSelf::FlexStart;
            node.flex_shrink = 0.0;
            node.padding = UiRect::all(px(space::M));
            node.row_gap = px(space::XS);
        }),
        Children::spawn((
            Spawn(head),
            Spawn((
                ScrollArea,
                Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: px(space::XS),
                    min_height: px(0),
                    overflow: Overflow::scroll_y(),
                    ..default()
                },
                Children::spawn(SpawnIter(rows.into_iter())),
            )),
        )),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Head,
    Plain,
    Mine,
}

fn line(
    place: &str,
    name: &str,
    cells: Vec<(String, f32)>,
    look: Look,
    team: Option<u8>,
) -> impl Bundle + use<> {
    let head = look == Look::Head;
    let (font, tint) = if head {
        (size::CAPTION - 2.0, color::INK_SOFT)
    } else {
        (size::BODY - 2.0, color::INK)
    };
    let stripe = team.map_or(Color::NONE, |t| {
        let [r, g, b] = TEAM_COLORS[usize::from(t) % TEAM_COLORS.len()];
        Color::srgb_u8(r, g, b)
    });
    (
        Node {
            height: px(if head { 30.0 } else { LINE }),
            align_items: AlignItems::Center,
            padding: UiRect::horizontal(px(space::S)),
            border: UiRect::left(px(if team.is_some() { 8.0 } else { 0.0 })),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            flex_shrink: 0.0,
            ..default()
        },
        BorderColor::all(stripe),
        BackgroundColor(match look {
            Look::Head => Color::NONE,
            Look::Plain => color::PAPER_DIM.with_alpha(0.45),
            Look::Mine => color::YELLOW,
        }),
        Children::spawn((
            Spawn((
                Node {
                    width: px(50),
                    ..default()
                },
                children![display(place.to_owned(), size::BODY, tint)],
            )),
            Spawn((
                Node {
                    flex_grow: 1.0,
                    flex_basis: px(0),
                    min_width: px(0),
                    overflow: Overflow::clip(),
                    ..default()
                },
                children![(
                    text(name.to_owned(), Face::Bold, font, tint),
                    TextLayout::new(Justify::Left, LineBreak::NoWrap),
                )],
            )),
            SpawnIter(cells.into_iter().map(move |(words, width)| {
                (
                    Node {
                        width: px(width),
                        justify_content: JustifyContent::FlexEnd,
                        flex_shrink: 0.0,
                        ..default()
                    },
                    children![(
                        text(words, Face::Bold, font, tint),
                        TextLayout::new(Justify::Right, LineBreak::NoWrap),
                    )],
                )
            })),
        )),
    )
}

/// A picture that fits the prize.
fn award_icon(kind: AwardKind) -> Icon {
    match kind {
        AwardKind::BestAim | AwardKind::WorstAim | AwardKind::BesideThePoint => Icon::Target,
        AwardKind::Fire => Icon::Flame,
        AwardKind::TopSpeed | AwardKind::Mileage | AwardKind::Flying => Icon::Gauge,
        AwardKind::FastestLap | AwardKind::Nap => Icon::Clock,
        AwardKind::DamageTaken | AwardKind::Untouched => Icon::Shield,
        AwardKind::MostWrecked | AwardKind::Grudge => Icon::Wreck,
        AwardKind::Crushing | AwardKind::Ramming | AwardKind::UpsideDown => Icon::Car,
        AwardKind::Streak => Icon::Bolt,
        AwardKind::Assists | AwardKind::FriendlyFire => Icon::People,
        AwardKind::Loitering | AwardKind::Peaceful => Icon::House,
        AwardKind::Mines | AwardKind::Falling | AwardKind::WrongWay => Icon::Warning,
        AwardKind::Pickups => Icon::Star,
        AwardKind::Carpet => Icon::Medal,
    }
}

pub(super) fn awards(report: &Report) -> impl Bundle + use<> {
    let Report(results, me) = report;
    // The player's own prizes first, then the most remarkable of the others.
    let mut shown: Vec<&Award> = results
        .awards
        .iter()
        .filter(|a| Some(a.slot) == *me)
        .collect();
    shown.extend(results.awards.iter().filter(|a| Some(a.slot) != *me));
    shown.truncate(MOST_AWARDS);
    let cards: Vec<_> = shown
        .into_iter()
        .map(|award| {
            let name = results
                .seat(award.slot)
                .map_or("", |seat| seat.name.as_str());
            award_card(award, name, Some(award.slot) == *me)
        })
        .collect();
    (
        SlideIn::from_left(0.1),
        Node {
            align_items: AlignItems::Stretch,
            justify_content: JustifyContent::Center,
            column_gap: px(space::M),
            margin: UiRect::bottom(px(space::M)),
            ..default()
        },
        Pickable::IGNORE,
        Children::spawn(SpawnIter(cards.into_iter())),
    )
}

fn award_card(award: &Award, name: &str, mine: bool) -> impl Bundle + use<> {
    (
        Node {
            // Equal widths, but one alone does not fill the whole row.
            flex_basis: px(0),
            flex_grow: 1.0,
            max_width: px(420),
            align_items: AlignItems::Center,
            column_gap: px(space::M),
            padding: UiRect::axes(px(space::M), px(space::S + space::XS)),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            ..default()
        },
        BackgroundColor(if mine { color::YELLOW } else { color::PAPER }),
        BorderColor::all(color::INK),
        BoxShadow::new(color::INK, px(0), px(7), px(0), px(0)),
        children![
            icon(award_icon(award.kind), 48.0, color::INK),
            (
                Node {
                    flex_direction: FlexDirection::Column,
                    flex_basis: px(0),
                    flex_grow: 1.0,
                    ..default()
                },
                children![
                    display(award.title(), size::BODY, color::INK),
                    text(
                        format!("{name}: {}", award.line),
                        Face::Regular,
                        size::CAPTION - 1.0,
                        color::INK_SOFT
                    ),
                ],
            ),
        ],
    )
}
