//! The car of the player stays readable in the dark corners of the room, see [`KeepReadable`].

use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::KeepReadable;

/// The body's box, made larger by this for wheels, weapons and whatever sticks out.
const ROOM_FOR_GEAR: Vec3 = Vec3::new(1.35, 1.6, 1.25);

pub(super) fn light_own(
    mut commands: Commands,
    own: Query<(Entity, &Vehicle), (With<LocalVehicle>, Without<KeepReadable>)>,
    others: Query<Entity, (With<KeepReadable>, Without<LocalVehicle>)>,
) {
    for (entity, vehicle) in &own {
        commands.entity(entity).insert(KeepReadable {
            size: vehicle.spec().size * ROOM_FOR_GEAR,
        });
    }
    // Whoever is no longer driven by this player is as dark as everybody else.
    for entity in &others {
        commands.entity(entity).remove::<KeepReadable>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_own_car_is_lit_and_only_while_it_is_the_own_car() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .add_systems(Update, light_own);
        let car = |app: &mut App, shell| {
            let vehicle = Vehicle {
                slot: default(),
                shell,
            };
            app.world_mut().spawn(vehicle).id()
        };
        let own = car(&mut app, Shell::Zipline);
        let other = car(&mut app, Shell::Brickhouse);
        app.world_mut().entity_mut(own).insert(LocalVehicle);
        app.update();
        let lit = app.world().get::<KeepReadable>(own).unwrap();
        assert!(lit.size.cmpgt(Shell::Zipline.spec().size).all());
        assert!(app.world().get::<KeepReadable>(other).is_none());

        app.world_mut().entity_mut(own).remove::<LocalVehicle>();
        app.world_mut().entity_mut(other).insert(LocalVehicle);
        app.update();
        assert!(app.world().get::<KeepReadable>(own).is_none());
        assert!(app.world().get::<KeepReadable>(other).is_some());
    }
}
