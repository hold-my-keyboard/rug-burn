//! Buttons: the headless [`Button`] with a sticker skin.
//!
//! ```ignore
//! commands.spawn((
//!     ui::button(ButtonSpec::new("Play").primary().big()),
//!     observe(|_: On<Activate>, mut next: ResMut<NextState<AppState>>| next.set(AppState::Match)),
//! ));
//! ```

use super::art::{Icon, icon};
use super::nav::{Focusable, UiConfirm};
use super::skin::{Skin, SkinText};
use super::theme::{self, Face, edge, radius, size};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button};

/// Width for the icon of a [left-aligned](ButtonSpec::left) button.
const LEFT_ICON: f32 = 54.0;

/// Which colours a button wears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonKind {
    /// Cream paper.
    #[default]
    Paper,
    /// Track orange: what the screen is for.
    Primary,
    Blue,
    /// Red: destroys something.
    Danger,
}

impl ButtonKind {
    fn skin(self) -> Skin {
        match self {
            Self::Paper => Skin::PAPER,
            Self::Primary => Skin::ORANGE,
            Self::Blue => Skin::BLUE,
            Self::Danger => Skin::RED,
        }
    }
}

/// How large: menu buttons are big, toolbars small.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    Small,
    #[default]
    Normal,
    Big,
}

/// Describes a button for [`button`].
#[derive(Clone, Debug)]
pub struct ButtonSpec {
    pub label: String,
    pub kind: ButtonKind,
    pub size: ButtonSize,
    /// Smallest width in design pixels. 0 = fit the label.
    pub width: f32,
    pub icon: Option<Icon>,
    /// Icon and label start at the left edge, for buttons that stand under each other.
    pub left: bool,
}

impl ButtonSpec {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            kind: ButtonKind::Paper,
            size: ButtonSize::Normal,
            width: 0.0,
            icon: None,
            left: false,
        }
    }

    /// A picture in front of the label.
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn primary(mut self) -> Self {
        self.kind = ButtonKind::Primary;
        self
    }

    pub fn blue(mut self) -> Self {
        self.kind = ButtonKind::Blue;
        self
    }

    pub fn danger(mut self) -> Self {
        self.kind = ButtonKind::Danger;
        self
    }

    pub fn big(mut self) -> Self {
        self.size = ButtonSize::Big;
        self
    }

    pub fn small(mut self) -> Self {
        self.size = ButtonSize::Small;
        self
    }

    /// Puts the label at the left edge.
    pub fn left(mut self) -> Self {
        self.left = true;
        self
    }

    pub fn wide(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

/// A button. Add an observer for [`Activate`] to the entity to react.
pub fn button(spec: ButtonSpec) -> impl Bundle {
    let skin = spec.kind.skin();
    let (height, font, pad) = match spec.size {
        ButtonSize::Small => (48.0, size::BODY, 22.0),
        ButtonSize::Normal => (64.0, size::BUTTON, 30.0),
        ButtonSize::Big => (88.0, size::HEADING, 44.0),
    };
    (
        Name::new(format!("Button {}", spec.label)),
        Button,
        Focusable,
        skin,
        Node {
            min_width: px(spec.width),
            min_height: px(height),
            padding: UiRect::axes(px(pad), px(6)),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            justify_content: if spec.left {
                JustifyContent::FlexStart
            } else {
                JustifyContent::Center
            },
            align_items: AlignItems::Center,
            ..default()
        },
        children![
            // A strip of shine along the top edge: moulded plastic, not a flat box.
            (
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(9),
                    right: percent(9),
                    top: px(5),
                    height: px(5),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                },
                BackgroundColor(Color::srgba(1.0, 1.0, 1.0, 0.30)),
                Pickable::IGNORE,
            ),
            (
                Node {
                    align_items: AlignItems::Center,
                    column_gap: px(font * 0.45),
                    ..default()
                },
                Pickable::IGNORE,
                Children::spawn((
                    SpawnIter(
                        spec.icon
                            .map(|i| {
                                (
                                    // Icons of one size, whatever the label is, stand in a column.
                                    Node {
                                        width: px(if spec.left { LEFT_ICON } else { font * 1.1 }),
                                        justify_content: JustifyContent::Center,
                                        ..default()
                                    },
                                    Pickable::IGNORE,
                                    children![icon(i, font * 1.1, skin.text)],
                                )
                            })
                            .into_iter(),
                    ),
                    Spawn((
                        SkinText,
                        Pickable::IGNORE,
                        theme::text(spec.label.to_uppercase(), Face::Display, font, skin.text),
                        TextLayout::new(Justify::Center, LineBreak::NoWrap),
                    )),
                )),
            ),
        ],
    )
}

/// The orange button of a screen.
pub fn primary(label: impl Into<String>) -> impl Bundle {
    button(ButtonSpec::new(label).primary())
}

/// An ordinary paper button.
pub fn secondary(label: impl Into<String>) -> impl Bundle {
    button(ButtonSpec::new(label))
}

/// A red button for something that cannot be undone.
pub fn danger(label: impl Into<String>) -> impl Bundle {
    button(ButtonSpec::new(label).danger())
}

/// Turns a button off or on. Disabled buttons show it and ignore presses, but can still be
/// focused and show their tooltip, which is where the reason goes.
pub fn set_enabled(commands: &mut Commands, entity: Entity, enabled: bool) {
    if enabled {
        commands.entity(entity).remove::<InteractionDisabled>();
    } else {
        commands.entity(entity).insert(InteractionDisabled);
    }
}

fn confirm_button(
    ev: On<UiConfirm>,
    buttons: Query<Has<InteractionDisabled>, With<Button>>,
    mut commands: Commands,
) {
    if let Ok(disabled) = buttons.get(ev.entity)
        && !disabled
    {
        commands.trigger(Activate { entity: ev.entity });
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(confirm_button);
}
