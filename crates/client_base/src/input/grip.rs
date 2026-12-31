//! Who has the keys and the mouse: the car or a menu.
//!
//! While driving, the pointer is hidden and held in the window. As soon as a menu opens, the match
//! pauses or another window gets the focus, the pointer is free and the car gets nothing, as if
//! every key had been let go. A button that is still down when the car gets the input back (the
//! click on "Continue", or the one that brought the window to the front) does nothing until it has
//! been released once.

use super::{Action, Controls};
use crate::cli::Args;
use crate::state::{MatchView, PauseState};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow, WindowFocused};
use leafwing_input_manager::prelude::*;

/// Seconds between two attempts to catch the pointer. The desktop may refuse, for example while the
/// window is still being opened.
const TRY_AGAIN: f32 = 0.25;

/// Buttons that also press things in menus. Steering and driving keys count again at once.
const MENU_BUTTONS: [Action; 8] = [
    Action::FirePrimary,
    Action::FireSecondary,
    Action::Boost,
    Action::Handbrake,
    Action::Jump,
    Action::Special,
    Action::Flip,
    Action::LookBack,
];

/// Whether the player's hands are on the car.
#[derive(Resource, Clone, Debug, Default, Reflect)]
#[reflect(Resource)]
pub struct Grip {
    held: bool,
    /// Buttons that have been down since before the car got the input.
    #[reflect(ignore)]
    stale: Vec<Action>,
}

impl Grip {
    /// Keys, mouse and sticks drive the car. Otherwise a menu or another program has them.
    pub fn is_held(&self) -> bool {
        self.held
    }

    /// Whether a button is down and meant for the car.
    pub fn pressed(&self, actions: &ActionState<Action>, action: Action) -> bool {
        self.held && !self.stale.contains(&action) && actions.pressed(&action)
    }

    /// Whether a button went down this frame and is meant for the car.
    pub fn just_pressed(&self, actions: &ActionState<Action>, action: Action) -> bool {
        self.held && !self.stale.contains(&action) && actions.just_pressed(&action)
    }

    fn update(&mut self, held: bool, down: impl Fn(Action) -> bool) {
        if held && !self.held {
            self.stale = MENU_BUTTONS.into_iter().filter(|a| down(*a)).collect();
        }
        self.stale.retain(|a| down(*a));
        self.held = held;
    }

    #[cfg(test)]
    pub(super) fn hold_for_test(&mut self) {
        self.held = true;
    }
}

/// The layers of the interface, bottom to top.
#[derive(Resource, Default)]
pub struct Scopes {
    pub stack: Vec<Entity>,
    /// Where the focus was in a layer when another one opened over it.
    pub remembered: HashMap<Entity, Entity>,
}

impl Scopes {
    /// The layer that gets the input.
    pub fn top(&self) -> Option<Entity> {
        self.stack.last().copied()
    }
}

/// The desktop does not tell us about buttons that are released while another window has the focus.
/// Bevy lets go of the keys by itself, but not of the mouse.
pub(super) fn let_go(
    mut focus: MessageReader<WindowFocused>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
) {
    if focus.read().any(|change| !change.focused) {
        mouse.release_all();
    }
}

pub(super) fn update(
    args: Res<Args>,
    view: Option<Res<State<MatchView>>>,
    pause: Option<Res<State<PauseState>>>,
    layers: Option<Res<Scopes>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    controls: Query<&ActionState<Action>, With<Controls>>,
    mut grip: ResMut<Grip>,
) {
    let driving = view.is_some_and(|v| *v.get() == MatchView::Driving);
    let running = pause.is_none_or(|p| *p.get() == PauseState::Running);
    let menu = layers.is_some_and(|l| l.top().is_some());
    // Without a window there is nobody who could look elsewhere.
    let focused = windows.single().map_or(args.offscreen, |w| w.focused);
    let held = driving && running && focused && !menu;
    let actions = controls.single().ok();
    grip.update(held, |a| actions.is_some_and(|s| s.pressed(&a)));
}

/// Hides and holds the pointer while driving, and gives it back for everything else.
pub(super) fn hold_pointer(
    time: Res<Time<Real>>,
    grip: Res<Grip>,
    mut wait: Local<f32>,
    mut cursors: Query<&mut CursorOptions, With<PrimaryWindow>>,
) {
    let Ok(mut cursor) = cursors.single_mut() else {
        return;
    };
    *wait = (*wait - time.delta_secs()).max(0.0);
    let free = CursorGrabMode::None;
    if !grip.held {
        // Only what we took: a menu may have its own idea about the pointer.
        if cursor.grab_mode != free {
            cursor.grab_mode = free;
            cursor.visible = true;
        }
        *wait = 0.0;
    } else if cursor.grab_mode == free && *wait <= 0.0 {
        cursor.grab_mode = CursorGrabMode::Locked;
        cursor.visible = false;
        *wait = TRY_AGAIN;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_in_the_menu_does_not_fire_the_gun() {
        let mut grip = Grip::default();
        let mut actions = ActionState::<Action>::default();
        actions.press(&Action::FirePrimary);
        actions.press(&Action::Headlights);
        grip.update(false, |a| actions.pressed(&a));
        assert!(!grip.pressed(&actions, Action::FirePrimary));
        // The menu closes while the button is still down.
        grip.update(true, |a| actions.pressed(&a));
        assert!(grip.is_held() && !grip.pressed(&actions, Action::FirePrimary));
        assert!(grip.pressed(&actions, Action::Headlights));
        // Released and pressed again: now it is meant for the gun.
        actions.release(&Action::FirePrimary);
        grip.update(true, |a| actions.pressed(&a));
        actions.press(&Action::FirePrimary);
        grip.update(true, |a| actions.pressed(&a));
        assert!(grip.pressed(&actions, Action::FirePrimary));
        // Alt-tab with the trigger down.
        grip.update(false, |a| actions.pressed(&a));
        assert!(!grip.pressed(&actions, Action::FirePrimary));
    }

    #[test]
    fn losing_the_focus_releases_the_mouse() {
        let mut app = App::new();
        app.add_message::<WindowFocused>()
            .init_resource::<ButtonInput<MouseButton>>()
            .add_systems(Update, let_go);
        app.world_mut()
            .resource_mut::<ButtonInput<MouseButton>>()
            .press(MouseButton::Left);
        app.update();
        let down = |app: &App| {
            app.world()
                .resource::<ButtonInput<MouseButton>>()
                .pressed(MouseButton::Left)
        };
        assert!(down(&app));
        app.world_mut().write_message(WindowFocused {
            window: Entity::PLACEHOLDER,
            focused: false,
        });
        app.update();
        assert!(!down(&app));
    }
}
