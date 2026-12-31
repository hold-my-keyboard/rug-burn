//! What stands in the room, written as Bevy scenes (`bsn!`): one function for each kind of thing.
//! Where and how many of them there are is data, see [`crate::level`].
//!
//! The dedicated server spawns the same scenes as the game. The lamps are scenes too, but they are only
//! there with the looks: [`crate::light`].

use crate::ArenaEntity;
use crate::level::VolumeDef;
use crate::movers::Mover;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::arena::{PropHome, PropId, PropKind};
use core_sim::layers::{prop_layers, world_layers};
use core_sim::pickups::Pickup;
use core_sim::surface::GroundSurface;

/// Floor, walls, furniture: nobody gets through, and nothing moves it.
pub fn solid(shape: Collider, at: Transform, ground: GroundSurface) -> impl Scene {
    bsn! {
        Name("Solid")
        ArenaEntity
        RigidBody::Static
        shape
        at
        ground
        world_layers()
    }
}

/// A box that acts on the cars in it: the wind of the fan, a booster, thick air between jackets.
pub fn hazard(def: VolumeDef) -> impl Scene {
    let VolumeDef {
        name,
        transform,
        volume,
    } = def;
    let placed = GlobalTransform::from(transform);
    bsn! {
        Name(name)
        ArenaEntity
        volume
        transform
        placed
    }
}

/// A pad on which something to pick up appears again and again.
pub fn pickup_pad(pickup: Pickup, position: Vec3) -> impl Scene {
    let at = Transform::from_translation(position);
    let placed = GlobalTransform::from(at);
    bsn! {
        Name("Pickup pad")
        ArenaEntity
        pickup
        at
        placed
    }
}

/// Something that turns by itself, as the arena clock tells it: the head of the fan, its blades.
pub fn mover(name: &'static str, mover: Mover) -> impl Scene {
    let home = mover.home;
    bsn! {
        @shown()
        Name(name)
        ArenaEntity
        mover
        home
    }
}

/// How a loose thing meets the world.
pub struct Body {
    pub shape: Collider,
    pub density: ColliderDensity,
    pub bounce: Restitution,
    pub grip: Friction,
    pub ground: GroundSurface,
    /// Slower than this it falls asleep.
    pub still: SleepThreshold,
}

/// A loose thing: a letter block, a brick, a marble. Cars push it around, and it goes home later.
/// `returns_in` is 0 for what is there from the start.
pub fn prop(
    name: &'static str,
    id: PropId,
    kind: PropKind,
    at: Transform,
    returns_in: f32,
    body: Body,
) -> impl Scene {
    let Body {
        shape,
        density,
        bounce,
        grip,
        ground,
        still,
    } = body;
    let home = PropHome {
        position: at.translation,
        rotation: at.rotation,
        returns_in,
    };
    bsn! {
        @shown()
        Name(name)
        ArenaEntity
        id
        kind
        home
        RigidBody::Dynamic
        shape
        density
        bounce
        grip
        ground
        still
        prop_layers()
        at
    }
}

/// What carries visible parts must be visible itself. The server has nothing to show.
#[cfg(feature = "visuals")]
fn shown() -> impl Scene {
    bsn! { Visibility }
}

#[cfg(not(feature = "visuals"))]
fn shown() -> impl Scene {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::Motion;
    use bevy::asset::AssetPlugin;
    use bevy::scene::ScenePlugin;
    use core_sim::arena::{Volume, VolumeEffect};
    use core_sim::pickups::PickupKind;

    fn world_of_scenes() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), ScenePlugin));
        app
    }

    /// Everything a thing needs is on it at once, with the values that were asked for.
    #[test]
    fn scenes_carry_what_the_level_says() {
        let mut app = world_of_scenes();
        let world = app.world_mut();
        let transform = Transform::from_xyz(1.0, 2.0, 3.0);
        let volume = Volume {
            half: Vec3::splat(4.0),
            effect: VolumeEffect::Booster { speed: 90.0 },
        };
        let hazard = world
            .spawn_scene(hazard(VolumeDef {
                name: "Booster",
                transform,
                volume,
            }))
            .map(|e| e.id())
            .expect("a hazard needs no files");
        assert_eq!(world.get::<Name>(hazard).map(Name::as_str), Some("Booster"));
        assert_eq!(world.get::<Volume>(hazard), Some(&volume));
        assert_eq!(world.get::<Transform>(hazard), Some(&transform));
        assert!(world.get::<ArenaEntity>(hazard).is_some());

        let pickup = Pickup {
            kind: PickupKind::Shield,
            pad: 7,
            air: false,
            cooldown: 0.0,
        };
        let pad = world
            .spawn_scene(pickup_pad(pickup, Vec3::X))
            .map(|e| e.id())
            .expect("a pad needs no files");
        assert_eq!(world.get::<Pickup>(pad), Some(&pickup));
        assert_eq!(
            world.get::<GlobalTransform>(pad).map(|at| at.translation()),
            Some(Vec3::X)
        );

        let turning = Mover {
            home: transform,
            motion: Motion::Spin {
                axis: Vec3::Y,
                speed: 2.0,
            },
        };
        let fan = world
            .spawn_scene(mover("Fan", turning))
            .map(|e| e.id())
            .expect("a mover needs no files");
        assert_eq!(world.get::<Transform>(fan), Some(&transform));
        // Without pictures there may not even be such a type.
        #[cfg(feature = "visuals")]
        assert!(world.get::<Visibility>(fan).is_some());
    }
}
