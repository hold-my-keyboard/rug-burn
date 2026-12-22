//! The right panel: name, the three budget gauges, statistics and the pros and cons of the part
//! under the pointer. Everything previews what that part would change.

use super::cards::{HEAT, POWER, WEIGHT};
use super::draft::{Draft, number, over_budget};
use super::facts::{Facts, Stat, facts};
use super::icons::{Icon, Icons};
use super::parts::Part;
use super::{Pointed, Section, fitted};
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui::{AngularColorStop, BackgroundGradient, ConicGradient};
use core_sim::loadout::Budget;
use core_sim::prelude::*;
use std::f32::consts::TAU;

/// How fast needles and bars follow, per second.
const FOLLOW: f32 = 14.0;
/// Room for the name of the build.
const WIDTH: f32 = 388.0;
/// The gauges are open at the bottom, like a speedometer.
const SWEEP: f32 = 0.75 * TAU;
const RING: f32 = 122.0;
/// Lines of pros and cons.
const LINES: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Weight,
    Power,
    Heat,
}

impl Kind {
    const ALL: [Self; 3] = [Self::Weight, Self::Power, Self::Heat];

    fn of(self, budget: Budget) -> f32 {
        match self {
            Self::Weight => budget.weight,
            Self::Power => budget.power,
            Self::Heat => budget.heat,
        }
    }

    fn look(self) -> (&'static str, Icon, Color, &'static str) {
        match self {
            Self::Weight => (
                "WEIGHT",
                Icon::Weight,
                WEIGHT,
                "What the shell can carry. Lighter cars pull away faster",
            ),
            Self::Power => (
                "POWER",
                Icon::Power,
                POWER,
                "What the battery can feed. Spare power refills boost sooner",
            ),
            Self::Heat => (
                "HEAT",
                Icon::Heat,
                HEAT,
                "What the shell can shed. Spare room cools the weapons faster",
            ),
        }
    }
}

/// One gauge: shares of the limit, following the build and the preview.
#[derive(Component)]
struct Gauge {
    kind: Kind,
    now: f32,
    next: f32,
}

#[derive(Component)]
struct GaugeValue(Kind);

#[derive(Component)]
struct GaugeLimit(Kind);

/// One statistics row: lengths of the bar, following the build and the preview.
#[derive(Component)]
struct Bar {
    stat: Stat,
    now: f32,
    next: f32,
}

/// The three pieces of a bar: what stays, what is gained, what is lost.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Piece {
    Kept,
    Gained,
    Lost,
}

#[derive(Component)]
struct StatValue(Stat);

#[derive(Component)]
struct BuildName;

#[derive(Component)]
struct BuildClass;

#[derive(Component)]
struct FactsTitle;

#[derive(Component)]
struct FactLine(usize);

#[derive(Component)]
struct FactSign(usize);

/// Fills the right panel.
pub fn spawn(panel: &mut ChildSpawnerCommands, icons: &Icons) {
    panel
        .spawn(Node {
            align_items: AlignItems::Center,
            ..row(space::S)
        })
        .with_children(|head| {
            head.spawn(Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                overflow: Overflow::clip(),
                ..column(0.0)
            })
            .with_children(|names| {
                names.spawn((
                    BuildName,
                    display("", 38.0, color::INK),
                    TextLayout::new(Justify::Left, LineBreak::NoWrap),
                ));
                names.spawn((BuildClass, caption("")));
            });
        });
    panel
        .spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        })
        .with_children(|gauges| {
            for kind in Kind::ALL {
                gauge(gauges, kind, icons);
            }
        });
    panel
        .spawn(Node {
            row_gap: px(3),
            ..column(3.0)
        })
        .with_children(|rows| {
            for stat in Stat::ALL {
                stat_row(rows, stat);
            }
        });
    panel.spawn(divider());
    panel
        .spawn(Node {
            // Always the same height, so nothing jumps while the pointer moves over the cards.
            height: px(232),
            ..column(2.0)
        })
        .with_children(|lines| {
            lines.spawn((
                FactsTitle,
                display("", 24.0, color::INK),
                TextLayout::new(Justify::Left, LineBreak::NoWrap),
            ));
            for index in 0..LINES {
                lines
                    .spawn(Node {
                        column_gap: px(space::S),
                        ..default()
                    })
                    .with_children(|line| {
                        line.spawn((
                            FactSign(index),
                            display("", 21.0, color::MINT),
                            Node {
                                width: px(14),
                                ..default()
                            },
                        ));
                        line.spawn((
                            FactLine(index),
                            text("", Face::Regular, 19.0, color::INK),
                            TextLayout::new(Justify::Left, LineBreak::NoWrap),
                        ));
                    });
            }
        });
}

fn gauge(gauges: &mut ChildSpawnerCommands, kind: Kind, icons: &Icons) {
    let (label, icon, tint, help) = kind.look();
    gauges
        .spawn((
            Node {
                align_items: AlignItems::Center,
                ..column(0.0)
            },
            Tooltip::new(help),
        ))
        .with_children(|column| {
            column
                .spawn((
                    Gauge {
                        kind,
                        now: 0.0,
                        next: 0.0,
                    },
                    Node {
                        width: px(RING),
                        height: px(RING),
                        border: UiRect::all(px(edge::NORMAL)),
                        border_radius: BorderRadius::MAX,
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        ..default()
                    },
                    BorderColor::all(color::INK),
                    BackgroundGradient::default(),
                    Pickable::IGNORE,
                ))
                .with_children(|ring| {
                    ring.spawn((
                        Node {
                            width: px(RING * 0.62),
                            height: px(RING * 0.62),
                            border: UiRect::all(px(3)),
                            border_radius: BorderRadius::MAX,
                            flex_direction: FlexDirection::Column,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            ..default()
                        },
                        BackgroundColor(color::PAPER_LIT),
                        BorderColor::all(color::INK),
                        Pickable::IGNORE,
                    ))
                    .with_children(|hub| {
                        hub.spawn((
                            GaugeValue(kind),
                            display("", 29.0, color::INK),
                            bevy::text::LineHeight::RelativeToFont(1.0),
                            Pickable::IGNORE,
                        ));
                        hub.spawn((
                            GaugeLimit(kind),
                            text("", Face::Bold, 18.0, color::INK_SOFT),
                            bevy::text::LineHeight::RelativeToFont(1.0),
                            Pickable::IGNORE,
                        ));
                    });
                });
            column
                .spawn((
                    Node {
                        margin: UiRect::top(px(-16)),
                        padding: UiRect::new(px(5), px(9), px(1), px(1)),
                        border: UiRect::all(px(edge::THIN)),
                        border_radius: BorderRadius::all(px(radius::SMALL)),
                        ..row(space::XS)
                    },
                    BackgroundColor(tint),
                    BorderColor::all(color::INK),
                    Pickable::IGNORE,
                ))
                .with_children(|tag| {
                    tag.spawn(icons.node(icon, 20.0, color::INK));
                    tag.spawn((display(label, 18.0, color::INK), Pickable::IGNORE));
                });
        });
}

fn stat_row(rows: &mut ChildSpawnerCommands, stat: Stat) {
    rows.spawn((
        Node {
            height: px(25),
            ..row(space::S)
        },
        Tooltip::new(stat.help()),
    ))
    .with_children(|line| {
        line.spawn((
            text(stat.label(), Face::Bold, 19.0, color::INK),
            TextLayout::new(Justify::Left, LineBreak::NoWrap),
            Node {
                width: px(124),
                ..default()
            },
            Pickable::IGNORE,
        ));
        line.spawn((
            Bar {
                stat,
                now: 0.0,
                next: 0.0,
            },
            Node {
                height: px(16),
                flex_grow: 1.0,
                border: UiRect::all(px(edge::THIN)),
                border_radius: BorderRadius::all(px(5)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(color::PAPER_DIM),
            BorderColor::all(color::INK),
            Pickable::IGNORE,
        ))
        .with_children(|bar| {
            for (piece, tint) in [
                (Piece::Kept, color::INK),
                (Piece::Gained, color::MINT),
                (Piece::Lost, color::RED),
            ] {
                bar.spawn((
                    piece,
                    Node {
                        height: percent(100),
                        ..default()
                    },
                    BackgroundColor(tint),
                    Pickable::IGNORE,
                ));
            }
        });
        // The text itself is only as wide as its letters: the box around it pushes it to the right.
        line.spawn((
            Node {
                width: px(92),
                justify_content: JustifyContent::FlexEnd,
                ..default()
            },
            Pickable::IGNORE,
            children![(
                StatValue(stat),
                display("", 19.0, color::INK),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
            )],
        ));
    });
}

/// Moves a value towards its goal, and onto it when it is close.
fn follow(value: &mut f32, goal: f32, dt: f32) {
    *value += (goal - *value) * (1.0 - (-FOLLOW * dt).exp());
    if (*value - goal).abs() < 1e-3 {
        *value = goal;
    }
}

/// The colours round a gauge.
fn ring_colors(now: f32, next: f32, tint: Color) -> Vec<AngularColorStop> {
    // A hair between two colours, so the edge is smooth and not a row of steps.
    const SOFT: f32 = 0.02;
    let free = color::PAPER_DIM;
    let (kept, reach) = (now.min(next).min(1.0), now.max(next).min(1.0));
    let fill = if next > 1.0 + 1e-3 { color::RED } else { tint };
    let change = if next > now {
        if next > 1.0 + 1e-3 {
            color::RED_LIT
        } else {
            color::WHITE
        }
    } else {
        color::MINT
    };
    let mut stops = Vec::with_capacity(8);
    let mut band = |tint: Color, from: f32, to: f32| {
        if to > from + 1e-4 {
            stops.push(AngularColorStop::new(tint, from * SWEEP + SOFT));
            stops.push(AngularColorStop::new(tint, to * SWEEP));
        }
    };
    band(fill, 0.0, kept);
    band(change, kept, reach);
    band(free, reach, 1.0);
    stops.push(AngularColorStop::new(color::INK, SWEEP + SOFT));
    stops.push(AngularColorStop::new(color::INK, TAU));
    stops
}

fn update_gauges(
    time: Res<Time<Real>>,
    draft: Res<Draft>,
    pointed: Res<Pointed>,
    mut gauges: Query<(&mut Gauge, &mut BackgroundGradient)>,
    mut values: Query<(&GaugeValue, &mut Text, &mut TextColor)>,
    mut limits: Query<(&GaugeLimit, &mut Text), Without<GaugeValue>>,
) {
    let next = pointed.build.as_ref().unwrap_or(draft.build());
    let (now_used, now_limit) = (draft.build().used(), draft.build().limit());
    let (used, limit) = (next.used(), next.limit());
    for (mut gauge, mut ring) in &mut gauges {
        let kind = gauge.kind;
        let goal = Vec2::new(
            kind.of(now_used) / kind.of(now_limit),
            kind.of(used) / kind.of(limit),
        );
        let before = Vec2::new(gauge.now, gauge.next);
        if before == goal && !ring.0.is_empty() {
            continue;
        }
        let dt = time.delta_secs().min(0.05);
        let mut after = before;
        follow(&mut after.x, goal.x, dt);
        follow(&mut after.y, goal.y, dt);
        gauge.now = after.x;
        gauge.next = after.y;
        // From the lower left round to the lower right.
        let start = std::f32::consts::PI + (TAU - SWEEP) / 2.0;
        *ring = BackgroundGradient::from(
            ConicGradient::new(
                UiPosition::CENTER,
                ring_colors(after.x, after.y, kind.look().2),
            )
            .with_start(start),
        );
    }
    if !draft.is_changed() && !pointed.is_changed() && values.iter().all(|v| !v.1.0.is_empty()) {
        return;
    }
    for (GaugeValue(kind), mut text, mut tint) in &mut values {
        let (value, most) = (kind.of(used), kind.of(limit));
        text.set_if_neq(Text(number(value)));
        tint.set_if_neq(TextColor(if value > most + 1e-3 {
            color::RED
        } else {
            color::INK
        }));
    }
    for (GaugeLimit(kind), mut text) in &mut limits {
        text.set_if_neq(Text(format!("of {}", number(kind.of(limit)))));
    }
}

fn update_bars(
    time: Res<Time<Real>>,
    draft: Res<Draft>,
    pointed: Res<Pointed>,
    mut bars: Query<(&mut Bar, &Children)>,
    mut pieces: Query<(&Piece, &mut Node)>,
    mut values: Query<(&StatValue, &mut Text, &mut TextColor)>,
) {
    let next = pointed.build.as_ref();
    let changed = draft.is_changed() || pointed.is_changed();
    for (mut bar, children) in &mut bars {
        let stat = bar.stat;
        let now = stat.share(stat.value(draft.build()));
        let then = next.map_or(now, |b| stat.share(stat.value(b)));
        if bar.now == now && bar.next == then {
            continue;
        }
        let dt = time.delta_secs().min(0.05);
        let (mut a, mut b) = (bar.now, bar.next);
        follow(&mut a, now, dt);
        follow(&mut b, then, dt);
        bar.now = a;
        bar.next = b;
        for child in children.iter() {
            if let Ok((piece, mut node)) = pieces.get_mut(child) {
                let width = match piece {
                    Piece::Kept => a.min(b),
                    Piece::Gained => (b - a).max(0.0),
                    Piece::Lost => (a - b).max(0.0),
                };
                node.width = percent(width * 100.0);
            }
        }
    }
    if !changed && values.iter().all(|v| !v.1.0.is_empty()) {
        return;
    }
    for (StatValue(stat), mut text, mut tint) in &mut values {
        let now = stat.value(draft.build());
        let then = next.map_or(now, |b| stat.value(b));
        text.set_if_neq(Text(stat.text(then)));
        // Below half a point nobody could tell the difference on the road.
        let change = stat.share(then) - stat.share(now);
        tint.set_if_neq(TextColor(if change > 0.005 {
            Color::srgb(0.02, 0.50, 0.36)
        } else if change < -0.005 {
            color::RED
        } else {
            color::INK
        }));
    }
}

fn update_words(
    draft: Res<Draft>,
    pointed: Res<Pointed>,
    section: Res<Section>,
    added: Query<(), Added<BuildName>>,
    mut texts: ParamSet<(
        Query<(&mut Text, &mut TextFont), With<BuildName>>,
        Query<(&mut Text, &mut TextColor), With<BuildClass>>,
        Query<&mut Text, With<FactsTitle>>,
        Query<(&FactLine, &mut Text)>,
        Query<(&FactSign, &mut Text, &mut TextColor)>,
    )>,
) {
    if !draft.is_changed() && !pointed.is_changed() && !section.is_changed() && added.is_empty() {
        return;
    }
    let shown = pointed.build.as_ref().unwrap_or(draft.build());
    for (mut text, mut font) in &mut texts.p0() {
        text.set_if_neq(Text(shown.name.clone()));
        font.set_if_neq(Face::Display.font(fitted(&shown.name, 38.0, WIDTH)));
    }
    let over = over_budget(shown);
    for (mut text, mut tint) in &mut texts.p1() {
        let class = shown.shell.class().label();
        let mass = VehicleStats::from_loadout(shown).mass;
        text.set_if_neq(Text(over.clone().unwrap_or_else(|| {
            format!("{class}, {mass:.0} g on the kitchen scale")
        })));
        tint.set_if_neq(TextColor(if over.is_some() {
            color::RED
        } else {
            color::INK_SOFT
        }));
    }
    // Among the saved builds it is about the shell of the one that is looked at.
    let part = pointed.part.unwrap_or_else(|| {
        section.slot().map_or(Part::Shell(shown.shell), |slot| {
            Part::of(draft.build(), slot)
        })
    });
    let Facts { pros, cons } = facts(part, draft.build());
    for mut text in &mut texts.p2() {
        text.set_if_neq(Text(part.label().to_owned()));
    }
    let line = |index: usize| {
        pros.get(index)
            .map(|l| (true, l))
            .or_else(|| cons.get(index.checked_sub(pros.len())?).map(|l| (false, l)))
    };
    for (FactLine(index), mut text) in &mut texts.p3() {
        text.set_if_neq(Text(
            line(*index).map(|(_, l)| l.clone()).unwrap_or_default(),
        ));
    }
    for (FactSign(index), mut text, mut tint) in &mut texts.p4() {
        let (sign, color) = match line(*index) {
            Some((true, _)) => ("+", Color::srgb(0.02, 0.50, 0.36)),
            Some((false, _)) => ("\u{2212}", color::RED),
            None => ("", color::INK),
        };
        text.set_if_neq(Text(sign.to_owned()));
        tint.set_if_neq(TextColor(color));
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (update_gauges, update_bars, update_words).run_if(super::open),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_colours_run_once_round_in_order() {
        for (now, next) in [
            (0.0, 0.0),
            (0.4, 0.7),
            (0.7, 0.4),
            (0.9, 1.6),
            (1.2, 0.3),
            (1.0, 1.0),
        ] {
            let stops = ring_colors(now, next, color::BLUE);
            let angles: Vec<f32> = stops.iter().filter_map(|s| s.angle).collect();
            assert!(
                angles.is_sorted_by(|a, b| a <= b),
                "{now} {next} {angles:?}"
            );
            assert_eq!(angles.last(), Some(&TAU));
        }
    }
}
