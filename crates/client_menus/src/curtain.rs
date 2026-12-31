//! What covers the screen between two scenes: the lid of a toy box, closing along a slanted seam
//! with hazard tape over it. While the game loads the box stays shut, with the name of the game
//! on the lid and a progress bar below the seam.

use bevy::prelude::*;
use client_base::flow::{Curtain, LoadProgress};
use client_base::state::AppState;
use client_ui::{self as ui, *};
use core_sim::brand;

/// How the seam slopes, in degrees.
const SLOPE: f32 = -8.0;
/// The box is drawn this much larger than the screen, so that its corners never show.
const OVERSIZE: f32 = 1.12;
/// Screens let their parts fly in once the box is open this far.
const ENTRANCE_AT: f32 = 0.85;
/// Thickness of the tape, and how far it is pulled along the seam while the box moves.
const TAPE: f32 = 64.0;
const TAPE_PULL: f32 = 420.0;

#[derive(Component)]
struct Cover;

/// The tilted sheet that holds both halves.
#[derive(Component)]
struct Sheet;

/// A half of the box; -1 is the lid, 1 the bottom.
#[derive(Component)]
struct Half(f32);

#[derive(Component)]
struct Seam;

/// Only there while the game loads.
#[derive(Component)]
struct LoadingOnly;

/// A line of words on the loading screen.
#[derive(Component, Clone, Copy)]
enum Line {
    Task,
    Percent,
    /// Why it takes so long.
    Reason,
}

/// Making every texture, shape and sound of the room takes minutes, and what is ready is kept.
const REASON: &str = "The room is being made. This happens once and can take a few minutes.";

fn half(side: f32, fill: Color, content: impl Bundle) -> impl Bundle {
    let lid = side < 0.0;
    (
        Half(side),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            width: percent(100),
            top: if lid { px(0) } else { percent(50) },
            height: percent(50),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            justify_content: if lid {
                JustifyContent::FlexEnd
            } else {
                JustifyContent::FlexStart
            },
            padding: if lid {
                UiRect::bottom(px(TAPE / 2.0 + space::XL))
            } else {
                UiRect::top(px(TAPE / 2.0 + space::XL + space::M))
            },
            ..default()
        },
        BackgroundColor(fill),
        Pickable::IGNORE,
        children![content],
    )
}

fn build(mut commands: Commands, curtain: Res<Curtain>) {
    if !curtain.drawn {
        return;
    }
    commands.spawn((
        Name::new("Curtain"),
        Cover,
        Pickable::default(),
        GlobalZIndex(500),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            overflow: Overflow::clip(),
            ..default()
        },
        children![(
            Sheet,
            Node {
                position_type: PositionType::Absolute,
                ..default()
            },
            UiTransform::from_rotation(Rot2::degrees(SLOPE)),
            Pickable::IGNORE,
            children![
                half(1.0, color::NIGHT, loading_bar()),
                half(-1.0, color::ORANGE, title()),
                (
                    Seam,
                    Node {
                        position_type: PositionType::Absolute,
                        left: percent(-20),
                        width: percent(140),
                        top: percent(50),
                        height: px(TAPE),
                        margin: UiRect::top(px(-TAPE / 2.0)),
                        ..default()
                    },
                    Pickable::IGNORE,
                    children![hazard_tape(TAPE, 6400.0)],
                ),
            ],
        )],
    ));
}

fn title() -> impl Bundle {
    (
        LoadingOnly,
        Node {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(space::S),
            ..default()
        },
        Pickable::IGNORE,
        children![
            StickerText::new(brand::TAGLINE, 74.0).style(StickerStyle::Blue),
            StickerText::new(brand::TITLE, 230.0),
        ],
    )
}

fn loading_bar() -> impl Bundle {
    (
        LoadingOnly,
        Node {
            width: px(860),
            flex_direction: FlexDirection::Column,
            row_gap: px(space::M),
            ..default()
        },
        Pickable::IGNORE,
        children![
            (
                Node {
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
                children![
                    (
                        Line::Task,
                        ui::text("", Face::Bold, size::LABEL, color::PAPER)
                    ),
                    (Line::Percent, display("", size::HEADING, color::YELLOW)),
                ],
            ),
            progress_bar(0.0),
            (
                Line::Reason,
                ui::text("", Face::Regular, size::BODY, color::PAPER_DIM)
            ),
        ],
    )
}

fn show_progress(
    progress: Res<LoadProgress>,
    mut bars: Query<&mut Progress, With<ChildOf>>,
    parts: Query<&Children, With<LoadingOnly>>,
    mut lines: Query<(&mut Text, &Line)>,
) {
    for children in &parts {
        for child in children.iter() {
            if let Ok(mut bar) = bars.get_mut(child) {
                bar.value = progress.done;
            }
        }
    }
    for (mut text, line) in &mut lines {
        let words = match line {
            Line::Task => progress.line(),
            Line::Percent => format!("{}%", (progress.done * 100.0).round()),
            Line::Reason if progress.fresh => REASON.to_owned(),
            Line::Reason => String::new(),
        };
        if text.0 != words {
            text.0 = words;
        }
    }
}

/// Slides the halves to where the curtain is.
fn pull(
    mut commands: Commands,
    curtain: Res<Curtain>,
    metrics: Res<ViewMetrics>,
    mut entrances: ResMut<EntrancesHeld>,
    mut cover: Query<(Entity, &mut Visibility, &mut Pickable, Has<NavScope>), With<Cover>>,
    mut sheet: Query<&mut Node, With<Sheet>>,
    mut halves: Query<(&Half, &mut UiTransform), Without<Seam>>,
    mut seam: Query<&mut UiTransform, With<Seam>>,
) {
    let Ok((entity, mut shown, mut pickable, blocks)) = cover.single_mut() else {
        return;
    };
    entrances.set_if_neq(EntrancesHeld(curtain.cover > ENTRANCE_AT));
    shown.set_if_neq(if curtain.cover > 0.0 {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    });
    // On the way in it takes keys and clicks away from the screen that is about to go.
    let block = curtain.cover > 0.0 && !curtain.leaving;
    if block != blocks {
        if block {
            commands.entity(entity).insert(NavScope::COVER);
        } else {
            commands.entity(entity).remove::<NavScope>();
        }
        *pickable = if block {
            Pickable::default()
        } else {
            Pickable::IGNORE
        };
    }
    if curtain.cover <= 0.0 {
        return;
    }

    let size = metrics.size;
    let side = size.length() * OVERSIZE;
    if let Ok(mut node) = sheet.single_mut() {
        let (left, top) = ((size.x - side) / 2.0, (size.y - side) / 2.0);
        if node.width != px(side) || node.left != px(left) {
            (node.width, node.height) = (px(side), px(side));
            (node.left, node.top) = (px(left), px(top));
        }
    }
    // It slams shut and lifts off gently.
    let shut = if curtain.leaving {
        EaseFunction::CubicInOut.sample_clamped(curtain.cover)
    } else {
        EaseFunction::QuadraticIn.sample_clamped(curtain.cover)
    };
    let open = 1.0 - shut;
    let slope = SLOPE.to_radians();
    let reach = (size.y * slope.cos() + size.x * slope.sin().abs()) / 2.0 + TAPE;
    for (Half(side), mut transform) in &mut halves {
        transform.translation = Val2::px(0, side * open * reach);
    }
    for mut transform in &mut seam {
        // The tape stays on the lid.
        transform.translation = Val2::px(open * TAPE_PULL, -open * reach);
    }
}

/// The name and the bar belong to the first loading only.
fn clear_loading(
    mut commands: Commands,
    curtain: Res<Curtain>,
    parts: Query<Entity, With<LoadingOnly>>,
) {
    if curtain.is_open() {
        for part in &parts {
            commands.entity(part).despawn();
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, build).add_systems(
        Update,
        (
            show_progress.run_if(in_state(AppState::Loading)),
            pull,
            clear_loading.run_if(not(in_state(AppState::Loading))),
        ),
    );
}
