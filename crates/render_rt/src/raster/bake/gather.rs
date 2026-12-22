//! Finds out what stands still in the room and copies it for the bake.

use super::FixedRoom;
use super::trace::{BakeLamp, BakeScene, BakeSun, BakeSurface, BakeWindow};
use crate::surfaces::{Lods, SurfaceOf};
use asset_gen::prelude::look;
use avian3d::prelude::RigidBody;
use bevy::camera::primitives::Aabb;
use bevy::ecs::system::SystemParam;
use bevy::light::GlobalAmbientLight;
use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::arena::ArenaInfo;
use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d, SkyPortal};
use std::hash::{Hash, Hasher};

/// Frames between looks at the room.
const LOOK_EVERY: u32 = 12;
/// Looks without movement before a thing counts as part of the room.
const STILL_AFTER: u8 = 3;
/// Looks without anything new before the bake starts: the room is complete.
const QUIET_AFTER: u32 = 3;
/// Looks at a world without anything in it before it counts as one that stays empty.
const EMPTY_AFTER: u32 = 30;
/// Smaller things (radius in units) do not change the light of a room.
const SMALLEST: f32 = 2.5;
/// Share of the surface area that may change before the light is worked out again. A knocked-over
/// block is not worth it; new furniture is.
const WORTH_IT: f32 = 0.03;

/// Things whose middle is this far on the other side of a window are outdoors.
const BEHIND_WINDOW: f32 = 2.0;
/// Glowing things larger than this (radius in units) are never the bulb of a lamp.
const LARGEST_BULB: f32 = 25.0;

struct Seen {
    look: u32,
    /// Place, mesh and colour, or brightness of a lamp.
    state: u64,
    still: u8,
    area: f32,
    lamp: bool,
}

#[derive(Resource, Default)]
pub struct Settling {
    frame: u32,
    look: u32,
    quiet: u32,
    seen: HashMap<Entity, Seen>,
    baked: HashMap<Entity, u64>,
    baked_area: f32,
    ready: bool,
    empty: bool,
}

impl Settling {
    /// There is nothing here to light, and nothing seems to come.
    pub fn is_empty(&self) -> bool {
        self.empty
    }
}

type Visual = (
    Entity,
    &'static RaytracingMesh3d,
    Option<&'static Lods>,
    Option<&'static RaytracingMaterial3d>,
    Option<&'static SurfaceOf>,
    &'static GlobalTransform,
    &'static Aabb,
);
type Lamp = (
    Entity,
    Option<&'static PointLight>,
    Option<&'static SpotLight>,
    &'static GlobalTransform,
);

/// The sky portals of the world, as the bake and the shaders want them.
#[derive(SystemParam)]
pub struct Windows<'w, 's>(Query<'w, 's, (Entity, &'static SkyPortal, &'static GlobalTransform)>);

impl Windows<'_, '_> {
    pub fn all(&self) -> Vec<BakeWindow> {
        self.0
            .iter()
            .map(|(_, p, place)| window(p, place))
            .collect()
    }
}

fn window(portal: &SkyPortal, place: &GlobalTransform) -> BakeWindow {
    let color = |c: LinearRgba| Vec3::new(c.red, c.green, c.blue);
    let affine = place.affine();
    BakeWindow {
        center: place.translation(),
        half_u: affine.transform_vector3(Vec3::X * portal.half_size.x),
        half_v: affine.transform_vector3(Vec3::Y * portal.half_size.y),
        inward: *place.forward(),
        zenith: color(portal.zenith),
        horizon: color(portal.horizon),
        ground: color(portal.ground),
    }
}

/// Reads what the bake needs from the world.
#[derive(SystemParam)]
pub struct Room<'w, 's> {
    visuals: Query<'w, 's, Visual>,
    lamps: Query<'w, 's, Lamp, Or<(With<PointLight>, With<SpotLight>)>>,
    suns: Query<'w, 's, (Entity, &'static DirectionalLight, &'static GlobalTransform)>,
    windows: Windows<'w, 's>,
    marked: Query<'w, 's, (), With<FixedRoom>>,
    parents: Query<'w, 's, &'static ChildOf>,
    bodies: Query<'w, 's, &'static RigidBody>,
    meshes: Res<'w, Assets<Mesh>>,
    materials: Res<'w, Assets<StandardMaterial>>,
    ambient: Option<Res<'w, GlobalAmbientLight>>,
    arena: Option<Res<'w, ArenaInfo>>,
}

/// A finished room, once.
#[derive(SystemParam)]
pub struct Settled<'w, 's> {
    settling: ResMut<'w, Settling>,
    room: Room<'w, 's>,
}

impl Settled<'_, '_> {
    pub fn is_empty(&self) -> bool {
        self.settling.is_empty()
    }

    pub fn take(mut self) -> Option<BakeScene> {
        if !self.settling.ready {
            return None;
        }
        self.settling.ready = false;
        let still: Vec<Entity> = self.settling.baked.keys().copied().collect();
        let scene = self.room.copy(&still);
        self.settling.empty = scene.triangles.is_empty();
        (!self.settling.empty).then_some(scene)
    }
}

fn state_of(place: &GlobalTransform, rest: impl Hash) -> u64 {
    let mut hasher = std::hash::DefaultHasher::new();
    for v in place.affine().to_cols_array() {
        ((v * 50.0).round() as i32).hash(&mut hasher);
    }
    rest.hash(&mut hasher);
    hasher.finish()
}

/// Looks at the room now and then, and says when it is finished or has changed a lot.
pub fn watch(mut settling: ResMut<Settling>, room: Room) {
    let s = &mut *settling;
    s.frame += 1;
    if !s.frame.is_multiple_of(LOOK_EVERY) {
        return;
    }
    s.look += 1;
    let look = s.look;
    let mut news = false;
    let mut see = |entity: Entity, state: u64, area: f32, lamp: bool, moves: &dyn Fn() -> bool| {
        match s.seen.get_mut(&entity) {
            None => {
                // Cars and loose toys never become part of the room.
                let area = if moves() { 0.0 } else { area };
                news |= area > 0.0;
                s.seen.insert(
                    entity,
                    Seen {
                        look,
                        state,
                        still: 0,
                        area,
                        lamp,
                    },
                );
            }
            Some(seen) => {
                seen.look = look;
                if seen.state != state {
                    seen.state = state;
                    seen.still = 0;
                } else if seen.still < STILL_AFTER {
                    seen.still += 1;
                    news |= seen.area > 0.0;
                }
            }
        }
    };
    // A world that says what its room is made of is taken at its word.
    let all_count = room.marked.is_empty();
    let counts = |entity: Entity| all_count || room.marked.contains(entity);
    let on_a_body = |entity: Entity| {
        std::iter::once(entity)
            .chain(room.parents.iter_ancestors(entity))
            .any(|e| room.bodies.get(e).is_ok_and(|b| *b != RigidBody::Static))
    };
    for (entity, mesh, lods, material, _, place, bounds) in &room.visuals {
        let half = Vec3::from(bounds.half_extents) * place.compute_transform().scale.abs();
        if half.length() < SMALLEST || !counts(entity) {
            continue;
        }
        let area = 8.0 * (half.x * half.y + half.y * half.z + half.z * half.x);
        let finest = lods.and_then(|l| l.meshes.first()).unwrap_or(&mesh.0);
        let state = state_of(place, (finest.id(), material.map(|m| m.0.id())));
        see(entity, state, area, false, &|| on_a_body(entity));
    }
    for (entity, point, spot, place) in &room.lamps {
        let power = point.map_or_else(|| spot.map_or(0.0, |s| s.intensity), |p| p.intensity);
        if power > 0.0 && counts(entity) {
            let state = state_of(place, power.to_bits());
            see(entity, state, 1.0, true, &|| on_a_body(entity));
        }
    }
    for (entity, sun, place) in room.suns.iter().filter(|(e, ..)| counts(*e)) {
        see(
            entity,
            state_of(place, sun.illuminance.to_bits()),
            1.0,
            true,
            &|| false,
        );
    }
    for (entity, portal, place) in room.windows.0.iter().filter(|(e, ..)| counts(*e)) {
        let brightness = [portal.zenith, portal.horizon, portal.ground]
            .map(|c| (c.red.to_bits(), c.green.to_bits(), c.blue.to_bits()));
        let size = (portal.half_size.x.to_bits(), portal.half_size.y.to_bits());
        see(
            entity,
            state_of(place, (brightness, size)),
            1.0,
            true,
            &|| false,
        );
    }
    s.seen.retain(|_, seen| seen.look == look);
    s.quiet = if news { 0 } else { s.quiet + 1 };
    if s.quiet < QUIET_AFTER {
        return;
    }

    let still = |seen: &Seen| seen.still >= STILL_AFTER && seen.area > 0.0;
    let mut changed = 0.0;
    let mut lights_changed = false;
    let mut total = 0.0;
    let mut kept = 0;
    for (entity, seen) in s.seen.iter().filter(|(_, seen)| still(seen)) {
        total += seen.area;
        if s.baked.get(entity) == Some(&seen.state) {
            kept += 1;
        } else {
            changed += seen.area;
            lights_changed |= seen.lamp;
        }
    }
    s.empty = total == 0.0 && s.quiet >= EMPTY_AFTER;
    // Things that went away: their area is not known any more, their number has to do.
    let gone = (s.baked.len() - kept.min(s.baked.len())) as f32 / s.baked.len().max(1) as f32;
    changed += gone * s.baked_area;
    if total > 0.0 && (lights_changed || changed > WORTH_IT * total.max(s.baked_area)) {
        s.baked = s
            .seen
            .iter()
            .filter(|(_, seen)| still(seen))
            .map(|(entity, seen)| (*entity, seen.state))
            .collect();
        s.baked_area = total;
        s.ready = true;
    }
}

impl Room<'_, '_> {
    fn copy(&self, still: &[Entity]) -> BakeScene {
        let mut scene = BakeScene::default();
        for (_, point, spot, place) in still.iter().filter_map(|e| self.lamps.get(*e).ok()) {
            let common = |color: Color, lumens: f32| {
                let c = color.to_linear();
                Vec3::new(c.red, c.green, c.blue) * lumens / (4.0 * std::f32::consts::PI)
            };
            let lamp = if let Some(p) = point {
                BakeLamp {
                    position: place.translation(),
                    intensity: common(p.color, p.intensity),
                    range: p.range,
                    cone: None,
                }
            } else if let Some(s) = spot {
                BakeLamp {
                    position: place.translation(),
                    intensity: common(s.color, s.intensity),
                    range: s.range,
                    cone: Some((*place.forward(), s.inner_angle.cos(), s.outer_angle.cos())),
                }
            } else {
                continue;
            };
            scene.lamps.push(lamp);
        }
        // The same order every time, so the same room finds its stored light.
        scene.lamps.sort_by(|a, b| {
            let key = |l: &BakeLamp| l.position.to_array();
            key(a)
                .partial_cmp(&key(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (_, sun, place) in still.iter().filter_map(|e| self.suns.get(*e).ok()) {
            let c = sun.color.to_linear();
            scene.suns.push(BakeSun {
                to_sun: *place.back(),
                illuminance: Vec3::new(c.red, c.green, c.blue) * sun.illuminance,
            });
        }
        scene.windows = still
            .iter()
            .filter_map(|e| self.windows.0.get(*e).ok())
            .map(|(_, portal, place)| window(portal, place))
            .collect();
        scene
            .windows
            .sort_by(|a, b| a.center.length().total_cmp(&b.center.length()));
        if let Some(ambient) = &self.ambient {
            let c = ambient.color.to_linear();
            scene.sky = Vec3::new(c.red, c.green, c.blue) * ambient.brightness;
        }

        let mut parts: Vec<(Vec<[Vec3; 3]>, BakeSurface)> = still
            .iter()
            .filter_map(|e| self.visuals.get(*e).ok())
            .filter_map(|visual| self.part(visual, &scene))
            .collect();
        parts.sort_by_cached_key(|(triangles, surface)| {
            let t = triangles.first().copied().unwrap_or_default();
            let whole = |v: Vec3| (v * 100.0).as_ivec3().to_array();
            // Two sheets can lie on each other, a print on its page.
            let color = [surface.albedo, surface.emission].map(|c| c.to_array().map(f32::to_bits));
            (triangles.len(), t.map(whole), color)
        });
        let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        for (triangles, surface) in parts {
            for v in triangles.iter().flatten() {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
            let id = scene.surfaces.len() as u32;
            scene.surface_of.extend(triangles.iter().map(|_| id));
            scene.triangles.extend(triangles);
            scene.surfaces.push(surface);
        }
        // The arena knows its limits; what is outside the window needs no light data.
        if let Some(arena) = &self.arena
            && arena.bounds_max.cmpgt(arena.bounds_min).all()
        {
            lo = lo.max(arena.bounds_min);
            hi = hi.min(arena.bounds_max);
        }
        (scene.min, scene.max) = (lo, hi.max(lo));
        scene
    }

    fn part(
        &self,
        (_, mesh, lods, material, surface, place, bounds): <Visual as bevy::ecs::query::QueryData>::Item<
            '_,
            '_,
        >,
        scene: &BakeScene,
    ) -> Option<(Vec<[Vec3; 3]>, BakeSurface)> {
        let material = self.materials.get(&material?.0)?;
        let middle = place.transform_point(Vec3::from(bounds.center));
        // The picture of the outdoors: the window already stands for its light.
        if scene
            .windows
            .iter()
            .any(|w| (middle - w.center).dot(w.inward) < -BEHIND_WINDOW)
        {
            return None;
        }
        // Light goes through glass; what little it takes away is not worth a ray.
        if !matches!(material.alpha_mode, AlphaMode::Opaque | AlphaMode::Mask(_))
            || material.specular_transmission > 0.0
        {
            return None;
        }
        // The simplest version of a thing is plenty for a grid this coarse.
        let mesh = lods.and_then(|l| l.meshes.last()).unwrap_or(&mesh.0);
        let mesh = self.meshes.get(mesh)?;
        let VertexAttributeValues::Float32x3(positions) =
            mesh.try_attribute(Mesh::ATTRIBUTE_POSITION).ok()?
        else {
            return None;
        };
        let at = |i: usize| -> Option<Vec3> {
            Some(place.transform_point(Vec3::from(*positions.get(i)?)))
        };
        let triangle = |a: usize, b: usize, c: usize| Some([at(a)?, at(b)?, at(c)?]);
        let triangles: Vec<[Vec3; 3]> = match mesh.try_indices().ok() {
            Some(Indices::U32(i)) => i
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|t| triangle(t[0] as usize, t[1] as usize, t[2] as usize))
                .collect(),
            Some(Indices::U16(i)) => i
                .as_chunks::<3>()
                .0
                .iter()
                .filter_map(|t| triangle(t[0].into(), t[1].into(), t[2].into()))
                .collect(),
            None => (0..positions.len() / 3)
                .filter_map(|t| triangle(t * 3, t * 3 + 1, t * 3 + 2))
                .collect(),
        };
        let color = |c: LinearRgba| Vec3::new(c.red, c.green, c.blue);
        // Once a surface has its textures its colour is in there; they average to its plain look.
        // Taking that from the start also gives a room the same light whatever has loaded so far.
        let (base, metallic) =
            surface.map_or((material.base_color.to_linear(), material.metallic), |s| {
                let look = look(s.0);
                (look.color, look.metallic)
            });
        let emission = color(material.emissive);
        // A bulb with a lamp in it: the lamp already lights the room. The sky is no bulb.
        let size =
            (Vec3::from(bounds.half_extents) * place.compute_transform().scale.abs()).length();
        let has_lamp = size < LARGEST_BULB
            && scene
                .lamps
                .iter()
                .any(|l| l.position.distance(middle) < size + 3.0);
        Some((
            triangles,
            BakeSurface {
                // Metal reflects light too; half of it stands for its dark reflections.
                albedo: color(base) * (1.0 - 0.5 * metallic),
                emission,
                lights_room: emission != Vec3::ZERO && !has_lamp,
            },
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Resource, Default)]
    struct Copies(Vec<BakeScene>);

    /// A world that notes every finished room.
    fn world() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin))
            .init_resource::<Assets<Mesh>>()
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<Settling>()
            .init_resource::<Copies>()
            .add_systems(
                Last,
                (watch, |settled: Settled, mut copies: ResMut<Copies>| {
                    copies.0.extend(settled.take());
                })
                    .chain(),
            );
        app
    }

    /// Something a ray can hit, 20 units wide.
    fn thing(app: &mut App, at: Vec3) -> impl Bundle + use<> {
        let mesh = Cuboid::from_length(20.0).mesh().build();
        let mesh = app.world_mut().resource_mut::<Assets<Mesh>>().add(mesh);
        let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
        let material = materials.add(StandardMaterial::from_color(Color::WHITE));
        (
            RaytracingMesh3d(mesh),
            RaytracingMaterial3d(material),
            Aabb::from_min_max(Vec3::splat(-10.0), Vec3::splat(10.0)),
            Transform::from_translation(at),
        )
    }

    fn run(app: &mut App, looks: u32) -> usize {
        for _ in 0..looks * LOOK_EVERY {
            app.update();
        }
        app.world().resource::<Copies>().0.len()
    }

    #[test]
    fn a_room_is_copied_once_when_everything_is_in_its_place() {
        let mut app = world();
        let wall = thing(&mut app, Vec3::ZERO);
        app.world_mut().spawn(wall);
        assert_eq!(run(&mut app, 3), 0, "it could still move");
        assert_eq!(run(&mut app, 20), 1);
        assert_eq!(app.world().resource::<Copies>().0[0].triangles.len(), 12);
        // New furniture is a new room.
        let shelf = thing(&mut app, Vec3::X * 50.0);
        app.world_mut().spawn(shelf);
        assert_eq!(run(&mut app, 20), 2);
        assert_eq!(app.world().resource::<Copies>().0[1].triangles.len(), 24);
    }

    #[test]
    fn cars_and_toys_are_no_part_of_the_room() {
        let mut app = world();
        let wall = thing(&mut app, Vec3::ZERO);
        let shell = thing(&mut app, Vec3::ZERO);
        app.world_mut().spawn(wall);
        app.world_mut()
            .spawn((RigidBody::Dynamic, Transform::from_xyz(60.0, 0.0, 0.0)))
            .with_child(shell);
        run(&mut app, 20);
        assert_eq!(app.world().resource::<Copies>().0[0].triangles.len(), 12);
    }

    /// What makes the light of a room the same in every match: nothing else gets into it.
    #[test]
    fn in_a_marked_room_nothing_else_counts() {
        let mut app = world();
        let wall = thing(&mut app, Vec3::ZERO);
        app.world_mut().spawn((FixedRoom, wall));
        let lamp = |x: f32| {
            (
                PointLight {
                    intensity: 5_000.0,
                    ..default()
                },
                Transform::from_xyz(x, 30.0, 0.0),
            )
        };
        app.world_mut().spawn((FixedRoom, lamp(0.0)));
        run(&mut app, 20);
        // A pickup, the lamp of a fire and the window of the garage. None of them moves.
        let pickup = thing(&mut app, Vec3::X * 60.0);
        app.world_mut().spawn(pickup);
        app.world_mut().spawn(lamp(50.0));
        app.world_mut().spawn((
            SkyPortal::default(),
            Transform::from_xyz(900.0, 0.0, 0.0).looking_to(Vec3::NEG_X, Vec3::Y),
        ));
        assert_eq!(run(&mut app, 20), 1, "nothing that matters has changed");
        // But a new piece of the room is a new room, still without the others.
        let shelf = thing(&mut app, Vec3::X * -50.0);
        app.world_mut().spawn((FixedRoom, shelf));
        assert_eq!(run(&mut app, 20), 2);
        let copy = &app.world().resource::<Copies>().0[1];
        assert_eq!(copy.triangles.len(), 24);
        assert_eq!((copy.lamps.len(), copy.windows.len()), (1, 0));
    }

    /// Which number a thing has in the world differs from start to start, the stored light must not.
    #[test]
    fn the_order_of_building_does_not_matter() {
        let keys = [[0, 1, 2], [2, 1, 0]].map(|order| {
            let mut app = world();
            for i in order {
                // The last two lie on each other, a print on its page.
                let (x, color) = [
                    (0.0, Color::WHITE),
                    (50.0, Color::WHITE),
                    (50.0, Color::BLACK),
                ][i];
                let piece = thing(&mut app, Vec3::X * x);
                let mut materials = app.world_mut().resource_mut::<Assets<StandardMaterial>>();
                let material = materials.add(StandardMaterial::from_color(color));
                app.world_mut()
                    .spawn(piece)
                    .insert(RaytracingMaterial3d(material));
            }
            assert_eq!(run(&mut app, 20), 1);
            super::super::key(&app.world().resource::<Copies>().0[0])
        });
        assert_eq!(keys[0], keys[1]);
    }

    #[test]
    fn an_empty_world_does_not_keep_anybody_waiting() {
        let mut app = world();
        assert_eq!(run(&mut app, EMPTY_AFTER + QUIET_AFTER + 1), 0);
        assert!(app.world().resource::<Settling>().is_empty());
    }

    #[test]
    fn what_stands_behind_a_window_is_only_a_picture() {
        let mut app = world();
        let wall = thing(&mut app, Vec3::ZERO);
        let garden = thing(&mut app, Vec3::Z * 200.0);
        app.world_mut().spawn(wall);
        app.world_mut().spawn(garden);
        app.world_mut().spawn((
            SkyPortal::default(),
            Transform::from_xyz(0.0, 0.0, 100.0).looking_to(Vec3::NEG_Z, Vec3::Y),
        ));
        run(&mut app, 20);
        let copies = &app.world().resource::<Copies>().0;
        assert_eq!(copies[0].triangles.len(), 12);
        assert_eq!(copies[0].windows.len(), 1);
    }
}
