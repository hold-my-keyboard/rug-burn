//! Which gamepad counts: the one that was touched last.
//!
//! Some keyboards report themselves as gamepads, with axes that never move or rest at one end. A pad
//! therefore only counts once somebody has pressed a button on it or moved a stick, and until then
//! none does.

use super::{Action, Controls};
use bevy::prelude::*;
use leafwing_input_manager::prelude::*;

/// A stick or a trigger has to move this far from where it was first seen to count as touched.
const NUDGE: f32 = 0.35;
/// Vendor id of a keyboard maker whose keyboards pretend to be gamepads.
const KEYBOARD_VENDOR: u16 = 0x3434;

/// The gamepad of the player.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Resource)]
pub struct ActivePad {
    /// The one that was touched last.
    pub pad: Option<Entity>,
    /// It was touched after mouse and keyboard, so it is in the player's hands and not on the desk.
    pub held: bool,
}

impl ActivePad {
    /// The gamepad that the player is holding.
    pub fn in_use(&self) -> Option<Entity> {
        self.pad.filter(|_| self.held)
    }
}

/// Where the sticks and triggers of a pad rested when it was first seen.
#[derive(Component, Clone, Copy, Debug)]
pub(super) struct AtRest([Vec2; 3]);

/// Everything on a pad that moves gradually: both sticks, and the triggers as a pair.
fn levers(pad: &Gamepad) -> [Vec2; 3] {
    let trigger = |button: GamepadButton| pad.get(button).unwrap_or(0.0);
    let triggers = Vec2::new(
        trigger(GamepadButton::LeftTrigger2),
        trigger(GamepadButton::RightTrigger2),
    );
    [pad.left_stick(), pad.right_stick(), triggers]
}

fn is_keyboard(pad: &Gamepad, name: Option<&Name>) -> bool {
    pad.vendor_id() == Some(KEYBOARD_VENDOR)
        || name.is_some_and(|n| {
            let name = n.to_lowercase();
            name.contains("keyboard") || name.contains("keychron")
        })
}

pub(super) fn find_active(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pads: Query<(Entity, &Gamepad, Option<&Name>, Option<&mut AtRest>)>,
    mut active: ResMut<ActivePad>,
    mut maps: Query<&mut InputMap<Action>, With<Controls>>,
) {
    let mut now = *active;
    now.pad = now.pad.filter(|pad| pads.contains(*pad));
    if keys.get_just_pressed().len() > 0 || mouse.get_just_pressed().len() > 0 {
        now.held = false;
    }
    for (entity, pad, name, rest) in &mut pads {
        if is_keyboard(pad, name) {
            continue;
        }
        let levers = levers(pad);
        let Some(mut rest) = rest else {
            commands.entity(entity).insert(AtRest(levers));
            continue;
        };
        let moved = levers
            .iter()
            .zip(rest.0)
            .any(|(now, rest)| now.distance(rest) > NUDGE);
        if moved || pad.get_just_pressed().next().is_some() {
            now = ActivePad {
                pad: Some(entity),
                held: true,
            };
        }
        // A stick that was off its centre when the pad was plugged in settles later.
        for (rest, now) in rest.0.iter_mut().zip(levers) {
            if now.length() < rest.length() {
                *rest = now;
            }
        }
    }
    active.set_if_neq(now);
    // Without this the input library would listen to the first pad that is plugged in.
    let listen = now.pad.unwrap_or(Entity::PLACEHOLDER);
    for mut map in &mut maps {
        if map.gamepad() != Some(listen) {
            map.set_gamepad(listen);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;
    use bevy::input::gamepad::GamepadInput;

    fn world_with(pads: usize) -> (World, Vec<Entity>) {
        let mut world = World::new();
        world.init_resource::<ActivePad>();
        world.init_resource::<ButtonInput<KeyCode>>();
        world.init_resource::<ButtonInput<MouseButton>>();
        world.spawn((Controls, InputMap::<Action>::default()));
        let pads = (0..pads)
            .map(|_| world.spawn(Gamepad::default()).id())
            .collect();
        (world, pads)
    }

    fn tick(world: &mut World) -> Option<Entity> {
        world.run_system_once(find_active).unwrap();
        world.resource::<ActivePad>().pad
    }

    fn push(world: &mut World, pad: Entity, axis: impl Into<GamepadInput>, value: f32) {
        world
            .get_mut::<Gamepad>(pad)
            .unwrap()
            .analog_mut()
            .set(axis, value);
    }

    #[test]
    fn a_gently_pulled_trigger_is_a_touch() {
        let (mut world, pads) = world_with(1);
        assert_eq!(tick(&mut world), None);
        push(&mut world, pads[0], GamepadButton::RightTrigger2, 0.2);
        assert_eq!(tick(&mut world), None);
        push(&mut world, pads[0], GamepadButton::RightTrigger2, 0.45);
        assert_eq!(tick(&mut world), Some(pads[0]));
    }

    #[test]
    fn a_pad_counts_once_it_is_touched() {
        let (mut world, pads) = world_with(2);
        // The first one is stuck at one end, as fake pads are.
        push(&mut world, pads[0], GamepadAxis::LeftStickX, -1.0);
        assert_eq!(tick(&mut world), None);
        assert_eq!(tick(&mut world), None);
        push(&mut world, pads[1], GamepadAxis::RightStickY, 0.7);
        assert_eq!(tick(&mut world), Some(pads[1]));
        let mut maps = world.query::<&InputMap<Action>>();
        assert_eq!(maps.single(&world).unwrap().gamepad(), Some(pads[1]));
        // A key press puts the pad on the desk, but it still works.
        push(&mut world, pads[1], GamepadAxis::RightStickY, 0.0);
        world
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(KeyCode::KeyW);
        assert_eq!(tick(&mut world), Some(pads[1]));
        assert_eq!(world.resource::<ActivePad>().in_use(), None);
        // Unplugged: nobody is left.
        world.despawn(pads[1]);
        assert_eq!(tick(&mut world), None);
        let mut maps = world.query::<&InputMap<Action>>();
        assert_eq!(
            maps.single(&world).unwrap().gamepad(),
            Some(Entity::PLACEHOLDER)
        );
    }

    #[test]
    fn a_keyboard_in_disguise_never_counts() {
        let (mut world, pads) = world_with(1);
        world
            .entity_mut(pads[0])
            .insert(Name::new("Keychron V1 Max"));
        tick(&mut world);
        push(&mut world, pads[0], GamepadAxis::LeftStickX, 1.0);
        assert_eq!(tick(&mut world), None);
    }
}
