//! Shadow maps for the raster mode: cascades of the sun sized for the room, and shadow maps for the
//! few lamps and headlights that matter most for the picture.
//!
//! The renderer decides `shadow_maps_enabled` of every light. In the ray traced modes no light has a
//! shadow map; rays do that work.
//!
//! Every map is a picture of the room of its own, every frame, and they are the most expensive part
//! of the raster mode for both processors. So the sun has none while its light cannot be seen, and
//! only few of the lamps are of the kind that needs six.

use super::bake::gather::Windows;
use super::bake::trace::BakeWindow;
use crate::camera::{GameCamera, LensFocus, LightingMode, apply_settings};
use crate::settings::{RenderSettings, RtMode};
use bevy::camera::primitives::Frustum;
use bevy::light::{
    CascadeShadowConfig, CascadeShadowConfigBuilder, DirectionalLightShadowMap, NotShadowCaster,
    PointLightShadowMap, SimulationLightSystems,
};
use bevy::prelude::*;
use room_solari::prelude::RaytracingMaterial3d;
use std::cmp::Ordering;

/// The sun is shadowed this far from the camera: from the farthest corner of the room to the patch
/// of sunlight on its floor. Any more would make the last cascade coarser for nothing.
const SUN_SHADOW_DISTANCE: f32 = 560.0;
/// The first cascade ends here, a little behind the car the camera follows.
const FIRST_CASCADE: f32 = 34.0;
const CASCADE_OVERLAP: f32 = 0.15;
/// The way of the sunlight from the window through the room, at most. As in `sun_shadow.wesl`.
const LONGEST_BEAM: f32 = 420.0;
/// The sun keeps its shadow maps this long, in seconds, after its light has left the picture, so that
/// a glance to the side does not throw them away and make them again.
const SUN_LINGERS: f32 = 1.5;
/// Lamps that shine to all sides need six pictures instead of one, so no more than this many of them
/// have a shadow map.
const MOST_ALL_AROUND: usize = 2;
/// A light keeps its shadow map until another one is this much more important.
const LOYALTY: f32 = 1.35;
/// How fast the importance of a light follows what it does, per second. Flashes of guns come and go
/// before they earn a shadow map.
const RANK_SPEED: f32 = 3.0;
/// Lights weaker than this at the place the camera looks at (in lux) get no shadow map.
const WEAKEST: f32 = 2.0;
/// Things brighter than this (in nits) are a light source themselves.
const GLOWS: f32 = 1_000.0;
/// Spot lights wider than this cannot have a shadow map.
const WIDEST_CONE: f32 = 1.5;

/// How much a light matters for the picture, averaged over a moment.
#[derive(Component, Clone, Copy, Debug, Default)]
struct ShadowRank(f32);

/// Remembers how the sun's cascades were set up.
#[derive(Component, PartialEq, Eq)]
struct SunCascades(u32);

/// Light that a lamp of `lumens` brings to a place `distance` away, in lux.
fn light_at(lumens: f32, distance: f32, range: f32) -> f32 {
    let part = distance / range.max(0.001);
    let window = (1.0 - part.powi(4)).clamp(0.0, 1.0);
    lumens / (4.0 * std::f32::consts::PI) * window * window / (distance * distance).max(1.0)
}

/// A lamp that could get a shadow map.
#[derive(Clone, Copy, Debug)]
struct Candidate {
    entity: Entity,
    rank: f32,
    /// It has a shadow map already.
    has: bool,
    /// It shines to all sides, not in one direction.
    all_around: bool,
}

/// Which lights get a shadow map: the `count` most important ones, with a bonus for those that have
/// one already so that two equal lights do not take turns.
fn choose(mut lights: Vec<Candidate>, count: usize) -> Vec<Entity> {
    lights.retain(|l| l.rank > WEAKEST);
    let weight = |l: &Candidate| if l.has { l.rank * LOYALTY } else { l.rank };
    lights.sort_by(|a, b| {
        weight(b)
            .partial_cmp(&weight(a))
            .unwrap_or(Ordering::Equal)
            .then(a.entity.cmp(&b.entity))
    });
    let mut all_around = 0;
    lights.retain(|l| {
        all_around += usize::from(l.all_around);
        !l.all_around || all_around <= MOST_ALL_AROUND
    });
    lights.into_iter().take(count).map(|l| l.entity).collect()
}

/// Whether sunlight can be in the picture. It comes in through the windows only and crosses the room
/// as a slanted beam; most of the time the camera looks somewhere else. `sunlight` is the direction
/// it travels in. In doubt the answer is yes.
fn sunlight_in_view(picture: &Frustum, windows: &[BakeWindow], sunlight: Vec3) -> bool {
    windows.is_empty()
        || windows.iter().any(|window| {
            let corners = [
                window.half_u + window.half_v,
                window.half_u - window.half_v,
                window.half_v - window.half_u,
                -window.half_u - window.half_v,
            ];
            // Out of the picture only when both ends of the beam lie beyond the same side of it.
            window.inward.dot(sunlight) > 0.0
                && picture.half_spaces.iter().all(|side| {
                    corners.iter().any(|corner| {
                        let start = window.center + *corner;
                        let end = start + sunlight * LONGEST_BEAM;
                        [start, end]
                            .iter()
                            .any(|p| side.normal_d().dot(p.extend(1.0)) > 0.0)
                    })
                })
        })
}

fn shadow_the_sun(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<RenderSettings>,
    cameras: Query<(&LightingMode, &Projection, &GlobalTransform), With<GameCamera>>,
    windows: Windows,
    mut maps: ResMut<DirectionalLightShadowMap>,
    mut suns: Query<(
        Entity,
        &mut DirectionalLight,
        &GlobalTransform,
        Option<&SunCascades>,
    )>,
    mut unseen_for: Local<f32>,
) {
    let view = cameras.iter().find(|(mode, ..)| mode.0 == RtMode::Off);
    let size = settings.shadow_map_size as usize;
    if view.is_some() && maps.size != size {
        maps.size = size;
    }
    let seen = view.is_some_and(|(_, projection, camera)| {
        let picture = projection.compute_frustum(camera);
        let windows = windows.all();
        suns.iter()
            .any(|(_, _, sun, _)| sunlight_in_view(&picture, &windows, *sun.forward()))
    });
    *unseen_for = if seen {
        0.0
    } else {
        *unseen_for + time.delta_secs()
    };
    let on = view.is_some() && *unseen_for < SUN_LINGERS;
    let cascades = settings.shadow_cascades.clamp(1, 4);
    for (entity, mut sun, _, made) in &mut suns {
        if sun.shadow_maps_enabled != on {
            sun.shadow_maps_enabled = on;
        }
        if on && made != Some(&SunCascades(cascades)) {
            let config: CascadeShadowConfig = CascadeShadowConfigBuilder {
                num_cascades: cascades as usize,
                minimum_distance: 0.5,
                maximum_distance: SUN_SHADOW_DISTANCE,
                first_cascade_far_bound: if cascades > 1 {
                    FIRST_CASCADE
                } else {
                    SUN_SHADOW_DISTANCE
                },
                overlap_proportion: CASCADE_OVERLAP,
            }
            .build();
            commands
                .entity(entity)
                .insert((config, SunCascades(cascades)));
        }
    }
}

fn shadow_the_lamps(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<RenderSettings>,
    cameras: Query<(&LightingMode, &GlobalTransform, &LensFocus), With<GameCamera>>,
    mut maps: ResMut<PointLightShadowMap>,
    mut points: Query<(
        Entity,
        &mut PointLight,
        &GlobalTransform,
        &InheritedVisibility,
        Option<&mut ShadowRank>,
    )>,
    mut spots: Query<
        (
            Entity,
            &mut SpotLight,
            &GlobalTransform,
            &InheritedVisibility,
            Option<&mut ShadowRank>,
        ),
        Without<PointLight>,
    >,
) {
    let view = cameras.iter().find(|(mode, ..)| mode.0 == RtMode::Off);
    let count = view.map_or(0, |_| settings.shadowed_lights as usize);
    // Six faces per lamp: half the resolution of the sun is plenty.
    let size = (settings.shadow_map_size / 2).clamp(256, 1024) as usize;
    if view.is_some() && maps.size != size {
        maps.size = size;
    }
    let mut lamps = Vec::new();
    if let Some((_, camera, focus)) = view {
        let looks_at = camera.translation() + camera.forward() * focus.distance.clamp(5.0, 120.0);
        let keep = (-RANK_SPEED * time.delta_secs()).exp();
        let mut follow = |entity: Entity, now: f32, rank: Option<Mut<ShadowRank>>| match rank {
            Some(mut rank) => {
                rank.0 = now + (rank.0 - now) * keep;
                rank.0
            }
            None => {
                commands.entity(entity).insert(ShadowRank(0.0));
                0.0
            }
        };
        for (entity, light, place, visible, rank) in &mut points {
            let distance = place.translation().distance(looks_at);
            let now = if visible.get() {
                light_at(light.intensity, distance, light.range)
            } else {
                0.0
            };
            lamps.push(Candidate {
                entity,
                rank: follow(entity, now, rank),
                has: light.shadow_maps_enabled,
                all_around: true,
            });
        }
        for (entity, light, place, visible, rank) in &mut spots {
            let to_focus = looks_at - place.translation();
            let toward = place.forward().dot(to_focus.normalize_or_zero());
            // A cone that points elsewhere still matters, just less.
            let cone = if toward > light.outer_angle.cos() {
                1.0
            } else {
                0.25
            };
            let now = if visible.get() && light.outer_angle < WIDEST_CONE {
                cone * light_at(light.intensity, to_focus.length(), light.range)
            } else {
                0.0
            };
            lamps.push(Candidate {
                entity,
                rank: follow(entity, now, rank),
                has: light.shadow_maps_enabled,
                all_around: false,
            });
        }
    }
    let chosen = choose(lamps, count);
    for (entity, mut light, ..) in &mut points {
        let on = chosen.contains(&entity);
        if light.shadow_maps_enabled != on {
            light.shadow_maps_enabled = on;
        }
        // The bulb around the light must not swallow it.
        let near = (light.radius * 1.3).max(0.1);
        if on && light.shadow_map_near_z != near {
            light.shadow_map_near_z = near;
        }
    }
    for (entity, mut light, ..) in &mut spots {
        let on = chosen.contains(&entity);
        if light.shadow_maps_enabled != on {
            light.shadow_maps_enabled = on;
        }
        let near = (light.radius * 1.3).max(0.1);
        if on && light.shadow_map_near_z != near {
            light.shadow_map_near_z = near;
        }
    }
}

/// Light goes through glass, and out of a glowing bulb or the sky behind the window: neither may
/// cast a shadow, as in the ray traced modes.
fn light_passes(
    mut commands: Commands,
    materials: Res<Assets<StandardMaterial>>,
    new: Query<
        (Entity, &RaytracingMaterial3d),
        (Changed<RaytracingMaterial3d>, Without<NotShadowCaster>),
    >,
) {
    for (entity, material) in &new {
        let Some(material) = materials.get(&material.0) else {
            continue;
        };
        let solid = matches!(
            material.alpha_mode,
            AlphaMode::Opaque | AlphaMode::Mask(_) | AlphaMode::AlphaToCoverage
        );
        let glows = material.emissive.luminance() > GLOWS;
        if !solid || glows || material.specular_transmission > 0.0 {
            commands.entity(entity).insert(NotShadowCaster);
        }
    }
}

pub fn plugin(app: &mut App) {
    // Bevy works out what a shadow map shows in the same frame, and stops the game when the renderer
    // meets a sun that has shadows but no cascades yet. So this comes first, right after the mode.
    app.init_resource::<DirectionalLightShadowMap>()
        .init_resource::<PointLightShadowMap>()
        .add_systems(
            PostUpdate,
            (shadow_the_sun, shadow_the_lamps, light_passes)
                .after(apply_settings)
                .after(TransformSystems::Propagate)
                .before(SimulationLightSystems::UpdateBounds)
                .before(SimulationLightSystems::AssignLightsToClusters)
                .before(SimulationLightSystems::UpdateDirectionalLightCascades),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capabilities::RenderCapabilities;
    use crate::settings::QualityTier;

    fn entity(index: u32) -> Entity {
        Entity::from_raw_u32(index).unwrap()
    }

    fn headlight(index: u32, rank: f32, has: bool) -> Candidate {
        Candidate {
            entity: entity(index),
            rank,
            has,
            all_around: false,
        }
    }

    #[test]
    fn the_brightest_lamps_get_the_shadow_maps() {
        let lamps = vec![
            headlight(1, 50.0, false),
            headlight(2, 900.0, false),
            headlight(3, 0.5, false),
            headlight(4, 200.0, false),
        ];
        assert_eq!(choose(lamps.clone(), 2), [entity(2), entity(4)]);
        // The one that is all but dark gets none, even with maps to spare.
        assert_eq!(choose(lamps, 8).len(), 3);
    }

    #[test]
    fn two_equal_lamps_do_not_take_turns() {
        let lamps = |has_first: bool| {
            vec![
                headlight(1, 100.0, has_first),
                headlight(2, 110.0, !has_first),
            ]
        };
        assert_eq!(choose(lamps(true), 1), [entity(1)]);
        assert_eq!(choose(lamps(false), 1), [entity(2)]);
    }

    #[test]
    fn only_two_lamps_with_six_sides_get_shadow_maps() {
        let bulb = |index, rank| Candidate {
            all_around: true,
            ..headlight(index, rank, false)
        };
        let lamps = vec![
            bulb(1, 900.0),
            bulb(2, 800.0),
            bulb(3, 700.0),
            headlight(4, 20.0, false),
        ];
        assert_eq!(choose(lamps, 4), [entity(1), entity(2), entity(4)]);
    }

    /// A window high in a wall that looks along +z. The sun shines down through it.
    #[test]
    fn the_sun_only_matters_where_its_beam_can_be_seen() {
        let window = BakeWindow {
            center: Vec3::new(0.0, 100.0, -200.0),
            half_u: Vec3::X * 60.0,
            half_v: Vec3::Y * 60.0,
            inward: Vec3::Z,
            ..default()
        };
        let sunlight = Vec3::new(0.0, -0.7, 0.7).normalize();
        let sees = |at: Vec3, towards: Vec3, sunlight: Vec3| {
            let camera = Transform::from_translation(at).looking_to(towards, Vec3::Y);
            let picture = Projection::default().compute_frustum(&GlobalTransform::from(camera));
            sunlight_in_view(&picture, &[window], sunlight)
        };
        // From the far end of the room towards the window, and with the back to it.
        let far_end = Vec3::new(0.0, 10.0, 150.0);
        assert!(sees(far_end, Vec3::NEG_Z, sunlight));
        assert!(!sees(far_end, Vec3::Z, sunlight));
        // From the side.
        let beside = Vec3::new(200.0, 10.0, -100.0);
        assert!(sees(beside, Vec3::NEG_X, sunlight));
        assert!(!sees(beside, Vec3::X, sunlight));
        // In the middle of the patch on the floor it is always there.
        let within = Vec3::new(0.0, 5.0, -100.0);
        assert!(sees(within, Vec3::X, sunlight));
        // The sun on the other side of the house does not come in at all.
        assert!(!sees(far_end, Vec3::NEG_Z, -sunlight));
        // Without windows it comes from everywhere.
        let picture = Projection::default().compute_frustum(&GlobalTransform::IDENTITY);
        assert!(sunlight_in_view(&picture, &[], sunlight));
    }

    #[test]
    fn a_new_mode_decides_about_the_sun_before_bevy_lays_out_its_shadows() {
        #[derive(Resource, Default)]
        struct Shadowed(Option<bool>);

        // Stands where Bevy looks for suns with shadows.
        fn look(suns: Query<&DirectionalLight>, mut seen: ResMut<Shadowed>) {
            seen.0 = suns.single().ok().map(|sun| sun.shadow_maps_enabled);
        }

        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<Assets<StandardMaterial>>()
            .init_resource::<RenderCapabilities>()
            .init_resource::<Shadowed>()
            .insert_resource(RenderSettings::preset(QualityTier::Raster));
        plugin(&mut app);
        app.add_systems(
            PostUpdate,
            (
                apply_settings,
                look.in_set(SimulationLightSystems::UpdateDirectionalLightCascades),
            ),
        );
        app.world_mut().spawn(GameCamera);
        app.world_mut().spawn(DirectionalLight::default());
        app.update();
        assert_eq!(app.world().resource::<Shadowed>().0, Some(true));
    }

    #[test]
    fn the_sun_and_the_lamps_lose_their_maps_when_rays_take_over() {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins)
            .init_resource::<RenderSettings>()
            .init_resource::<Assets<StandardMaterial>>();
        plugin(&mut app);
        let settings = RenderSettings::preset(QualityTier::Raster);
        app.insert_resource(settings);
        let camera = app
            .world_mut()
            .spawn((
                GameCamera,
                LightingMode(RtMode::Off),
                GlobalTransform::default(),
            ))
            .id();
        let sun = app.world_mut().spawn(DirectionalLight::default()).id();
        let lamp = app
            .world_mut()
            .spawn((
                PointLight {
                    intensity: 5.0e7,
                    range: 500.0,
                    ..default()
                },
                GlobalTransform::from_xyz(0.0, 20.0, -20.0),
                ShadowRank(1000.0),
                InheritedVisibility::VISIBLE,
            ))
            .id();
        app.update();
        app.update();
        let on = |app: &App| {
            (
                app.world()
                    .get::<DirectionalLight>(sun)
                    .unwrap()
                    .shadow_maps_enabled,
                app.world()
                    .get::<PointLight>(lamp)
                    .unwrap()
                    .shadow_maps_enabled,
            )
        };
        assert_eq!(on(&app), (true, true));
        app.world_mut()
            .entity_mut(camera)
            .insert(LightingMode(RtMode::Full));
        app.update();
        assert_eq!(on(&app), (false, false));
    }
}
