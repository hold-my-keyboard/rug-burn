//! Pick one of a few named options with `<` and `>`: quality tier, window mode, bot skill.
//!
//! `ui::stepper(&["Rookie", "Regular", "Veteran"], 1)`. The user's change arrives as a
//! [`StepperChanged`] event on the stepper. To change it from code, set [`Stepper::index`] or
//! [`Stepper::options`]; the label follows.

use super::card::{Pointing, chevron};
use super::nav::{Focusable, UiAdjust, UiConfirm};
use super::skin::{Skin, SkinText};
use super::theme::{self, Face, color, edge, radius, size};
use bevy::prelude::*;
use bevy::ui::InteractionDisabled;
use bevy::ui_widgets::{Activate, Button, observe};

const HEIGHT: f32 = 64.0;
const ARROW: f32 = 64.0;

/// The state of a stepper. Edit it to change what is shown.
#[derive(Component, Clone, Debug)]
pub struct Stepper {
    pub options: Vec<String>,
    pub index: usize,
    /// Going past the last option comes back to the first.
    pub wrap: bool,
}

/// The user chose another option.
#[derive(EntityEvent, Clone, Copy, Debug)]
pub struct StepperChanged {
    pub entity: Entity,
    pub index: usize,
}

#[derive(Component)]
struct Arrow(i32);

#[derive(Component)]
struct Shown;

/// A stepper over `options`, showing `index`. Wide enough for the longest option.
pub fn stepper(options: &[&str], index: usize) -> impl Bundle {
    stepper_from(options.iter().map(|s| (*s).to_owned()).collect(), index)
}

/// Like [`stepper`], for options built at run time.
pub fn stepper_from(options: Vec<String>, index: usize) -> impl Bundle {
    let longest = options.iter().map(|o| o.chars().count()).max().unwrap_or(4);
    let width = (longest as f32 * 17.0 + 40.0).max(170.0);
    let first = options.get(index).cloned().unwrap_or_default();
    (
        Name::new("Stepper"),
        Focusable,
        Skin {
            fill: color::PAPER,
            lit: color::PAPER_LIT,
            depth: 6.0,
            grow: 0.0,
            tilt: 0.0,
            flat: true,
            ..Skin::PAPER
        },
        Stepper {
            options,
            index,
            wrap: false,
        },
        Node {
            height: px(HEIGHT),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            align_items: AlignItems::Stretch,
            flex_shrink: 0.0,
            ..default()
        },
        children![
            arrow(-1),
            (
                Node {
                    width: px(width),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                Pickable::IGNORE,
                children![(
                    Shown,
                    SkinText,
                    theme::text(first, Face::Display, size::BODY, color::INK)
                )],
            ),
            arrow(1),
        ],
    )
}

fn arrow(step: i32) -> impl Bundle {
    // The outer corners follow the inside of the frame.
    let inner = px(radius::MEDIUM - edge::NORMAL);
    let (side, corners) = if step < 0 {
        (
            UiRect::right(px(edge::NORMAL)),
            BorderRadius::new(inner, px(0), px(0), inner),
        )
    } else {
        (
            UiRect::left(px(edge::NORMAL)),
            BorderRadius::new(px(0), inner, inner, px(0)),
        )
    };
    (
        Arrow(step),
        Button,
        Skin {
            fill: color::PAPER_DIM,
            lit: color::YELLOW,
            pressed: color::ORANGE,
            depth: 0.0,
            grow: 0.0,
            tilt: 0.0,
            flat: true,
            ..Skin::PAPER
        },
        Node {
            width: px(ARROW),
            border: side,
            border_radius: corners,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BorderColor::all(color::INK),
        // The arrows are mouse targets only; the stepper itself is what the focus visits.
        bevy::input_focus::tab_navigation::TabIndex(-1),
        observe(press_arrow),
        children![chevron(
            if step < 0 {
                Pointing::Left
            } else {
                Pointing::Right
            },
            22.0,
            color::INK
        )],
    )
}

fn press_arrow(
    ev: On<Activate>,
    arrows: Query<(&Arrow, &ChildOf)>,
    mut steppers: Query<(&mut Stepper, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    let Ok((Arrow(step), parent)) = arrows.get(ev.entity) else {
        return;
    };
    step_by(parent.parent(), *step, &mut steppers, &mut commands);
}

fn step_by(
    entity: Entity,
    delta: i32,
    steppers: &mut Query<(&mut Stepper, Has<InteractionDisabled>)>,
    commands: &mut Commands,
) {
    let Ok((mut stepper, disabled)) = steppers.get_mut(entity) else {
        return;
    };
    let count = stepper.options.len() as i32;
    if disabled || count == 0 {
        return;
    }
    let next = stepper.index as i32 + delta;
    let next = if stepper.wrap {
        next.rem_euclid(count)
    } else {
        next.clamp(0, count - 1)
    } as usize;
    if next != stepper.index {
        stepper.index = next;
        commands.trigger(StepperChanged {
            entity,
            index: next,
        });
    }
}

fn confirm(
    ev: On<UiConfirm>,
    mut steppers: Query<(&mut Stepper, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    // Pressing a stepper goes to the next option, and round to the first after the last.
    let Ok((mut stepper, disabled)) = steppers.get_mut(ev.entity) else {
        return;
    };
    if disabled || stepper.options.is_empty() {
        return;
    }
    stepper.index = (stepper.index + 1) % stepper.options.len();
    let index = stepper.index;
    commands.trigger(StepperChanged {
        entity: ev.entity,
        index,
    });
}

fn adjust(
    ev: On<UiAdjust>,
    mut steppers: Query<(&mut Stepper, Has<InteractionDisabled>)>,
    mut commands: Commands,
) {
    step_by(ev.entity, ev.delta, &mut steppers, &mut commands);
}

/// Enter and Space on a focused stepper: the widgets of Bevy read these keys themselves, but this
/// one is ours. The arrow keys come from the navigation, as [`UiAdjust`].
fn keys(
    keys: Res<ButtonInput<KeyCode>>,
    focus: Res<bevy::input_focus::InputFocus>,
    steppers: Query<(), With<Stepper>>,
    mut commands: Commands,
) {
    if keys.any_just_pressed([KeyCode::Enter, KeyCode::Space])
        && let Some(entity) = focus.get().filter(|e| steppers.contains(*e))
    {
        commands.trigger(UiConfirm { entity });
    }
}

fn refresh(
    steppers: Query<(&Stepper, &Children), Changed<Stepper>>,
    kids: Query<&Children>,
    shown: Query<(), With<Shown>>,
    mut texts: Query<&mut Text>,
    mut arrows: Query<(&Arrow, Entity)>,
    mut commands: Commands,
) {
    for (stepper, children) in &steppers {
        let label = stepper
            .options
            .get(stepper.index)
            .cloned()
            .unwrap_or_default();
        let mut stack: Vec<Entity> = children.iter().collect();
        while let Some(entity) = stack.pop() {
            if shown.contains(entity)
                && let Ok(mut text) = texts.get_mut(entity)
                && text.0 != label
            {
                text.0 = label.clone();
            }
            if let Ok(more) = kids.get(entity) {
                stack.extend(more.iter());
            }
        }
        // An arrow that cannot go any further looks switched off.
        for (Arrow(step), arrow) in &mut arrows {
            if !children.contains(&arrow) {
                continue;
            }
            let end = if *step < 0 {
                stepper.index == 0
            } else {
                stepper.index + 1 >= stepper.options.len()
            };
            if end && !stepper.wrap {
                commands.entity(arrow).insert(InteractionDisabled);
            } else {
                commands.entity(arrow).remove::<InteractionDisabled>();
            }
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(confirm)
        .add_observer(adjust)
        .add_systems(Update, (keys, refresh).chain());
}

#[cfg(test)]
mod tests {
    use super::super::nav::{self, NavScope};
    use super::*;
    use bevy::input::keyboard::KeyboardInput;
    use bevy::input::mouse::{MouseButtonInput, MouseMotion};
    use bevy::input_focus::{InputFocus, InputFocusVisible};

    /// A screen with nothing but a stepper on it, which has the focus.
    struct Screen {
        app: App,
        stepper: Entity,
    }

    impl Screen {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins((MinimalPlugins, nav::plugin, plugin))
                .add_message::<KeyboardInput>()
                .add_message::<MouseButtonInput>()
                .add_message::<MouseMotion>()
                .init_resource::<ButtonInput<KeyCode>>()
                .init_resource::<InputFocus>()
                .init_resource::<InputFocusVisible>();
            let world = app.world_mut();
            let stepper = world
                .spawn(stepper(&["one", "two", "three", "four"], 0))
                .id();
            world.spawn(NavScope::SCREEN).add_child(stepper);
            app.update();
            assert_eq!(app.world().resource::<InputFocus>().get(), Some(stepper));
            // As after any key: the first one only shows where the focus is.
            app.insert_resource(InputFocusVisible(true));
            Self { app, stepper }
        }

        fn tap(&mut self, key: KeyCode) -> usize {
            let keys = |app: &mut App, change: fn(&mut ButtonInput<KeyCode>, KeyCode)| {
                let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
                keys.clear();
                change(&mut keys, key);
                app.update();
            };
            keys(&mut self.app, |keys, key| keys.press(key));
            keys(&mut self.app, |keys, key| keys.release(key));
            self.app.world().get::<Stepper>(self.stepper).unwrap().index
        }
    }

    #[test]
    fn one_press_is_one_step() {
        let mut screen = Screen::new();
        assert_eq!(screen.tap(KeyCode::ArrowRight), 1);
        assert_eq!(screen.tap(KeyCode::ArrowRight), 2);
        assert_eq!(screen.tap(KeyCode::ArrowLeft), 1);
        assert_eq!(screen.tap(KeyCode::ArrowLeft), 0);
        // There is no way past the ends.
        assert_eq!(screen.tap(KeyCode::ArrowLeft), 0);
    }

    #[test]
    fn enter_goes_round_the_options() {
        let mut screen = Screen::new();
        let steps = [
            KeyCode::Enter,
            KeyCode::Space,
            KeyCode::Enter,
            KeyCode::Enter,
        ];
        assert_eq!(steps.map(|key| screen.tap(key)), [1, 2, 3, 0]);
    }
}
