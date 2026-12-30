//! Puts the workbench on the stage. The meshes are made once, in the background, when the game
//! starts; the first visit uploads them, later visits only spawn them.

use super::Cue;
use super::draft::Draft;
use super::parts::Slot;
use crate::flow::Curtain;
use crate::state::AppState;
use asset_gen::garage as bench;
use asset_gen::prelude::*;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Name of the hold on the curtain while the bench is being built.
const HOLD: &str = "garage";
/// The desk lamp: a warm 15 W bulb, in the lumens of this world (see the renderer's notes). It fills
/// the side of the car the sun does not reach, at about a quarter of the sun.
pub(super) const LAMP_LUMENS: f32 = 1_500.0 * 10_000.0;
/// The colours of the sky, in nits: the afternoon of the bedroom, seen from a yard. A sky as bright as
/// over there would light the car from everywhere, and all its edges would look soft.
const SKY: SkyPortal = SkyPortal {
    half_size: Vec2::ONE,
    zenith: LinearRgba::rgb(2_900.0, 4_600.0, 8_100.0),
    horizon: LinearRgba::rgb(10_500.0, 10_200.0, 9_900.0),
    ground: LinearRgba::rgb(4_300.0, 3_800.0, 2_900.0),
};
/// Where the cores wait that are not in use, on the mat.
const PARKED: [Vec3; 3] = [
    Vec3::new(20.9, bench::MAT_TOP, -0.6),
    Vec3::new(21.3, bench::MAT_TOP, 5.2),
    Vec3::new(20.9, bench::MAT_TOP, 11.4),
];
/// Seconds a core takes from its place to the pad.
const HOP: f32 = 0.34;

/// Everything of the set hangs under this entity. Its space is that of [`asset_gen::garage`].
#[derive(Component)]
pub struct Bench;

/// The platter. The car is its child.
#[derive(Component)]
pub struct Turntable;

/// Marker on the workbench desk lamp spotlight for beat-synced pulse modulation.
#[derive(Component)]
pub(super) struct DeskLamp;

/// One of the three cores on the bench.
#[derive(Component)]
struct CoreModel {
    core: PowerCore,
    from: Vec3,
    to: Vec3,
    /// 0 = at `from`, 1 = at `to`.
    way: f32,
}

type Shapes = Vec<(&'static str, Mesh, Surface)>;
type Visuals = Vec<(&'static str, Handle<Mesh>, SurfaceHandle)>;

/// Set, turntable and the three cores, in this order.
type Stock<T> = [T; 5];

#[derive(Resource)]
enum Workshop {
    Building(Task<Stock<Shapes>>),
    Ready(Box<Stock<Visuals>>),
}

fn build() -> Stock<Shapes> {
    let shapes = |piece: Piece| -> Shapes {
        piece
            .parts
            .into_iter()
            .map(|p| {
                let mesh = p.mesh.transformed(p.transform).mesh(p.surface.kind);
                (p.name, mesh, p.surface)
            })
            .collect()
    };
    let [a, b, c] = PowerCore::ALL.map(|core| shapes(bench::core(core)));
    [shapes(bench::scene()), shapes(bench::turntable()), a, b, c]
}

fn start(mut commands: Commands) {
    let task = AsyncComputeTaskPool::get().spawn(async { build() });
    commands.insert_resource(Workshop::Building(task));
}

fn hold_curtain(mut curtain: ResMut<Curtain>) {
    curtain.hold(HOLD);
}

/// Hangs the meshes under the entities of the stage as soon as they are there.
fn furnish(
    mut commands: Commands,
    mut workshop: ResMut<Workshop>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Surfaces,
    mut curtain: ResMut<Curtain>,
    draft: Res<Draft>,
    benches: Query<Entity, Added<Bench>>,
    tables: Query<Entity, With<Turntable>>,
    mut waiting: Local<Option<Entity>>,
) {
    if let Some(bench) = benches.iter().next() {
        *waiting = Some(bench);
    }
    let Some(bench) = *waiting else {
        return;
    };
    if let Workshop::Building(task) = &mut *workshop {
        let Some(stock) = block_on(poll_once(task)) else {
            return;
        };
        let lacquer = bench::lacquer();
        let ready = stock.map(|shapes| {
            shapes
                .into_iter()
                .map(|(name, mesh, surface)| {
                    // Only the platter is painted; everything else is a plain surface.
                    let look =
                        surfaces.paint(surface, &lacquer, Vec3::splat(bench::TABLE_RADIUS * 2.0));
                    (name, meshes.add(mesh), look)
                })
                .collect()
        });
        *workshop = Workshop::Ready(Box::new(ready));
    }
    let Workshop::Ready(stock) = &*workshop else {
        return;
    };
    *waiting = None;
    curtain.release(HOLD);
    let [set, table, cores @ ..] = &**stock;
    let show = |parent: &mut ChildSpawnerCommands, visuals: &Visuals| {
        for (name, mesh, surface) in visuals {
            parent.spawn((Name::new(*name), visual(mesh.clone(), surface)));
        }
    };
    let Ok(mut bench) = commands.get_entity(bench) else {
        // Left again before it was ready.
        return;
    };
    bench.with_children(|bench| {
        show(bench, set);
        daylight(bench);
        lamp(bench);
        for (core, visuals) in PowerCore::ALL.into_iter().zip(cores) {
            let place = place_of(core, draft.build().core);
            bench
                .spawn((
                    Name::new(format!("{core:?}")),
                    CoreModel {
                        core,
                        from: place,
                        to: place,
                        way: 1.0,
                    },
                    Transform::from_translation(place)
                        .with_rotation(Quat::from_rotation_y(turn_of(core))),
                    Visibility::default(),
                ))
                .with_children(|parent| show(parent, visuals));
        }
    });
    for entity in &tables {
        commands
            .entity(entity)
            .with_children(|parent| show(parent, table));
    }
}

/// The sky in the window. The sun, which is the bedroom's, comes in here too.
fn daylight(bench: &mut ChildSpawnerCommands) {
    let window = bench::WINDOW;
    let at = window.center + Vec3::X * bench::WINDOW_OUTSIDE;
    bench.spawn((
        Name::new("Daylight"),
        SkyPortal {
            half_size: window.half,
            ..SKY
        },
        Transform::from_translation(at).looking_to(Vec3::NEG_X, Vec3::Y),
    ));
}

fn lamp(bench: &mut ChildSpawnerCommands) {
    let aim = (bench::LAMP_TARGET - bench::LAMP_HEAD).normalize();
    bench.spawn((
        Name::new("Desk lamp"),
        DeskLamp,
        SpotLight {
            color: Color::srgb(1.0, 0.80, 0.56),
            intensity: LAMP_LUMENS,
            range: 160.0,
            radius: 1.4,
            inner_angle: 0.55,
            outer_angle: 0.95,
            shadow_maps_enabled: false,
            ..default()
        },
        // The middle of the bulb, a little inside the shade.
        Transform::from_translation(bench::LAMP_HEAD - aim * 2.8).looking_to(aim, Vec3::Y),
    ));
}

/// The chosen core stands on the pad, the others wait beside it.
fn place_of(core: PowerCore, chosen: PowerCore) -> Vec3 {
    if core == chosen {
        bench::CORE_PAD
    } else {
        let index = PowerCore::ALL.iter().position(|c| *c == core);
        PARKED[index.unwrap_or(0) % PARKED.len()]
    }
}

/// Every core shows its best side.
fn turn_of(core: PowerCore) -> f32 {
    match core {
        PowerCore::HighRevBrushless => -0.5,
        PowerCore::TwinMotorTorque => 0.5,
        PowerCore::NitroCapacitor => -0.25,
    }
}

/// Cores hop to the pad and back when another one is chosen.
fn move_cores(
    time: Res<Time<Real>>,
    draft: Res<Draft>,
    mut cores: Query<(&mut CoreModel, &mut Transform)>,
    mut cues: MessageWriter<Cue>,
) {
    for (mut model, mut at) in &mut cores {
        let goal = place_of(model.core, draft.build().core);
        if goal != model.to {
            model.from = at.translation;
            model.to = goal;
            model.way = 0.0;
        }
        if model.way < 1.0 {
            model.way = (model.way + time.delta_secs().min(0.05) / HOP).min(1.0);
            let t = model.way;
            let flat = t * t * (3.0 - 2.0 * t);
            let rise = 4.0 * t * (1.0 - t) * 3.2;
            at.translation = model.from.lerp(model.to, flat) + Vec3::Y * rise;
            if model.way >= 1.0 && model.core == draft.build().core {
                cues.write(Cue::PartLanded(Slot::Core));
            }
        }
    }
}

fn animate_lamp(
    choreo: Option<Res<super::choreography::ChoreographyState>>,
    mut lamps: Query<&mut SpotLight, With<DeskLamp>>,
) {
    let factor = choreo
        .as_deref()
        .filter(|c| c.playback_active)
        .map_or(1.0, |c| c.lamp_factor)
        .clamp(
            super::choreography::LAMP_FACTOR_MIN,
            super::choreography::LAMP_FACTOR_MAX,
        );
    let target = LAMP_LUMENS * factor;
    for mut light in &mut lamps {
        if (light.intensity - target).abs() > 1.0 {
            light.intensity = target;
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(Startup, start)
        .add_systems(OnEnter(AppState::Garage), hold_curtain)
        .add_systems(
            Update,
            (
                (furnish, move_cores).chain(),
                animate_lamp.after(super::choreography::ChoreographySet),
            )
                .run_if(super::open),
        );
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::ecs::system::RunSystemOnce;

    #[test]
    fn desk_lamp_modulates_within_bounds_and_restores_on_inactive() {
        let mut world = World::new();
        let lamp = world
            .spawn((
                DeskLamp,
                SpotLight {
                    intensity: LAMP_LUMENS,
                    ..default()
                },
            ))
            .id();

        let mut state = super::super::choreography::ChoreographyState::default();
        state.playback_active = true;
        state.lamp_factor = 2.5;
        world.insert_resource(state);
        world
            .run_system_once(animate_lamp)
            .expect("animate_lamp runs");
        let pulsed = world.get::<SpotLight>(lamp).expect("lamp exists").intensity;
        assert!((pulsed - LAMP_LUMENS * super::super::choreography::LAMP_FACTOR_MAX).abs() < 1e-2);

        world
            .resource_mut::<super::super::choreography::ChoreographyState>()
            .playback_active = false;
        world
            .run_system_once(animate_lamp)
            .expect("animate_lamp runs");
        let restored = world.get::<SpotLight>(lamp).expect("lamp exists").intensity;
        assert!((restored - LAMP_LUMENS).abs() < 1e-2);
    }
}
