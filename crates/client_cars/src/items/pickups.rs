//! Pickups hover and turn over their pad. The ring of lights in the pad is the clock: it goes dark
//! when somebody takes the item and fills up again until the next one pops out.

use super::library::ItemModels;
use asset_gen::prelude::*;
use bevy::prelude::*;
use core_sim::layers::ground_filter;
use core_sim::pickups::{Pickup, PickupKind};
use core_sim::space::Space;
use core_sim::surface::GroundSurface;
use render_rt::prelude::*;

/// Middle of the item above the pad.
const HOVER: f32 = 2.35;
/// How far it bobs up and down, and how fast.
const BOB: f32 = 0.16;
const BOB_RATE: f32 = 1.9;
/// Radians per second.
const TURN_RATE: f32 = 1.15;
/// Extra spin right after it came back.
const ENTRY_SPIN: f32 = 13.0;
/// Seconds of the squeeze when it is taken.
const VANISH: f32 = 0.16;
pub const SEGMENTS: usize = 12;
/// Share of the light colour a dark segment has.
const UNLIT: f32 = 0.16;
/// Items grow with the distance from the camera, beginning here and up to this size: from across the
/// room you still see which one it is.
const GROW_FROM: f32 = 45.0;
const GROW_MOST: f32 = 2.2;
/// Half the height of the biggest item. Grown ones must not sink into their pad.
const HALF_ITEM: f32 = 1.35;
/// The place of a pickup is somewhat above the ground, so that low and high cars touch it. The pad
/// is laid on the ground below; this is how far down it looks for it.
const DROP: f32 = 5.0;
/// Pads sink into cloth and pile by this much.
const SINK: f32 = 0.3;

/// File and light colour of each kind.
fn look_of(kind: PickupKind) -> (&'static str, [u8; 3]) {
    match kind {
        PickupKind::Repair => ("pickups/repair", [0x3d, 0xff, 0x7c]),
        PickupKind::Ammo => ("pickups/ammo", [0xff, 0x9a, 0x1e]),
        PickupKind::Boost | PickupKind::Fuel => ("pickups/boost", [0x27, 0xd3, 0xff]),
        PickupKind::Overcharge => ("pickups/overcharge", [0xff, 0x3d, 0xf0]),
        PickupKind::Shield => ("pickups/shield", [0xd9, 0xf1, 0xff]),
        PickupKind::SuperGun => ("pickups/super_gun", [0xff, 0xc0, 0x1a]),
        PickupKind::SuperItem => ("pickups/super_item", [0xff, 0x3a, 0x2a]),
    }
}

/// How big it is drawn.
fn size_of(kind: PickupKind) -> f32 {
    match kind {
        PickupKind::Fuel => 0.6,
        // To be seen from the other end of the room.
        PickupKind::SuperGun | PickupKind::SuperItem => 1.6,
        _ => 1.0,
    }
}

/// The models on a pickup pad.
#[derive(Component)]
pub struct PadView {
    kind: PickupKind,
    /// Carries the pad.
    plate: Entity,
    /// Carries the item.
    pivot: Entity,
    /// Height of the ground below the place of the pickup, once it is known.
    ground: Option<f32>,
    /// The light segments with the number of the part that shows them.
    ring: Vec<Entity>,
    lit: usize,
    there: bool,
    /// Seconds since it came or went.
    since: f32,
    angle: f32,
    phase: f32,
}

/// Puts models on new pads, as soon as they are loaded.
pub fn dress(
    mut commands: Commands,
    pads: Query<(Entity, &Pickup, Option<&PadView>), Changed<Pickup>>,
    bare: Query<(Entity, &Pickup), Without<PadView>>,
    models: Res<ItemModels>,
    mut surfaces: Surfaces,
) {
    // A pad that sells something else now starts over.
    for (entity, pickup, view) in &pads {
        if view.is_some_and(|v| v.kind != pickup.kind) {
            commands
                .entity(entity)
                .despawn_related::<Children>()
                .remove::<PadView>();
        }
    }
    for (entity, pickup) in &bare {
        let (file, color) = look_of(pickup.kind);
        let (Some(pad), Some(item)) = (models.get("pickups/pad"), models.get(file)) else {
            continue;
        };
        commands.entity(entity).insert(Visibility::default());
        // One in the air has its pad right below it. The others are out of sight until the ground is found.
        let scale = size_of(pickup.kind);
        let ground = pickup.air.then_some(-HOVER * scale);
        let (place, seen) = match ground {
            Some(y) => (Transform::from_xyz(0.0, y, 0.0), Visibility::Inherited),
            None => (Transform::default(), Visibility::Hidden),
        };
        let place = place.with_scale(Vec3::splat(scale));
        let plate = commands
            .spawn((Name::new("Pickup pad model"), ChildOf(entity), place, seen))
            .id();
        let bodies = pad.spawn(&mut commands, &mut surfaces, plate, |name| {
            !name.starts_with("Ring_")
        });
        let dark = surfaces.get(unlit(color));
        let ring = (0..SEGMENTS)
            .filter_map(|n| {
                let node = pad.model.data.find(&format!("Ring_{n}"))?;
                let part = pad.parts[node].first()?;
                let light = (
                    ChildOf(bodies[node]),
                    part.visual(&dark),
                    Transform::default(),
                );
                Some(commands.spawn(light).id())
            })
            .collect();
        let pivot = commands
            .spawn((
                Name::new("Pickup item"),
                ChildOf(entity),
                Transform::from_scale(Vec3::ZERO),
                Visibility::default(),
            ))
            .id();
        item.spawn(&mut commands, &mut surfaces, pivot, |_| true);
        commands.entity(entity).insert(PadView {
            kind: pickup.kind,
            plate,
            pivot,
            ground,
            ring,
            lit: 0,
            there: false,
            since: VANISH,
            angle: 0.0,
            // Neighbours should not bob in step.
            phase: f32::from(pickup.pad) * 2.4,
        });
    }
}

/// Lays new pads flat on the ground. The room must be in the physics world for this, so it takes a
/// few ticks at the start of a match.
pub fn settle(
    space: Space,
    mut pads: Query<(&GlobalTransform, &mut PadView)>,
    mut plates: Query<(&mut Transform, &mut Visibility)>,
    kinds: Query<&GroundSurface>,
) {
    for (place, mut view) in pads.iter_mut().filter(|(_, view)| view.ground.is_none()) {
        let from = place.translation();
        let Some(hit) = space.cast_ray(from, Dir3::NEG_Y, DROP, true, &ground_filter()) else {
            continue;
        };
        let soft = kinds
            .get(hit.entity)
            .is_ok_and(|kind| matches!(kind, GroundSurface::Carpet | GroundSurface::Fabric));
        let ground = -hit.distance - if soft { SINK } else { 0.0 };
        view.ground = Some(ground);
        if let Ok((mut plate, mut visible)) = plates.get_mut(view.plate) {
            plate.translation = Vec3::Y * ground;
            // An edge of a board may have any normal; a pad never stands on its rim.
            if hit.normal.y > 0.7 {
                plate.rotation = Quat::from_rotation_arc(Vec3::Y, hit.normal);
            }
            *visible = Visibility::Inherited;
        }
    }
}

fn unlit(color: [u8; 3]) -> Surface {
    let dim = color.map(|c| (f32::from(c) * UNLIT) as u8);
    Surface::tinted(SurfaceKind::ColorPlastic, dim)
}

pub fn animate(
    mut commands: Commands,
    time: Res<Time>,
    mut pads: Query<(&Pickup, &GlobalTransform, &mut PadView)>,
    mut pivots: Query<&mut Transform>,
    camera: Query<&GlobalTransform, With<GameCamera>>,
    models: Res<ItemModels>,
    mut surfaces: Surfaces,
) {
    let (now, step) = (time.elapsed_secs(), time.delta_secs());
    let eye = camera.single().map(|at| at.translation()).ok();
    for (pickup, place, mut view) in &mut pads {
        let there = pickup.cooldown <= 0.0;
        if there != view.there {
            view.there = there;
            view.since = 0.0;
        }
        view.since += step;
        let hurry = if there {
            ENTRY_SPIN * (-3.5 * view.since).exp()
        } else {
            0.0
        };
        view.angle = (view.angle + (TURN_RATE + hurry) * step).rem_euclid(std::f32::consts::TAU);
        if let Ok(mut at) = pivots.get_mut(view.pivot) {
            let (size, rise) = presence(view.since, there);
            let grown = eye.map_or(1.0, |eye| grown(eye.distance(place.translation())));
            let bob = BOB * (now * BOB_RATE + view.phase).sin();
            let scale = size_of(view.kind);
            let height = scale * (HOVER + HALF_ITEM * (grown - 1.0));
            let ground = view.ground.unwrap_or(0.0);
            at.translation = Vec3::Y * (ground + height * rise + bob * size.min(1.0));
            at.rotation = Quat::from_rotation_y(view.angle + view.phase);
            at.scale = Vec3::splat((scale * size * grown).max(1e-3));
        }

        let lit = lit_segments(pickup);
        if lit == view.lit {
            continue;
        }
        let Some(pad) = models.get("pickups/pad") else {
            continue;
        };
        let color = look_of(view.kind).1;
        let bright = surfaces.get(Surface::tinted(SurfaceKind::ColorGlow, color));
        let dark = surfaces.get(unlit(color));
        for (n, segment) in view.ring.iter().enumerate() {
            let was = n < view.lit;
            let is = n < lit;
            if was == is {
                continue;
            }
            let node = pad.model.data.find(&format!("Ring_{n}"));
            if let Some(part) = node.and_then(|i| pad.parts[i].first()) {
                let look = if is { &bright } else { &dark };
                commands.entity(*segment).insert(part.visual(look));
            }
        }
        view.lit = lit;
    }
}

/// Size of an item and how far it has risen out of its pad (1 = all the way), `since` seconds after
/// it came back or was taken.
fn presence(since: f32, there: bool) -> (f32, f32) {
    if there {
        // Out of the pad with a bounce.
        let bounce = 1.0 - (-6.5 * since).exp() * (14.0 * since).cos();
        (bounce.max(0.0), (since / 0.45).clamp(0.0, 1.0).sqrt())
    } else {
        // Swells for a moment, then it is gone.
        let t = since / VANISH;
        let size = if t < 0.3 {
            1.0 + t
        } else {
            1.3 * (1.0 - (t - 0.3) / 0.7).max(0.0)
        };
        (size, 1.0 + 0.4 * t.min(1.0))
    }
}

/// How big an item is drawn, seen from this far away.
fn grown(distance: f32) -> f32 {
    (distance / GROW_FROM).clamp(1.0, GROW_MOST)
}

/// How much of the ring shines.
fn lit_segments(pickup: &Pickup) -> usize {
    if pickup.cooldown <= 0.0 {
        return SEGMENTS;
    }
    let done = 1.0 - pickup.cooldown / Pickup::respawn_seconds(pickup.kind).max(0.1);
    // The last light only comes on together with the item.
    ((done * SEGMENTS as f32) as usize).min(SEGMENTS - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pad(cooldown: f32) -> Pickup {
        Pickup {
            kind: PickupKind::Boost,
            pad: 0,
            air: false,
            cooldown,
        }
    }

    #[test]
    fn the_ring_is_a_clock() {
        let all = Pickup::respawn_seconds(PickupKind::Boost);
        assert_eq!(lit_segments(&pad(0.0)), SEGMENTS);
        assert_eq!(lit_segments(&pad(all)), 0);
        assert_eq!(lit_segments(&pad(all / 2.0)), SEGMENTS / 2);
        assert_eq!(lit_segments(&pad(0.01)), SEGMENTS - 1);
        assert_eq!(lit_segments(&pad(all * 3.0)), 0, "longer than usual");
    }

    #[test]
    fn items_keep_their_size_close_up_and_in_the_picture_far_away() {
        assert_eq!(grown(10.0), 1.0);
        assert_eq!(grown(GROW_FROM), 1.0);
        // Between the two limits an item is as tall in the picture as at the first one.
        assert!((grown(80.0) / 80.0 - 1.0 / GROW_FROM).abs() < 1e-6);
        assert_eq!(grown(1000.0), GROW_MOST);
    }

    #[test]
    fn items_pop_in_and_out_without_a_jump() {
        assert_eq!(presence(0.0, true).0, 0.0);
        assert!((presence(3.0, true).0 - 1.0).abs() < 1e-3);
        assert_eq!(presence(0.0, false).0, 1.0);
        assert_eq!(presence(VANISH, false).0, 0.0);
        assert_eq!(presence(9.0, false).0, 0.0);
        // Never inside out.
        for k in 0..200 {
            let t = k as f32 * 0.01;
            assert!(presence(t, true).0 >= 0.0 && presence(t, false).0 >= 0.0);
        }
    }
}
