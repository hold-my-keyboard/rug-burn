//! Dialogs on the headless [`ModalDialog`]: a dimmed screen, a paper card with hazard tape on top.
//!
//! `ui::modal("Quit?", body, (ui::action_row(), children![...buttons]))` builds one; spawn it as
//! a root. While it is open only its buttons take keys (it is a [`NavScope`] on layer 10),
//! Escape or the gamepad's east button closes it, and so does a click on the dimmed area. For
//! yes/no questions use [`confirm`] and read [`ConfirmAnswer`].

use super::button::{ButtonSpec, button};
use super::card::hazard_tape;
use super::nav::{BackTaken, FocusFirst, NavScope};
use super::theme::{self, Face, color, edge, radius, size, space};
use bevy::prelude::*;
use bevy::ui_widgets::{Activate, ModalDialog, ModalDialogBarrier, RequestClose, observe};

/// Root of an open dialog: everything of it despawns with this entity.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct UiModal;

/// A yes/no dialog made by [`confirm`], with the number its answer comes back under.
#[derive(Component, Clone, Copy, Debug)]
pub struct ConfirmTag(pub u32);

/// The answer to a [`confirm`] dialog. Closing it with Escape counts as `accepted: false`.
#[derive(Message, Clone, Copy, Debug)]
pub struct ConfirmAnswer {
    pub tag: u32,
    pub accepted: bool,
}

/// The row that holds a dialog's buttons, pushed to the right.
pub fn action_row() -> impl Bundle {
    Node {
        justify_content: JustifyContent::FlexEnd,
        column_gap: px(space::M),
        margin: UiRect::top(px(space::S)),
        ..default()
    }
}

/// A dialog with a title, a body and a row of actions. The caller adds observers to the buttons
/// and closes the dialog by despawning the [`UiModal`] root, or by triggering [`RequestClose`].
pub fn modal(title: impl Into<String>, body: impl Bundle, actions: impl Bundle) -> impl Bundle {
    (
        Name::new("Dialog"),
        UiModal,
        ModalDialogBarrier,
        NavScope::DIALOG,
        GlobalZIndex(100),
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            width: percent(100),
            height: percent(100),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(color::DIM),
        children![(
            ModalDialog,
            Node {
                min_width: px(640),
                max_width: px(1040),
                flex_direction: FlexDirection::Column,
                border: UiRect::all(px(edge::HEAVY)),
                border_radius: BorderRadius::all(px(radius::LARGE)),
                overflow: Overflow::clip(),
                ..default()
            },
            BackgroundColor(color::PAPER),
            BorderColor::all(color::INK),
            BoxShadow::new(color::INK, px(0), px(14), px(0), px(0)),
            children![
                hazard_tape(34.0, 1400.0),
                (
                    Node {
                        flex_direction: FlexDirection::Column,
                        padding: UiRect::all(px(space::XL)),
                        row_gap: px(space::L),
                        ..default()
                    },
                    children![
                        theme::display(title.into().to_uppercase(), size::HEADING, color::INK),
                        body,
                        actions,
                    ],
                ),
            ],
        )],
    )
}

/// A yes/no question. The answer arrives as a [`ConfirmAnswer`] with `tag`. `destructive` makes
/// the yes button red.
pub fn confirm(
    title: impl Into<String>,
    text: impl Into<String>,
    yes: impl Into<String>,
    destructive: bool,
    tag: u32,
) -> impl Bundle {
    let spec = ButtonSpec::new(yes);
    let spec = if destructive {
        spec.danger()
    } else {
        spec.primary()
    };
    (
        ConfirmTag(tag),
        modal(
            title,
            theme::text(text, Face::Regular, size::BODY, color::INK),
            (
                action_row(),
                children![
                    (
                        button(ButtonSpec::new("Cancel")),
                        FocusFirst,
                        observe(move |ev: On<Activate>, mut ctx: AnswerContext| {
                            ctx.answer(ev.entity, tag, false);
                        }),
                    ),
                    (
                        button(spec),
                        observe(move |ev: On<Activate>, mut ctx: AnswerContext| {
                            ctx.answer(ev.entity, tag, true);
                        }),
                    ),
                ],
            ),
        ),
    )
}

#[derive(bevy::ecs::system::SystemParam)]
struct AnswerContext<'w, 's> {
    parents: Query<'w, 's, &'static ChildOf>,
    modals: Query<'w, 's, (), With<UiModal>>,
    answers: MessageWriter<'w, ConfirmAnswer>,
    commands: Commands<'w, 's>,
}

impl AnswerContext<'_, '_> {
    fn answer(&mut self, button: Entity, tag: u32, accepted: bool) {
        self.answers.write(ConfirmAnswer { tag, accepted });
        if let Some(root) = self
            .parents
            .iter_ancestors(button)
            .find(|e| self.modals.contains(*e))
        {
            self.commands.entity(root).despawn();
        }
    }
}

/// The dimmed area was clicked, Escape was pressed or the gamepad went back.
fn close(
    ev: On<RequestClose>,
    modals: Query<Option<&ConfirmTag>, With<UiModal>>,
    mut taken: ResMut<BackTaken>,
    mut answers: MessageWriter<ConfirmAnswer>,
    mut commands: Commands,
) {
    if let Ok(tag) = modals.get(ev.source) {
        // The dialog is gone before the navigation looks at Escape: without this the same press
        // would leave the screen behind it as well.
        taken.0 = true;
        if let Some(ConfirmTag(tag)) = tag {
            answers.write(ConfirmAnswer {
                tag: *tag,
                accepted: false,
            });
        }
        commands.entity(ev.source).despawn();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_message::<ConfirmAnswer>().add_observer(close);
}
