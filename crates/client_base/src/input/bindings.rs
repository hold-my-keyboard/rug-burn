//! Which key does what, and changing it.
//!
//! For the settings screen: `Control::ALL` is the list to show, with a [`Control::label`] and a
//! [`Control::group`] per row; [`Bindings::text`] is what stands in the keyboard and in the gamepad
//! column. [`Listening::start`] waits for the next key press and binds it, [`Rebound`] says what
//! happened and who lost the key. [`Bindings`] is a resource that can be saved as it is; the game
//! follows every change at once.

use super::Action;
use bevy::prelude::*;
use leafwing_input_manager::prelude::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Something a key can be bound to.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Reflect, Serialize, Deserialize,
)]
pub enum Control {
    Forward,
    Backward,
    Left,
    Right,
    StrafeLeft,
    StrafeRight,
    FirePrimary,
    FireSecondary,
    Boost,
    Handbrake,
    Jump,
    Special,
    Flip,
    LookBack,
    Headlights,
    Scoreboard,
    Telemetry,
    FreeCamera,
}

impl Control {
    pub const ALL: [Self; 18] = [
        Self::Forward,
        Self::Backward,
        Self::Left,
        Self::Right,
        Self::StrafeLeft,
        Self::StrafeRight,
        Self::FirePrimary,
        Self::FireSecondary,
        Self::Boost,
        Self::Handbrake,
        Self::Jump,
        Self::Special,
        Self::Flip,
        Self::LookBack,
        Self::Headlights,
        Self::Scoreboard,
        Self::Telemetry,
        Self::FreeCamera,
    ];

    /// Name for the settings screen.
    pub fn label(self) -> &'static str {
        match self {
            Self::Forward => "Accelerate",
            Self::Backward => "Brake and reverse",
            Self::Left => "Steer left",
            Self::Right => "Steer right",
            Self::StrafeLeft => "Slide or strafe left",
            Self::StrafeRight => "Slide or strafe right",
            Self::FirePrimary => "Main weapon",
            Self::FireSecondary => "Tactical item",
            Self::Boost => "Boost",
            Self::Handbrake => "Handbrake",
            Self::Jump => "Jump",
            Self::Special => "Special move",
            Self::Flip => "Back on the wheels",
            Self::LookBack => "Look back",
            Self::Headlights => "Headlights",
            Self::Scoreboard => "Scoreboard",
            Self::Telemetry => "Performance overlay",
            Self::FreeCamera => "Free camera",
        }
    }

    /// The heading this row belongs under.
    pub fn group(self) -> BindGroup {
        match self {
            Self::Forward
            | Self::Backward
            | Self::Left
            | Self::Right
            | Self::StrafeLeft
            | Self::StrafeRight
            | Self::Boost
            | Self::Handbrake
            | Self::Jump
            | Self::Flip => BindGroup::Driving,
            Self::FirePrimary | Self::FireSecondary | Self::Special => BindGroup::Fighting,
            Self::LookBack
            | Self::Headlights
            | Self::Scoreboard
            | Self::Telemetry
            | Self::FreeCamera => BindGroup::View,
        }
    }

    /// Steering with the left stick is part of the pad and cannot be changed.
    pub fn is_fixed(self, device: Device) -> bool {
        device == Device::Pad && matches!(self, Self::Left | Self::Right)
    }

    /// The action of the input map that this control presses, for plain buttons.
    fn button(self) -> Option<Action> {
        Some(match self {
            Self::FirePrimary => Action::FirePrimary,
            Self::FireSecondary => Action::FireSecondary,
            Self::Boost => Action::Boost,
            Self::Handbrake => Action::Handbrake,
            Self::Jump => Action::Jump,
            Self::Special => Action::Special,
            Self::Flip => Action::Flip,
            Self::LookBack => Action::LookBack,
            Self::Headlights => Action::Headlights,
            Self::Scoreboard => Action::Scoreboard,
            Self::Telemetry => Action::Telemetry,
            Self::FreeCamera => Action::FreeCamera,
            Self::Forward
            | Self::Backward
            | Self::Left
            | Self::Right
            | Self::StrafeLeft
            | Self::StrafeRight => return None,
        })
    }
}

/// Headings of the list of controls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect)]
pub enum BindGroup {
    Driving,
    Fighting,
    View,
}

impl BindGroup {
    pub const ALL: [Self; 3] = [Self::Driving, Self::Fighting, Self::View];

    pub fn label(self) -> &'static str {
        match self {
            Self::Driving => "Driving",
            Self::Fighting => "Fighting",
            Self::View => "View",
        }
    }
}

/// The two columns of the settings screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect)]
pub enum Device {
    /// Keyboard and mouse buttons.
    #[default]
    Desk,
    Pad,
}

/// One physical thing to press.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
pub enum Press {
    Key(KeyCode),
    Mouse(MouseButton),
    WheelUp,
    WheelDown,
    Pad(GamepadButton),
}

impl Press {
    pub fn device(self) -> Device {
        match self {
            Self::Pad(_) => Device::Pad,
            _ => Device::Desk,
        }
    }

    /// What is printed on it.
    pub fn label(self) -> String {
        match self {
            Self::Key(code) => key_label(code),
            Self::Mouse(button) => match button {
                MouseButton::Left => "Left mouse".into(),
                MouseButton::Right => "Right mouse".into(),
                MouseButton::Middle => "Middle mouse".into(),
                MouseButton::Back => "Mouse back".into(),
                MouseButton::Forward => "Mouse forward".into(),
                MouseButton::Other(n) => format!("Mouse {n}"),
            },
            Self::WheelUp => "Wheel up".into(),
            Self::WheelDown => "Wheel down".into(),
            Self::Pad(button) => pad_label(button),
        }
    }

    fn boxed(self) -> Box<dyn Buttonlike> {
        match self {
            Self::Key(code) => Box::new(code),
            Self::Mouse(button) => Box::new(button),
            Self::WheelUp => Box::new(MouseScrollDirection::UP),
            Self::WheelDown => Box::new(MouseScrollDirection::DOWN),
            Self::Pad(button) => Box::new(button),
        }
    }
}

fn key_label(code: KeyCode) -> String {
    let name = format!("{code:?}");
    let plain = match name.as_str() {
        "Space" => "Space",
        "Enter" => "Enter",
        "Escape" => "Esc",
        "Backquote" => "`",
        "Minus" => "-",
        "Equal" => "=",
        "BracketLeft" => "[",
        "BracketRight" => "]",
        "Backslash" => "\\",
        "Semicolon" => ";",
        "Quote" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Slash" => "/",
        "ShiftLeft" => "Left Shift",
        "ShiftRight" => "Right Shift",
        "ControlLeft" => "Left Ctrl",
        "ControlRight" => "Right Ctrl",
        "AltLeft" => "Left Alt",
        "AltRight" => "Right Alt",
        "ArrowUp" => "Up",
        "ArrowDown" => "Down",
        "ArrowLeft" => "Left",
        "ArrowRight" => "Right",
        "CapsLock" => "Caps Lock",
        "PageUp" => "Page Up",
        "PageDown" => "Page Down",
        _ => "",
    };
    if !plain.is_empty() {
        return plain.to_owned();
    }
    if let Some(letter) = name.strip_prefix("Key") {
        return letter.to_owned();
    }
    if let Some(digit) = name.strip_prefix("Digit") {
        return digit.to_owned();
    }
    if let Some(pad) = name.strip_prefix("Numpad") {
        return format!("Num {pad}");
    }
    name
}

fn pad_label(button: GamepadButton) -> String {
    match button {
        GamepadButton::South => "A".into(),
        GamepadButton::East => "B".into(),
        GamepadButton::West => "X".into(),
        GamepadButton::North => "Y".into(),
        GamepadButton::LeftTrigger => "LB".into(),
        GamepadButton::RightTrigger => "RB".into(),
        GamepadButton::LeftTrigger2 => "LT".into(),
        GamepadButton::RightTrigger2 => "RT".into(),
        GamepadButton::Select => "View".into(),
        GamepadButton::Start => "Menu".into(),
        GamepadButton::Mode => "Guide".into(),
        GamepadButton::LeftThumb => "Left stick click".into(),
        GamepadButton::RightThumb => "Right stick click".into(),
        GamepadButton::DPadUp => "D-pad up".into(),
        GamepadButton::DPadDown => "D-pad down".into(),
        GamepadButton::DPadLeft => "D-pad left".into(),
        GamepadButton::DPadRight => "D-pad right".into(),
        other => format!("{other:?}"),
    }
}

/// The keys of every control. Change it at any time; the game follows and saves it.
#[derive(Resource, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct Bindings {
    keys: BTreeMap<Control, Vec<Press>>,
}

impl Default for Bindings {
    fn default() -> Self {
        use Control as C;
        use GamepadButton as P;
        let key = |code| Press::Key(code);
        let pad = |button| Press::Pad(button);
        let keys = [
            (
                C::Forward,
                vec![
                    key(KeyCode::KeyW),
                    key(KeyCode::ArrowUp),
                    pad(P::RightTrigger2),
                ],
            ),
            (
                C::Backward,
                vec![
                    key(KeyCode::KeyS),
                    key(KeyCode::ArrowDown),
                    pad(P::LeftTrigger2),
                ],
            ),
            (C::Left, vec![key(KeyCode::KeyA), key(KeyCode::ArrowLeft)]),
            (C::Right, vec![key(KeyCode::KeyD), key(KeyCode::ArrowRight)]),
            (C::StrafeLeft, vec![key(KeyCode::KeyQ), pad(P::DPadLeft)]),
            (C::StrafeRight, vec![key(KeyCode::KeyE), pad(P::DPadRight)]),
            (
                C::FirePrimary,
                vec![Press::Mouse(MouseButton::Left), pad(P::RightTrigger)],
            ),
            (
                C::FireSecondary,
                vec![Press::Mouse(MouseButton::Right), pad(P::LeftTrigger)],
            ),
            // Left stick click as well, so that boosting does not take the thumb off the aim.
            (
                C::Boost,
                vec![key(KeyCode::ShiftLeft), pad(P::East), pad(P::LeftThumb)],
            ),
            (C::Handbrake, vec![key(KeyCode::ControlLeft), pad(P::West)]),
            (C::Jump, vec![key(KeyCode::Space), pad(P::South)]),
            (C::Special, vec![key(KeyCode::KeyF), pad(P::North)]),
            (C::Flip, vec![key(KeyCode::KeyR), pad(P::DPadUp)]),
            (C::LookBack, vec![key(KeyCode::KeyC), pad(P::RightThumb)]),
            (C::Headlights, vec![key(KeyCode::KeyH), pad(P::DPadDown)]),
            (C::Scoreboard, vec![key(KeyCode::Tab), pad(P::Select)]),
            (C::Telemetry, vec![key(KeyCode::F3)]),
            (C::FreeCamera, vec![key(KeyCode::F8)]),
        ];
        Self {
            keys: keys.into_iter().collect(),
        }
    }
}

impl Bindings {
    /// Everything that presses a control.
    pub fn of(&self, control: Control) -> &[Press] {
        self.keys.get(&control).map_or(&[], Vec::as_slice)
    }

    /// The keys of a control on one device, in order.
    pub fn on(&self, control: Control, device: Device) -> impl Iterator<Item = Press> + '_ {
        self.of(control)
            .iter()
            .copied()
            .filter(move |p| p.device() == device)
    }

    /// The first key of a control as text, for hints like "Hold R". `None` when it has none.
    pub fn hint(&self, control: Control, device: Device) -> Option<String> {
        if control.is_fixed(device) {
            return Some("Left stick".into());
        }
        self.on(control, device).next().map(Press::label)
    }

    /// All keys of a control on one device as text, "W / Up". `None` when it has none.
    pub fn text(&self, control: Control, device: Device) -> Option<String> {
        if control.is_fixed(device) {
            return self.hint(control, device);
        }
        let keys: Vec<String> = self.on(control, device).map(Press::label).collect();
        (!keys.is_empty()).then(|| keys.join(" / "))
    }

    /// Who uses this key now.
    pub fn owner(&self, press: Press) -> Option<Control> {
        self.keys
            .iter()
            .find(|(_, keys)| keys.contains(&press))
            .map(|(control, _)| *control)
    }

    /// Makes `press` the only key of a control on its device. A key does one thing: whoever had it
    /// before loses it, and is returned.
    pub fn bind(&mut self, control: Control, press: Press) -> Option<Control> {
        let taken = self.owner(press).filter(|owner| *owner != control);
        if let Some(keys) = taken.and_then(|owner| self.keys.get_mut(&owner)) {
            keys.retain(|p| *p != press);
        }
        self.clear(control, press.device());
        self.keys.entry(control).or_default().push(press);
        taken
    }

    /// Takes all keys of one device from a control.
    pub fn clear(&mut self, control: Control, device: Device) {
        if let Some(keys) = self.keys.get_mut(&control) {
            keys.retain(|p| p.device() != device);
        }
    }

    /// Back to how the game came out of the box.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Controls that an older settings file does not know get their usual keys, unless somebody
    /// else uses them.
    pub fn repaired(mut self) -> Self {
        let usual = Self::default();
        // Until version 0.2 there was no jump, and its keys did something else. Whoever never changed
        // those gets the new ones for all three.
        if !self.keys.contains_key(&Control::Jump) {
            for (control, was) in [
                (
                    Control::Boost,
                    vec![
                        Press::Key(KeyCode::ShiftLeft),
                        Press::Pad(GamepadButton::South),
                        Press::Pad(GamepadButton::LeftThumb),
                    ],
                ),
                (
                    Control::Handbrake,
                    vec![Press::Key(KeyCode::Space), Press::Pad(GamepadButton::West)],
                ),
            ] {
                if self.of(control) == was {
                    self.keys.remove(&control);
                }
            }
        }
        for (control, keys) in usual.keys {
            if self.keys.contains_key(&control) {
                continue;
            }
            let free = keys
                .into_iter()
                .filter(|p| self.owner(*p).is_none())
                .collect();
            self.keys.insert(control, free);
        }
        self
    }

    /// The map that the input library works with.
    pub(super) fn input_map(&self) -> InputMap<Action> {
        let mut map = InputMap::default();
        map.insert_dual_axis(Action::Look, MouseMove::default())
            .insert_dual_axis(Action::LookStick, GamepadStick::RIGHT)
            .insert_dual_axis(Action::DriveStick, GamepadStick::LEFT)
            .insert(Action::Pause, KeyCode::Escape)
            .insert(Action::Pause, GamepadButton::Start);
        for control in Control::ALL {
            let Some(action) = control.button() else {
                continue;
            };
            for press in self.of(control) {
                map.insert_boxed(action, press.boxed());
            }
        }
        for (action, negative, positive) in [
            (Action::Steer, Control::Left, Control::Right),
            (Action::Throttle, Control::Backward, Control::Forward),
            (Action::Strafe, Control::StrafeLeft, Control::StrafeRight),
        ] {
            for (control, sign) in [(negative, -1.0), (positive, 1.0)] {
                for press in self.of(control) {
                    // One half of the axis per key, so both ends can have any number of them.
                    let nothing = Box::new(KeyCode::Unidentified(
                        bevy::input::keyboard::NativeKeyCode::Unidentified,
                    ));
                    let (negative, positive): (Box<dyn Buttonlike>, Box<dyn Buttonlike>) =
                        if sign < 0.0 {
                            (press.boxed(), nothing)
                        } else {
                            (nothing, press.boxed())
                        };
                    map.insert_axis(
                        action,
                        VirtualAxis {
                            negative,
                            positive,
                            processors: Vec::new(),
                        },
                    );
                }
            }
        }
        map
    }
}

/// Waits for the next key press to bind it to a control.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Listening {
    row: Option<(Control, Device)>,
    /// All keys have been up since listening began, so the press that started it does not count.
    armed: bool,
}

impl Listening {
    /// The next key, button or wheel click on this device is bound to the control. Escape cancels.
    pub fn start(&mut self, control: Control, device: Device) {
        if !control.is_fixed(device) {
            *self = Self {
                row: Some((control, device)),
                armed: false,
            };
        }
    }

    pub fn cancel(&mut self) {
        *self = Self::default();
    }

    /// The row that waits for a key. While there is one, menus should ignore keys and buttons.
    pub fn row(&self) -> Option<(Control, Device)> {
        self.row
    }
}

/// A key was bound (or the wait for one was cancelled, then `press` is empty).
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Rebound {
    pub control: Control,
    pub press: Option<Press>,
    /// Who had this key before and now has one less.
    pub taken_from: Option<Control>,
}

pub(super) fn listen(
    mut listening: ResMut<Listening>,
    mut bindings: ResMut<Bindings>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    wheel: Res<bevy::input::mouse::AccumulatedMouseScroll>,
    pads: Query<&Gamepad>,
    mut done: MessageWriter<Rebound>,
) {
    let Some((control, device)) = listening.row else {
        return;
    };
    let pad_down = pads.iter().any(|p| p.get_pressed().next().is_some());
    if !listening.armed {
        let idle = keys.get_pressed().len() == 0 && mouse.get_pressed().len() == 0 && !pad_down;
        if idle {
            listening.armed = true;
        }
        return;
    }
    if keys.just_pressed(KeyCode::Escape)
        || pads.iter().any(|p| p.just_pressed(GamepadButton::Start))
    {
        listening.cancel();
        done.write(Rebound {
            control,
            press: None,
            taken_from: None,
        });
        return;
    }
    let press = match device {
        Device::Desk => keys
            .get_just_pressed()
            .next()
            .map(|k| Press::Key(*k))
            .or_else(|| mouse.get_just_pressed().next().map(|m| Press::Mouse(*m)))
            .or_else(|| match wheel.delta.y {
                y if y > 0.0 => Some(Press::WheelUp),
                y if y < 0.0 => Some(Press::WheelDown),
                _ => None,
            }),
        Device::Pad => pads
            .iter()
            .find_map(|p| p.get_just_pressed().next().copied())
            .map(Press::Pad),
    };
    if let Some(press) = press {
        listening.cancel();
        let taken_from = bindings.bind(control, press);
        done.write(Rebound {
            control,
            press: Some(press),
            taken_from,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn every_control_has_a_key_and_no_key_does_two_things() {
        let bindings = Bindings::default();
        let mut seen = HashSet::new();
        for control in Control::ALL {
            assert!(!bindings.of(control).is_empty(), "{control:?}");
            assert!(bindings.hint(control, Device::Desk).is_some());
            assert!(BindGroup::ALL.contains(&control.group()));
            for press in bindings.of(control) {
                assert!(seen.insert(*press), "{press:?} is bound twice");
                assert!(!press.label().is_empty() && press.label().len() < 20);
            }
        }
        assert!(!seen.contains(&Press::Key(KeyCode::Escape)));
        assert!(!seen.contains(&Press::Pad(GamepadButton::Start)));
    }

    #[test]
    fn binding_moves_a_key_and_says_who_lost_it() {
        let mut bindings = Bindings::default();
        let space = Press::Key(KeyCode::Space);
        assert_eq!(bindings.bind(Control::Boost, space), Some(Control::Jump));
        assert_eq!(bindings.owner(space), Some(Control::Boost));
        assert_eq!(bindings.on(Control::Jump, Device::Desk).count(), 0);
        // The pad keeps its own button.
        assert!(bindings.on(Control::Boost, Device::Pad).count() > 0);
        assert_eq!(bindings.on(Control::Boost, Device::Desk).count(), 1);
        assert_eq!(
            bindings.bind(Control::Boost, space),
            None,
            "again changes nothing"
        );
        bindings.reset();
        assert_eq!(bindings, Bindings::default());
    }

    #[test]
    fn saved_bindings_come_back_and_old_files_are_completed() {
        let mut bindings = Bindings::default();
        bindings.bind(Control::Special, Press::Mouse(MouseButton::Other(8)));
        bindings.bind(Control::Flip, Press::WheelDown);
        let text = ron::to_string(&bindings).unwrap();
        assert_eq!(ron::from_str::<Bindings>(&text).unwrap(), bindings);

        // A file from before the headlight switch, in which H already means something else.
        let mut old = bindings.clone();
        old.keys.remove(&Control::Headlights);
        old.bind(Control::Boost, Press::Key(KeyCode::KeyH));
        let repaired = old.repaired();
        assert_eq!(
            repaired.owner(Press::Key(KeyCode::KeyH)),
            Some(Control::Boost)
        );
        assert_eq!(
            repaired.of(Control::Headlights),
            [Press::Pad(GamepadButton::DPadDown)]
        );
    }

    #[test]
    fn keys_from_before_the_jump_make_room_for_it() {
        let key = |code| Press::Key(code);
        let pad = |button| Press::Pad(button);
        let mut old = Bindings::default();
        old.keys.remove(&Control::Jump);
        let boost = vec![
            key(KeyCode::ShiftLeft),
            pad(GamepadButton::South),
            pad(GamepadButton::LeftThumb),
        ];
        let brake = vec![key(KeyCode::Space), pad(GamepadButton::West)];
        old.keys.insert(Control::Boost, boost);
        old.keys.insert(Control::Handbrake, brake);
        assert_eq!(old.clone().repaired(), Bindings::default());
        // Keys that somebody chose stay as they are.
        old.keys
            .insert(Control::Handbrake, vec![key(KeyCode::Space)]);
        let repaired = old.repaired();
        assert_eq!(
            repaired.owner(key(KeyCode::Space)),
            Some(Control::Handbrake)
        );
        assert_eq!(repaired.of(Control::Jump), [pad(GamepadButton::South)]);
    }

    #[test]
    fn the_input_map_has_every_control() {
        let map = Bindings::default().input_map();
        for control in Control::ALL {
            if let Some(action) = control.button() {
                assert!(map.get_buttonlike(&action).is_some_and(|b| !b.is_empty()));
            }
        }
        assert!(
            map.get_axislike(&Action::Throttle)
                .is_some_and(|a| a.len() >= 6)
        );
        assert!(
            map.get_axislike(&Action::Steer)
                .is_some_and(|a| a.len() == 4)
        );
    }

    #[test]
    fn listening_binds_the_next_key_but_not_the_one_that_started_it() {
        let mut app = App::new();
        app.init_resource::<Bindings>()
            .init_resource::<Listening>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<ButtonInput<MouseButton>>()
            .init_resource::<bevy::input::mouse::AccumulatedMouseScroll>()
            .add_message::<Rebound>()
            .add_systems(Update, listen);
        let frame = |app: &mut App, press: Option<KeyCode>, release: Option<KeyCode>| {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.clear();
            if let Some(key) = press {
                keys.press(key);
            }
            if let Some(key) = release {
                keys.release(key);
            }
            app.update();
            let mut done = app.world_mut().resource_mut::<Messages<Rebound>>();
            done.drain().last()
        };
        let start = |app: &mut App| {
            app.world_mut()
                .resource_mut::<Listening>()
                .start(Control::Boost, Device::Desk);
        };
        // Enter on the row starts it and is still down.
        frame(&mut app, Some(KeyCode::Enter), None);
        start(&mut app);
        assert_eq!(frame(&mut app, None, None), None);
        assert_eq!(frame(&mut app, None, Some(KeyCode::Enter)), None);
        let done = frame(&mut app, Some(KeyCode::Space), None).unwrap();
        assert_eq!(done.press, Some(Press::Key(KeyCode::Space)));
        assert_eq!(done.taken_from, Some(Control::Jump));
        assert_eq!(app.world().resource::<Listening>().row(), None);
        frame(&mut app, None, Some(KeyCode::Space));
        // Escape changes nothing.
        start(&mut app);
        frame(&mut app, None, None);
        let done = frame(&mut app, Some(KeyCode::Escape), None).unwrap();
        assert_eq!(done.press, None);
        let bindings = app.world().resource::<Bindings>();
        assert_eq!(
            bindings.text(Control::Boost, Device::Desk).as_deref(),
            Some("Space")
        );
    }

    #[test]
    fn labels_read_like_the_key_caps() {
        for (press, label) in [
            (Press::Key(KeyCode::KeyW), "W"),
            (Press::Key(KeyCode::Digit4), "4"),
            (Press::Key(KeyCode::ShiftLeft), "Left Shift"),
            (Press::Key(KeyCode::NumpadAdd), "Num Add"),
            (Press::Key(KeyCode::F8), "F8"),
            (Press::Mouse(MouseButton::Right), "Right mouse"),
            (Press::Pad(GamepadButton::RightTrigger2), "RT"),
        ] {
            assert_eq!(press.label(), label);
        }
    }
}
