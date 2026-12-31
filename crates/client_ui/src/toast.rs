//! Short messages that slide in at the top of the screen and leave by themselves: errors that
//! need to be readable, "Copied", "Saved".
//!
//! `toasts.write(Toast::error("Could not reach 10.0.0.5"))`.

use super::theme::{self, Face, color, edge, radius, size, space};
use bevy::prelude::*;

/// Seconds a toast stays, by kind. Errors stay longer because they have to be read.
const STAY: f32 = 3.6;
const STAY_ERROR: f32 = 7.0;
/// Seconds to slide in and out.
const SLIDE: f32 = 0.28;
const SLIDE_DISTANCE: f32 = 140.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToastKind {
    #[default]
    Info,
    Good,
    Error,
}

/// Asks for a message to be shown.
#[derive(Message, Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub kind: ToastKind,
}

impl Toast {
    pub fn info(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ToastKind::Info,
        }
    }

    pub fn good(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ToastKind::Good,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            kind: ToastKind::Error,
        }
    }
}

/// How far below the top edge toasts appear, in design pixels. A screen with tabs up there moves
/// them down while it is open.
#[derive(Resource, Clone, Copy, Debug)]
pub struct ToastInset(pub f32);

impl Default for ToastInset {
    fn default() -> Self {
        Self(space::L)
    }
}

#[derive(Component)]
struct Lane;

#[derive(Component)]
struct Life {
    age: f32,
    stay: f32,
}

fn lane(mut commands: Commands) {
    commands.spawn((
        Name::new("Toasts"),
        Lane,
        GlobalZIndex(300),
        Pickable::IGNORE,
        Node {
            position_type: PositionType::Absolute,
            top: px(space::L),
            left: px(0),
            width: percent(100),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::Center,
            row_gap: px(space::S),
            ..default()
        },
    ));
}

fn show(
    mut toasts: MessageReader<Toast>,
    inset: Res<ToastInset>,
    mut lanes: Query<(Entity, &mut Node), With<Lane>>,
    mut commands: Commands,
) {
    let Ok((lane, mut node)) = lanes.single_mut() else {
        toasts.clear();
        return;
    };
    if inset.is_changed() {
        node.top = px(inset.0);
    }
    for toast in toasts.read() {
        let (tint, stay) = match toast.kind {
            ToastKind::Info => (color::BLUE, STAY),
            ToastKind::Good => (color::MINT, STAY),
            ToastKind::Error => (color::RED, STAY_ERROR),
        };
        commands.spawn((
            Name::new("Toast"),
            ChildOf(lane),
            Life { age: 0.0, stay },
            Pickable::IGNORE,
            Node {
                max_width: px(1100),
                padding: UiRect::new(
                    px(space::L),
                    px(space::L),
                    px(space::S + 2.0),
                    px(space::S + 2.0),
                ),
                border: UiRect::all(px(edge::NORMAL)),
                border_radius: BorderRadius::all(px(radius::MEDIUM)),
                align_items: AlignItems::Center,
                column_gap: px(space::M),
                ..default()
            },
            BackgroundColor(color::PAPER),
            BorderColor::all(color::INK),
            BoxShadow::new(color::INK, px(0), px(6), px(0), px(0)),
            UiTransform::from_translation(Val2::px(0.0, -SLIDE_DISTANCE)),
            children![
                (
                    Node {
                        width: px(22),
                        height: px(22),
                        border: UiRect::all(px(edge::THIN)),
                        border_radius: BorderRadius::MAX,
                        flex_shrink: 0.0,
                        ..default()
                    },
                    BackgroundColor(tint),
                    BorderColor::all(color::INK),
                ),
                theme::text(toast.text.clone(), Face::Bold, size::BODY, color::INK),
            ],
        ));
    }
}

fn age(
    time: Res<Time<Real>>,
    mut toasts: Query<(Entity, &mut Life, &mut UiTransform)>,
    mut commands: Commands,
) {
    for (entity, mut life, mut transform) in &mut toasts {
        life.age += time.delta_secs();
        let into = (life.age / SLIDE).clamp(0.0, 1.0);
        let out = ((life.age - life.stay) / SLIDE).clamp(0.0, 1.0);
        // Ease out going in, ease in going out.
        let y = -SLIDE_DISTANCE * ((1.0 - into).powi(3) + out * out);
        transform.translation = Val2::px(0.0, y);
        if life.age > life.stay + SLIDE {
            commands.entity(entity).despawn();
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_message::<Toast>()
        .init_resource::<ToastInset>()
        .add_systems(Startup, lane)
        .add_systems(Update, (show, age).chain());
}
