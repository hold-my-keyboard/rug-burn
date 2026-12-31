//! One line to type into: names, addresses, numbers.
//!
//! ```ignore
//! commands.spawn((
//!     ui::text_field(FieldSpec::new("Ada").most(18).empty_hint("Your name")),
//!     observe(|ev: On<FieldEdited>, mut profile: ResMut<Profile>| {
//!         if ev.how.is_finished() { profile.name = ev.text.clone(); }
//!     }),
//! ));
//! ```
//!
//! With the focus on it, keys type and left and right move the cursor; up and down go on to the
//! next widget. Enter finishes. Escape takes back what was typed since the focus came, and only
//! then goes back like everywhere else. To change the text from code, set [`TextField::text`].

use super::nav::{BackTaken, Focusable};
use super::skin::Skin;
use super::theme::{Face, color, edge, radius, size, text};
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input_focus::{FocusCause, FocusGained, FocusLost, FocusedInput, InputFocus};
use bevy::prelude::*;
use bevy::text::{EditableText, EditableTextFilter, TextCursorStyle, TextEdit, TextEditChange};
use bevy::ui_widgets::{SelectAllOnFocus, TextInput, observe};

/// Room round the text. With one line of text the field is as high as a button.
const PAD: Vec2 = Vec2::new(18.0, 10.0);
/// Colour of selected text's background.
const MARKER: Color = Color::srgb(1.0, 0.86, 0.42);

/// How far typing has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edited {
    /// In the middle of it.
    Typing,
    /// The focus went elsewhere.
    Left,
    /// Enter was pressed.
    Entered,
}

impl Edited {
    pub fn is_finished(self) -> bool {
        self != Self::Typing
    }
}

/// The text of a [`text_field`] changed or was finished.
#[derive(EntityEvent, Clone, Debug)]
pub struct FieldEdited {
    pub entity: Entity,
    pub text: String,
    pub how: Edited,
}

/// Describes a field for [`text_field`].
#[derive(Clone, Debug)]
pub struct FieldSpec {
    text: String,
    width: f32,
    most: usize,
    empty_hint: String,
    allowed: fn(char) -> bool,
    clean: fn(&str) -> String,
}

impl FieldSpec {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            width: 380.0,
            most: 40,
            empty_hint: String::new(),
            allowed: |c| !c.is_control(),
            clean: |text| text.trim().to_owned(),
        }
    }

    pub fn wide(mut self, width: f32) -> Self {
        self.width = width;
        self
    }

    /// Longest text, in characters.
    pub fn most(mut self, characters: usize) -> Self {
        self.most = characters;
        self
    }

    /// Shown in grey while nothing is typed.
    pub fn empty_hint(mut self, hint: impl Into<String>) -> Self {
        self.empty_hint = hint.into();
        self
    }

    /// Other characters cannot be typed or pasted.
    pub fn allowed(mut self, allowed: fn(char) -> bool) -> Self {
        self.allowed = allowed;
        self
    }

    /// Tidies the text when it is finished. Otherwise it is only trimmed.
    pub fn clean(mut self, clean: fn(&str) -> String) -> Self {
        self.clean = clean;
        self
    }
}

/// What a field says. Set `text` to change it from outside.
#[derive(Component, Clone, Debug)]
pub struct TextField {
    pub text: String,
    clean: fn(&str) -> String,
    /// What it said when the focus came.
    before: String,
}

/// The part inside that has the focus and the text.
#[derive(Component)]
struct Line;

#[derive(Component)]
struct EmptyHint;

/// A field to type into. Observe [`FieldEdited`] on it.
pub fn text_field(spec: FieldSpec) -> impl Bundle {
    let allowed = spec.allowed;
    let hint_shown = if spec.text.is_empty() {
        Visibility::Inherited
    } else {
        Visibility::Hidden
    };
    (
        Name::new("Text field"),
        Node {
            width: px(spec.width),
            flex_shrink: 0.0,
            ..default()
        },
        children![
            (
                Line,
                Focusable,
                TextInput,
                SelectAllOnFocus,
                EditableText {
                    max_characters: Some(spec.most),
                    cursor_width: 0.12,
                    ..EditableText::new(&spec.text)
                },
                EditableTextFilter::new(allowed),
                Face::Bold.font(size::BODY),
                TextColor(color::INK),
                TextLayout::new(Justify::Left, LineBreak::NoWrap),
                TextCursorStyle {
                    color: color::ORANGE_DEEP,
                    selection_color: MARKER,
                    unfocused_selection_color: Color::NONE,
                    selected_text_color: Some(color::INK),
                    selection_radius: 0.12,
                },
                Skin {
                    fill: color::WHITE,
                    lit: color::WHITE,
                    pressed: color::WHITE,
                    depth: 0.0,
                    flat: true,
                    ..Skin::PAPER
                },
                Node {
                    flex_grow: 1.0,
                    min_width: px(0),
                    padding: UiRect::axes(px(PAD.x), px(PAD.y)),
                    border: UiRect::all(px(edge::NORMAL)),
                    border_radius: BorderRadius::all(px(radius::SMALL)),
                    ..default()
                },
                observe(keys),
                observe(arrive),
                observe(leave),
            ),
            (
                EmptyHint,
                text(
                    spec.empty_hint,
                    Face::Regular,
                    size::BODY,
                    color::INK_SOFT.with_alpha(0.6)
                ),
                hint_shown,
                Node {
                    position_type: PositionType::Absolute,
                    left: px(PAD.x + edge::NORMAL),
                    top: px(PAD.y + edge::NORMAL),
                    ..default()
                },
                Pickable::IGNORE,
            ),
        ],
        TextField {
            before: spec.text.clone(),
            text: spec.text,
            clean: spec.clean,
        },
    )
}

/// Somebody is typing: single-letter shortcuts must wait. A run condition, use it with `not(..)`.
pub fn typing(focus: Res<InputFocus>, lines: Query<(), With<TextInput>>) -> bool {
    focus.get().is_some_and(|e| lines.contains(e))
}

/// The text changed under the cursor.
fn typed(
    ev: On<TextEditChange>,
    lines: Query<(&EditableText, &ChildOf), With<Line>>,
    mut fields: Query<&mut TextField>,
    mut commands: Commands,
) {
    let Ok((line, parent)) = lines.get(ev.event_target()) else {
        return;
    };
    let entity = parent.parent();
    let Ok(mut field) = fields.get_mut(entity) else {
        return;
    };
    // Moving the cursor ends up here as well.
    let now = line.value().to_string();
    if field.text == now {
        return;
    }
    field.text.clone_from(&now);
    commands.trigger(FieldEdited {
        entity,
        text: now,
        how: Edited::Typing,
    });
}

fn finish(entity: Entity, field: &mut TextField, how: Edited, commands: &mut Commands) {
    let text = (field.clean)(&field.text);
    if field.text != text {
        field.text.clone_from(&text);
    }
    if how == Edited::Left && field.before == text {
        return;
    }
    field.before.clone_from(&text);
    commands.trigger(FieldEdited { entity, text, how });
}

fn keys(
    ev: On<FocusedInput<KeyboardInput>>,
    parents: Query<&ChildOf>,
    mut fields: Query<&mut TextField>,
    mut focus: ResMut<InputFocus>,
    mut taken: ResMut<BackTaken>,
    mut commands: Commands,
) {
    if !ev.input.state.is_pressed() {
        return;
    }
    let line = ev.event_target();
    let Ok(entity) = parents.get(line).map(ChildOf::parent) else {
        return;
    };
    let Ok(mut field) = fields.get_mut(entity) else {
        return;
    };
    match ev.input.logical_key {
        Key::Enter => finish(entity, &mut field, Edited::Entered, &mut commands),
        Key::Escape => {
            // Bevy has already let go of the focus. Without it the arrow keys would start over.
            focus.set(line, FocusCause::Auto);
            if field.text != field.before {
                field.text = field.before.clone();
                taken.0 = true;
            }
        }
        _ => {}
    }
}

fn arrive(ev: On<FocusGained>, parents: Query<&ChildOf>, mut fields: Query<&mut TextField>) {
    if let Ok(parent) = parents.get(ev.event_target())
        && let Ok(mut field) = fields.get_mut(parent.parent())
        && field.before != field.text
    {
        field.before = field.text.clone();
    }
}

fn leave(
    ev: On<FocusLost>,
    parents: Query<&ChildOf>,
    mut fields: Query<&mut TextField>,
    mut commands: Commands,
) {
    if let Ok(entity) = parents.get(ev.event_target()).map(ChildOf::parent)
        && let Ok(mut field) = fields.get_mut(entity)
    {
        finish(entity, &mut field, Edited::Left, &mut commands);
    }
}

/// Shows what code wrote into [`TextField::text`], and the hint while there is nothing.
fn refresh(
    fields: Query<(&TextField, &Children), Changed<TextField>>,
    mut lines: Query<&mut EditableText, With<Line>>,
    mut hints: Query<&mut Visibility, With<EmptyHint>>,
) {
    for (field, children) in &fields {
        for child in children.iter() {
            if let Ok(mut line) = lines.get_mut(child)
                && line.value() != field.text.as_str()
            {
                line.editor_mut().set_text(&field.text);
                line.queue_edit(TextEdit::TextEnd(false));
            }
            if let Ok(mut hint) = hints.get_mut(child) {
                hint.set_if_neq(if field.text.is_empty() {
                    Visibility::Inherited
                } else {
                    Visibility::Hidden
                });
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(typed).add_systems(Update, refresh);
}
