//! Glue and oil on the floor: glossy, uneven blobs with a thick edge, and the fire on burning oil.

use super::dice::Dice;
use super::kit::{Fx, SparkBurst, daylight, shade, to_the_eye};
use super::lights::Flash;
use super::palette::*;
use asset_gen::prelude::*;
use bevy::prelude::*;
use client_base::state::{LoadPhase, WARM_UP_SPOT, WarmUpEntity};
use core_sim::prelude::*;
use render_rt::prelude::*;
use std::f32::consts::TAU;

/// Height of the liquid in the middle.
const DEPTH: f32 = 0.22;
/// Seconds a puddle takes to spread, and to dry up at the end.
const SPREADS: f32 = 0.35;
const DRIES: f32 = 1.5;
/// Different outlines to pick from.
const SHAPES: usize = 4;
/// Candela of each lamp over a burning puddle of eight units: in the dark, and in daylight.
const FIRE_GLOW: [f32; 2] = [7_000.0, 45_000.0];

/// The meshes, one unit in radius.
#[derive(Resource)]
struct Blobs(Vec<Handle<Mesh>>);

/// The visible part of a puddle.
#[derive(Component)]
struct Blob {
    age: f32,
    radius: f32,
}

/// A flat drop with an uneven outline. Radius about 1; the height is in units, so scale only x and z.
fn blob(dice: &mut Dice) -> MeshData {
    const RINGS: u32 = 9;
    const SPOKES: u32 = 72;
    let waves: Vec<(f32, f32, f32)> = (2..9)
        .map(|k| {
            let k = k as f32;
            (k, dice.range(0.0, TAU), dice.range(0.03, 0.16) / k.sqrt())
        })
        .collect();
    let outline = |angle: f32| {
        let wobble: f32 = waves
            .iter()
            .map(|(k, p, a)| a * (k * angle + p).sin())
            .sum();
        (0.90 + wobble).clamp(0.6, 1.12)
    };
    // Steep at the edge, flat in the middle, like every drop on varnish.
    let height = |share: f32| DEPTH * (1.0 - share.powi(5)).max(0.0).sqrt();
    let place = |ring: u32, spoke: u32| {
        let share = (ring as f32 / RINGS as f32).powf(0.6);
        let angle = spoke as f32 / SPOKES as f32 * TAU;
        let reach = share * outline(angle);
        Vec3::new(angle.cos() * reach, height(share), -angle.sin() * reach)
    };
    let mut mesh = MeshData::default();
    for ring in 0..=RINGS {
        for spoke in 0..=SPOKES {
            let at = place(ring, spoke);
            let step = 0.01;
            let share = (ring as f32 / RINGS as f32).powf(0.6);
            let slope = (height((share + step).min(1.0)) - height(share - step)) / (2.0 * step);
            let out = Vec3::new(at.x, 0.0, at.z).normalize_or_zero();
            // Slopes are those of a puddle five units wide.
            let normal = (Vec3::Y - out * slope / 5.0).normalize();
            mesh.vertex(at, normal, Vec2::new(at.x, at.z) * 5.0);
        }
    }
    let index = |ring: u32, spoke: u32| ring * (SPOKES + 1) + spoke;
    for ring in 0..RINGS {
        for spoke in 0..SPOKES {
            let (a, b) = (index(ring, spoke), index(ring, spoke + 1));
            let (c, d) = (index(ring + 1, spoke), index(ring + 1, spoke + 1));
            if ring > 0 {
                mesh.triangle(a, c, b);
            }
            mesh.triangle(b, c, d);
        }
    }
    mesh
}

fn look_of(liquid: GroundSurface) -> Surface {
    match liquid {
        GroundSurface::Oil => Surface::tinted(SurfaceKind::SodaLiquid, [30, 22, 16]),
        GroundSurface::Glue => Surface::tinted(SurfaceKind::BrickPlastic, [214, 203, 166]),
        _ => Surface::new(SurfaceKind::SodaLiquid),
    }
}

fn pour_shapes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    let mut dice = Dice::default();
    let shapes = (0..SHAPES)
        .map(|_| meshes.add(blob(&mut dice).mesh(SurfaceKind::SodaLiquid)))
        .collect();
    commands.insert_resource(Blobs(shapes));
}

/// Liquids have shaders of their own. One of each is drawn behind the loading screen, so that the
/// first splash does not stutter.
fn warm_up(mut commands: Commands, blobs: Res<Blobs>, mut surfaces: Surfaces) {
    for (i, liquid) in [GroundSurface::Oil, GroundSurface::Glue]
        .into_iter()
        .enumerate()
    {
        commands.spawn((
            visual(blobs.0[0].clone(), &surfaces.get(look_of(liquid))),
            Transform::from_translation(WARM_UP_SPOT + Vec3::X * i as f32 * 2.5),
            WarmUpEntity,
        ));
    }
}

/// Gives every new puddle something to look at.
fn pour(
    mut commands: Commands,
    blobs: Res<Blobs>,
    mut surfaces: Surfaces,
    mut fx: Fx,
    puddles: Query<(Entity, &GroundPatch, &Transform), Added<GroundPatch>>,
) {
    for (entity, patch, at) in &puddles {
        let shape = blobs.0[(fx.dice.unit() * SHAPES as f32) as usize % SHAPES].clone();
        let turn = fx.dice.range(0.0, TAU);
        commands
            .entity(entity)
            .insert_if_new(Visibility::default())
            .with_child((
                Blob {
                    age: 0.0,
                    radius: patch.radius,
                },
                visual(shape, &surfaces.get(look_of(patch.surface))),
                Transform::from_translation(Vec3::Y * 0.01)
                    .with_rotation(Quat::from_rotation_y(turn))
                    .with_scale(Vec3::new(0.05, 1.0, 0.05)),
            ));
        // Splashes around it stay a little longer than the puddle.
        for _ in 0..11 {
            let out = at.rotation * fx.dice.around(Vec3::Y);
            // Many drops, few blots, and the small ones fly furthest.
            let small = fx.dice.unit();
            let size = 0.18 + 0.75 * (1.0 - small).powi(3);
            let point = at.translation + out * patch.radius * (0.98 + 0.30 * small);
            let turn = fx.dice.range(0.0, TAU);
            fx.marks.add(Mark {
                tint: if patch.surface == GroundSurface::Oil {
                    LinearRgba::rgb(0.10, 0.08, 0.06)
                } else {
                    LinearRgba::rgb(0.90, 0.88, 0.80)
                },
                life: patch.time_left + 4.0,
                ..Mark::round(MarkKind::Splat, point, at.rotation * Vec3::Y, size, turn)
            });
        }
    }
}

/// Puddles spread quickly, dry up at the end, and burn if they are oil.
fn live(
    time: Res<Time<Virtual>>,
    mut fx: Fx,
    puddles: Query<(&GroundPatch, &GlobalTransform)>,
    mut blobs: Query<(&mut Blob, &mut Transform, &ChildOf)>,
) {
    let step = time.delta_secs();
    if step == 0.0 {
        return;
    }
    for (mut blob, mut at, parent) in &mut blobs {
        let Ok((patch, place)) = puddles.get(parent.parent()) else {
            continue;
        };
        blob.age += step;
        let spread = (blob.age / SPREADS).min(1.0);
        let dry = (patch.time_left / DRIES).clamp(0.0, 1.0);
        let size = blob.radius * (1.0 - (1.0 - spread).powi(3)) * dry.sqrt().max(0.02);
        at.scale = Vec3::new(size, dry.max(0.05), size);
        if patch.burning > 0.0 {
            burn(&mut fx, place, patch, step);
        }
    }
}

fn burn(fx: &mut Fx, place: &GlobalTransform, patch: &GroundPatch, step: f32) {
    let middle = place.translation();
    let spot = fx.spot(middle + Vec3::Y * 0.5);
    // It goes out slowly.
    let strength = (patch.burning / 0.8).min(1.0);
    let on_it = |fx: &mut Fx| {
        let out = fx.dice.around(Vec3::Y) * fx.dice.unit().sqrt() * patch.radius * 0.88;
        place.transform_point(out)
    };
    let area = (patch.radius / 8.0).powi(2);
    for _ in 0..fx.count(middle, 78.0 * area * strength * step) {
        let at = on_it(fx);
        let near = 1.0 - at.distance(middle) / patch.radius;
        let puff = Puff {
            look: PuffLook::Flame,
            position: at,
            velocity: Vec3::Y * fx.dice.range(3.0, 9.0) + fx.dice.ball() * 1.5,
            axis: Vec3::Y + fx.dice.ball() * 0.18,
            life: fx.dice.range(0.30, 0.65),
            size: [0.8, fx.dice.range(0.9, 1.5) + near],
            drag: 1.5,
            lift: 9.0,
            swirl: 0.5,
            opacity: 0.6,
            heat: fx.dice.range(0.8, 1.4),
            color: DARK_SMOKE,
            floor: spot.floor,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
    for _ in 0..fx.count(middle, 11.0 * area * strength * step) {
        let at = on_it(fx) + Vec3::Y * 3.0;
        let puff = Puff {
            position: at,
            velocity: Vec3::Y * fx.dice.range(8.0, 15.0) + fx.dice.ball() * 2.0,
            life: fx.dice.range(1.0, 1.9),
            size: [1.0, fx.dice.range(2.4, 3.6)],
            drag: 1.4,
            lift: 8.0,
            swirl: 2.4,
            spin: fx.dice.range(-0.8, 0.8),
            color: shade(DARK_SMOKE, 0.5),
            opacity: 0.20,
            light: spot.light,
            ..default()
        };
        fx.puff(puff);
    }
    for _ in 0..2 {
        let at = on_it(fx) * 0.5 + middle * 0.5 + Vec3::Y * 2.0;
        let flicker = fx.dice.range(0.75, 1.2);
        fx.flash(Flash {
            at,
            color: FIRE_LIGHT,
            candela: to_the_eye(FIRE_GLOW, daylight(spot.light)) * area * strength * flicker,
            radius: 1.6,
            life: 0.0,
        });
    }
    fx.spark_burst(
        spot,
        SparkBurst {
            count: 14.0 * strength * step,
            angle: 0.5,
            speed: [10.0, 30.0],
            life: [0.4, 1.0],
            size: 0.022,
            kelvin: 1900.0,
            nits: 30_000.0,
            ..default()
        },
    );
}

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, pour_shapes)
        .add_systems(OnEnter(LoadPhase::WarmUp), warm_up)
        .add_systems(
            PostUpdate,
            (pour, live)
                .chain()
                .before(super::lights::shine)
                .before(TransformSystems::Propagate),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blob_is_a_flat_closed_top() {
        let mesh = blob(&mut Dice::default());
        let (low, high) = mesh.bounds().expect("not empty");
        assert!(low.y >= -1e-4 && high.y <= DEPTH + 1e-4);
        assert!(high.x > 0.6 && high.x < 1.2);
        for t in mesh.indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.positions[t[i] as usize]);
            let normal = (b - a).cross(c - a);
            assert!(normal.y >= -1e-6, "a triangle faces down");
        }
    }
}
