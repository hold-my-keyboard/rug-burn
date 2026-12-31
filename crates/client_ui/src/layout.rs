//! Scaling with the window and the centred 21:9 area.
//!
//! Layouts are written for a window 1080 high. [`UiScale`] follows the real height, so the same
//! screen fits 720p and 7680x2160. On screens wider than 21:9 the usable area stays 21:9 and
//! the rest is left empty, so nothing sits at the far edge of a dual-4K monitor.

use super::nav::NavScope;
use super::theme::{DESIGN_HEIGHT, MAX_ASPECT, space};
use bevy::camera::visibility::VisibilitySystems;
use bevy::prelude::*;
use bevy::ui::UiScale;

/// Smallest and largest scale the interface is drawn at.
const MIN_SCALE: f32 = 0.5;
const MAX_SCALE: f32 = 4.0;
/// Every screen fits into this width. A window narrower than 16:10 gets smaller widgets instead of
/// cards that lie on top of each other.
const NARROWEST: f32 = 1728.0;

/// Size of the window in design pixels, after scaling.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ViewMetrics {
    /// Full width and height.
    pub size: Vec2,
    /// Width of the 21:9 area the interface lives in, never wider than `size.x`.
    pub safe_width: f32,
}

fn fit_scale(
    cameras: Query<&Camera, With<IsDefaultUiCamera>>,
    mut scale: ResMut<UiScale>,
    mut metrics: ResMut<ViewMetrics>,
) {
    let Some(logical) = cameras.iter().find_map(Camera::logical_viewport_size) else {
        return;
    };
    if logical.min_element() < 1.0 {
        return;
    }
    let wanted = (logical.y / DESIGN_HEIGHT)
        .min(logical.x / NARROWEST)
        .clamp(MIN_SCALE, MAX_SCALE);
    if (scale.0 - wanted).abs() > 1e-4 {
        scale.0 = wanted;
    }
    let size = logical / wanted;
    let next = ViewMetrics {
        size,
        safe_width: size.x.min(DESIGN_HEIGHT * MAX_ASPECT),
    };
    if *metrics != next {
        *metrics = next;
    }
}

/// A full-window layer for one screen. `content` goes into the centred 21:9 area, as a column
/// with [`space::XL`] padding. The layer is a [`NavScope`], so only this screen takes keys.
pub fn screen(name: &'static str, content: impl Bundle) -> impl Bundle {
    (
        Name::new(name),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            ..default()
        },
        NavScope::SCREEN,
        Pickable::IGNORE,
        children![(safe_area(), children![content])],
    )
}

/// The 21:9 area itself, for layers that build their own root.
pub fn safe_area() -> impl Bundle {
    (
        Name::new("Safe area"),
        Node {
            width: percent(100),
            max_width: px(DESIGN_HEIGHT * MAX_ASPECT),
            height: percent(100),
            flex_direction: FlexDirection::Column,
            padding: UiRect::all(px(space::XL)),
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// A full-window colour wash behind the content of a screen (the dimmer behind dialogs, the
/// tint of the pause screen).
pub fn dimmer(tint: Color) -> impl Bundle {
    (
        Name::new("Dimmer"),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(tint),
        Pickable::IGNORE,
    )
}

/// An empty spacer that takes all the room left in its row or column.
pub fn grow() -> impl Bundle {
    Node {
        flex_grow: 1.0,
        ..default()
    }
}

/// A row with the usual gap, children centred vertically.
pub fn row(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Row,
        align_items: AlignItems::Center,
        column_gap: px(gap),
        ..default()
    }
}

/// A column with the usual gap.
pub fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}

/// Screens step aside while a [panel](NavScope::PANEL) is open over them. They stay as they are and
/// come back when it closes.
fn step_aside(mut roots: Query<(&NavScope, &mut Visibility)>) {
    let covered = roots.iter().any(|(scope, _)| *scope == NavScope::PANEL);
    for (scope, mut shown) in &mut roots {
        if *scope == NavScope::SCREEN {
            shown.set_if_neq(if covered {
                Visibility::Hidden
            } else {
                Visibility::Inherited
            });
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<ViewMetrics>()
        .add_systems(PreUpdate, fit_scale)
        .add_systems(
            PostUpdate,
            step_aside.before(VisibilitySystems::VisibilityPropagate),
        );
}
