//! Picks a mesh by its size on screen, for the raster passes and the rays together.
//!
//! Every [`Lods`] entity shows one of its meshes. The choice is the simplest level whose surface,
//! seen from the camera, is off by less than a fraction of a pixel (`asset_gen::simplify` knows how
//! far each level may be off). Raster and ray tracing always switch in the same system run, so a
//! ray never hits a different mesh than the one the camera draws: no self-shadowing, no light leaks.
//!
//! Never use Bevy's `VisibilityRange` for this; it only switches what the camera sees.

use crate::camera::GameCamera;
use crate::settings::RenderSettings;
use crate::surfaces::Lods;
use asset_gen::mesh::MeshData;
use asset_gen::simplify;
use asset_gen::surface::SurfaceKind;
use bevy::camera::Projection;
use bevy::prelude::*;
use room_solari::prelude::RaytracingMesh3d;

/// How many pixels a level may move a surface on screen at `lod_bias` 1. A bias of 2 allows half
/// that, which moves every switch to twice the distance.
const ERROR_BUDGET_PX: f32 = 1.0;

/// Share of the budget around a switch where nothing changes, so a level does not flicker back
/// and forth while the camera hovers at the switch distance.
const HYSTERESIS: f32 = 0.2;

/// Where a [`Lods`] entity is in its list of meshes. Added by the renderer.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Reflect)]
#[reflect(Component)]
pub struct LodLevel(pub u8);

/// How many entities show each level right now: the proof that levels are really used.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LodStats {
    /// Index is the level; anything beyond the last slot counts there.
    pub per_level: [u32; STATS_LEVELS],
}

/// Levels `LodStats` tells apart.
pub const STATS_LEVELS: usize = 6;

impl LodStats {
    /// Entities showing something other than their most detailed mesh.
    pub fn simplified(&self) -> u32 {
        self.per_level[1..].iter().sum()
    }
}

/// The levels of detail of `data` as meshes, and the radius `visual_lods` wants.
///
/// `count` is 4 for vehicles and props: levels 0 to 3. Levels that came out identical (tiny
/// meshes) share one asset, so they cost nothing twice.
pub fn lod_meshes(
    meshes: &mut Assets<Mesh>,
    data: &MeshData,
    kind: SurfaceKind,
    count: usize,
) -> (Vec<Handle<Mesh>>, f32) {
    let radius = data
        .positions
        .iter()
        .map(|p| p.length())
        .fold(0.0, f32::max);
    let mut handles: Vec<Handle<Mesh>> = Vec::new();
    let mut previous: Option<MeshData> = None;
    for level in simplify::levels(data, count) {
        let same = previous
            .as_ref()
            .is_some_and(|p| p.indices == level.indices && p.positions == level.positions);
        match (same, handles.last()) {
            (true, Some(last)) => handles.push(last.clone()),
            _ => handles.push(meshes.add(level.mesh(kind))),
        }
        previous = Some(level);
    }
    (handles, radius)
}

/// What seeing a mesh from here costs, in pixels per world unit (at the distance of the mesh).
struct View {
    position: Vec3,
    /// Pixels per world unit at distance 1 for a perspective view; at any distance for an
    /// orthographic one.
    focal_px: f32,
    orthographic: bool,
    near: f32,
}

impl View {
    fn of(camera: &Camera, transform: &GlobalTransform, projection: &Projection) -> Option<Self> {
        let height = camera.physical_viewport_size()?.y as f32;
        let clip = projection.get_clip_from_view();
        Some(Self {
            position: transform.translation(),
            focal_px: clip.y_axis.y * 0.5 * height,
            orthographic: clip.w_axis.w == 1.0,
            near: match projection {
                Projection::Perspective(p) => p.near,
                _ => 0.1,
            },
        })
    }

    fn pixels_per_unit(&self, at: Vec3, radius: f32) -> f32 {
        if self.orthographic {
            return self.focal_px;
        }
        // The closest point of the mesh counts: a big thing next to the lens needs its detail.
        let distance = (self.position.distance(at) - radius).max(self.near);
        self.focal_px / distance
    }
}

/// How far level `level` of a mesh with this radius can be off, in world units. The error table is
/// relative to the longest side of the mesh, which is at most the diameter of its sphere.
fn level_error(level: usize, radius: f32) -> f32 {
    simplify::max_error(level) * 2.0 * radius
}

/// The level to show: the simplest whose error stays under `allowed_px`, but only moving away from
/// `current` when the change is clear by [`HYSTERESIS`].
fn pick(
    current: usize,
    levels: usize,
    radius: f32,
    pixels_per_unit: f32,
    allowed_px: f32,
) -> usize {
    let error = |level: usize| level_error(level, radius) * pixels_per_unit;
    let mut level = current.min(levels - 1);
    while level > 0 && error(level) > allowed_px * (1.0 + HYSTERESIS) {
        level -= 1;
    }
    while level + 1 < levels && error(level + 1) <= allowed_px * (1.0 - HYSTERESIS) {
        level += 1;
    }
    level
}

fn start_levels(on: On<Add<Lods>>, mut commands: Commands) {
    commands.entity(on.entity).insert(LodLevel::default());
}

fn select(
    settings: Res<RenderSettings>,
    camera: Query<(&Camera, &GlobalTransform, &Projection), With<GameCamera>>,
    mut things: Query<(
        &GlobalTransform,
        &Lods,
        &mut LodLevel,
        &mut Mesh3d,
        // Window panes have none, no ray sees them.
        Option<&mut RaytracingMesh3d>,
    )>,
    mut stats: ResMut<LodStats>,
) {
    let Some(view) = camera
        .iter()
        .filter(|(camera, ..)| camera.is_active)
        .find_map(|(camera, transform, projection)| View::of(camera, transform, projection))
    else {
        return;
    };
    let allowed_px = ERROR_BUDGET_PX / settings.lod_bias.max(0.05);
    let mut counts = [0u32; STATS_LEVELS];
    for (transform, lods, mut level, mut raster, rays) in &mut things {
        let levels = lods.meshes.len();
        if levels == 0 {
            continue;
        }
        let affine = transform.affine();
        let scale = affine
            .matrix3
            .x_axis
            .length()
            .max(affine.matrix3.y_axis.length())
            .max(affine.matrix3.z_axis.length());
        let radius = lods.radius * scale;
        let per_unit = view.pixels_per_unit(transform.translation(), radius);
        let wanted = pick(level.0 as usize, levels, radius, per_unit, allowed_px);
        if wanted != level.0 as usize || raster.0 != lods.meshes[wanted] {
            level.0 = wanted as u8;
            raster.0 = lods.meshes[wanted].clone();
            if let Some(mut rays) = rays {
                rays.0 = lods.meshes[wanted].clone();
            }
        }
        counts[wanted.min(STATS_LEVELS - 1)] += 1;
    }
    stats.set_if_neq(LodStats { per_level: counts });
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<LodStats>()
        .register_type::<LodLevel>()
        .add_observer(start_levels)
        .add_systems(PostUpdate, select.after(TransformSystems::Propagate));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_things_keep_their_detail_and_far_things_lose_it() {
        let radius = 5.0;
        // 40 px per unit: a car filling the screen. 0.05 px per unit: a speck.
        assert_eq!(pick(0, 4, radius, 40.0, 1.0), 0);
        assert_eq!(pick(0, 4, radius, 0.05, 1.0), 3);
        let order: Vec<usize> = [40.0, 8.0, 3.0, 1.0, 0.3]
            .iter()
            .map(|per_unit| pick(0, 4, radius, *per_unit, 1.0))
            .collect();
        assert!(order.windows(2).all(|w| w[0] <= w[1]), "{order:?}");
    }

    #[test]
    fn a_bigger_bias_moves_the_switches_further_out() {
        let radius = 5.0;
        for per_unit in [30.0, 10.0, 4.0, 2.0] {
            let plain = pick(0, 4, radius, per_unit, ERROR_BUDGET_PX);
            let careful = pick(0, 4, radius, per_unit, ERROR_BUDGET_PX / 2.0);
            assert!(careful <= plain, "{per_unit}: {careful} against {plain}");
        }
    }

    #[test]
    fn hovering_at_a_switch_does_not_flicker() {
        let radius = 5.0;
        // Find the size where level 1 starts, then wobble around it.
        let edge = (1..2000)
            .map(|n| n as f32 * 0.05)
            .find(|per_unit| pick(0, 4, radius, *per_unit, 1.0) == 0)
            .unwrap();
        let mut level = 0;
        let mut switches = 0;
        for step in 0..200 {
            let wobble = 1.0 + 0.04 * (step as f32 * 1.7).sin();
            let next = pick(level, 4, radius, edge * wobble, 1.0);
            switches += usize::from(next != level);
            level = next;
        }
        assert!(switches <= 1, "{switches} switches");
    }

    #[test]
    fn a_single_mesh_never_changes() {
        assert_eq!(pick(0, 1, 5.0, 0.01, 1.0), 0);
        assert_eq!(pick(7, 2, 5.0, 100.0, 1.0), 0);
    }

    /// A little car with enough triangles to have four distinct levels.
    fn car_data() -> MeshData {
        let mut car = asset_gen::mesh::rounded_box(Vec3::new(2.6, 0.6, 1.2), 0.3, 10);
        car.append(
            &asset_gen::mesh::rounded_box(Vec3::new(1.2, 0.5, 1.0), 0.25, 8),
            Transform::from_xyz(-0.2, 1.0, 0.0),
        );
        car
    }

    fn headless_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), TransformPlugin))
            .init_asset::<Mesh>()
            .init_resource::<RenderSettings>();
        plugin(&mut app);
        app
    }

    #[test]
    fn the_system_swaps_both_meshes_together_by_distance() {
        let mut app = headless_app();
        let data = car_data();
        let (handles, radius) = {
            let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
            lod_meshes(&mut meshes, &data, SurfaceKind::ColorPlastic, 4)
        };
        assert_eq!(handles.len(), 4);
        let distinct: std::collections::HashSet<_> = handles.iter().map(Handle::id).collect();
        assert_eq!(
            distinct.len(),
            4,
            "a car must come out with four different meshes"
        );

        app.world_mut().spawn((
            GameCamera,
            Camera {
                viewport: Some(bevy::camera::Viewport {
                    physical_size: UVec2::new(1920, 1080),
                    ..default()
                }),
                ..default()
            },
            Projection::Perspective(PerspectiveProjection {
                fov: 55f32.to_radians(),
                ..default()
            }),
            Transform::default(),
        ));
        let distances: [f32; 6] = [12.0, 30.0, 70.0, 140.0, 320.0, 1200.0];
        let things: Vec<Entity> = distances
            .iter()
            .map(|d| {
                app.world_mut()
                    .spawn((
                        Mesh3d(handles[0].clone()),
                        RaytracingMesh3d(handles[0].clone()),
                        Lods {
                            meshes: handles.clone(),
                            radius,
                        },
                        Transform::from_xyz(0.0, 0.0, -d),
                    ))
                    .id()
            })
            .collect();
        // A window pane: rays do not see it, and it gets simpler all the same.
        let pane = app
            .world_mut()
            .spawn((
                Mesh3d(handles[0].clone()),
                Lods {
                    meshes: handles.clone(),
                    radius,
                },
                Transform::from_xyz(0.0, 0.0, -distances[5]),
            ))
            .id();
        app.update();
        app.update();

        assert_eq!(app.world().get::<Mesh3d>(pane).unwrap().0, handles[3]);
        let levels: Vec<u8> = things
            .iter()
            .map(|e| app.world().get::<LodLevel>(*e).expect("level is added").0)
            .collect();
        assert!(levels.windows(2).all(|w| w[0] <= w[1]), "{levels:?}");
        assert_eq!(levels[0], 0, "close up: full detail, {levels:?}");
        assert_eq!(
            levels[levels.len() - 1],
            3,
            "far away: simplest, {levels:?}"
        );
        for (entity, level) in things.iter().zip(&levels) {
            let raster = app.world().get::<Mesh3d>(*entity).unwrap();
            let rays = app.world().get::<RaytracingMesh3d>(*entity).unwrap();
            assert_eq!(raster.0, handles[*level as usize]);
            assert_eq!(rays.0, raster.0, "rays must hit what the camera sees");
        }
        let stats = *app.world().resource::<LodStats>();
        assert_eq!(
            stats.per_level.iter().sum::<u32>(),
            distances.len() as u32 + 1
        );
        assert!(stats.simplified() > 0);

        // A higher bias keeps detail further out.
        app.world_mut().resource_mut::<RenderSettings>().lod_bias = 4.0;
        app.update();
        let careful: Vec<u8> = things
            .iter()
            .map(|e| app.world().get::<LodLevel>(*e).unwrap().0)
            .collect();
        assert!(
            careful.iter().zip(&levels).all(|(c, l)| c <= l),
            "{careful:?} {levels:?}"
        );
        assert!(careful.iter().zip(&levels).any(|(c, l)| c < l));
    }

    #[test]
    fn identical_levels_share_one_asset() {
        let mut meshes = Assets::<Mesh>::default();
        let mut tiny = MeshData::default();
        tiny.quad(
            [Vec3::ZERO, Vec3::X, Vec3::new(1.0, 1.0, 0.0), Vec3::Y],
            [Vec2::ZERO, Vec2::X, Vec2::ONE, Vec2::Y],
        );
        let (handles, radius) = lod_meshes(&mut meshes, &tiny, SurfaceKind::ColorPlastic, 4);
        assert_eq!(handles.len(), 4);
        assert!((radius - 2.0f32.sqrt()).abs() < 1e-5, "{radius}");
        // A quad this small stays as it is, so there is one asset behind all four handles.
        let distinct: std::collections::HashSet<_> = handles.iter().map(Handle::id).collect();
        assert_eq!(distinct.len(), 1, "{} assets", distinct.len());
    }
}
