//! A stage that plays every effect in a loop, to look at and to measure.
//!
//! `--scene viewer --model vfx` shows all acts in a grid, `--model vfx:cannon` a single one from about
//! where the game camera would be. `--model vfx:cars` is a grid of vehicles in trouble. With
//! `--fixed-step` a frame number is always the same moment.

mod acts;
mod puppets;

use super::dice::Dice;
use acts::ACTS;
use asset_gen::prelude::*;
use avian3d::prelude::*;
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::state::AppState;
use client_cars::viewer::{AddViewerScene, scene_details};
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use render_rt::prelude::*;
use std::f32::consts::TAU;

/// Distance between two acts in the grid.
const CELL: f32 = 34.0;
const COLUMNS: usize = 7;
/// Ticks until an act starts over, if it does not say otherwise.
const LOOP: u32 = 120;
/// Acts whose name ends like this play under a roof as high as the space under the bed.
const DARK: &str = "-dark";
const ROOF: f32 = 15.0;

/// One thing to look at.
struct Act {
    name: &'static str,
    ground: GroundSurface,
    play: Play,
}

#[derive(Clone, Copy)]
enum Play {
    /// Writes cues and throws things.
    Cues(fn(&mut Stage, u32)),
    /// A vehicle that acts.
    Puppet(&'static puppets::Role),
}

/// What an act can do. `origin` is the middle of its floor.
struct Stage<'a> {
    cues: Vec<FxCue>,
    shots: Vec<(Projectile, Transform, DemoShot)>,
    puddles: Vec<(GroundPatch, Transform, DemoPuddle)>,
    dice: &'a mut Dice,
    origin: Vec3,
    ground: GroundSurface,
}

/// A stand-in for a projectile that flies through the demo.
#[derive(Component)]
struct DemoShot {
    velocity: Vec3,
    gravity: f32,
    left: f32,
}

/// A puddle that dries by the clock of the stage.
#[derive(Component)]
struct DemoPuddle {
    /// It burns from the moment when this many seconds are left.
    ignites: f32,
}

const ME: SlotId = SlotId(0);

impl Stage<'_> {
    fn at(&self, x: f32, y: f32, z: f32) -> Vec3 {
        self.origin + Vec3::new(x, y, z)
    }

    fn cue(&mut self, cue: FxCue) {
        self.cues.push(cue);
    }

    fn boom(&mut self, at: Vec3, radius: f32) {
        self.cue(FxCue::Explosion {
            source: DamageSource::Hazard,
            point: at,
            radius,
        });
    }

    fn fire(&mut self, weapon: DamageSource, from: Vec3, toward: Vec3) {
        self.cue(FxCue::Fired {
            slot: ME,
            weapon,
            muzzle: from,
            direction: (toward - from).normalize(),
        });
    }

    fn hit(&mut self, weapon: DamageSource, point: Vec3, normal: Vec3, material: HitMaterial) {
        self.cue(FxCue::Impact {
            weapon,
            point,
            normal,
            material,
        });
    }

    fn throw(&mut self, kind: ProjectileKind, from: Vec3, velocity: Vec3, gravity: f32, life: f32) {
        self.shots.push((
            Projectile::new(kind, ME, 1.0),
            Transform::from_translation(from).looking_to(velocity, Vec3::Y),
            DemoShot {
                velocity,
                gravity,
                left: life,
            },
        ));
    }

    fn pour(&mut self, surface: GroundSurface, at: Vec3, radius: f32, seconds: f32, ignites: f32) {
        self.puddles.push((
            GroundPatch {
                surface,
                owner: ME,
                radius,
                time_left: seconds,
                burning: 0.0,
                lit_by: None,
            },
            Transform::from_translation(at),
            DemoPuddle { ignites },
        ));
    }

    /// The material the simulation would report for the floor here.
    fn material(&self) -> HitMaterial {
        match self.ground {
            GroundSurface::Carpet | GroundSurface::Fabric => HitMaterial::Soft,
            GroundSurface::PlasticTrack | GroundSurface::HardPlastic => HitMaterial::Plastic,
            _ => HitMaterial::Hard,
        }
    }
}

/// Acts on show and where.
#[derive(Resource, Default)]
struct Program {
    acts: Vec<(&'static Act, Vec3)>,
    tick: u32,
    dice: Dice,
}

fn look_of(ground: GroundSurface) -> SurfaceKind {
    use GroundSurface as G;
    match ground {
        G::Hardwood => SurfaceKind::Floorboards,
        G::Carpet => SurfaceKind::ShagRug,
        G::Fabric => SurfaceKind::Quilt,
        G::PlasticTrack | G::HardPlastic => SurfaceKind::ColorPlastic,
        G::Cardboard | G::Paper => SurfaceKind::Cardboard,
        G::Metal => SurfaceKind::BrushedSteel,
        _ => SurfaceKind::PaintedWood,
    }
}

#[derive(SystemParam)]
struct Builder<'w, 's> {
    commands: Commands<'w, 's>,
    meshes: ResMut<'w, Assets<Mesh>>,
    surfaces: Surfaces<'w>,
}

impl Builder<'_, '_> {
    fn slab(&mut self, half: Vec3, at: Vec3, ground: GroundSurface) {
        let kind = look_of(ground);
        let surface = self.surfaces.get(kind);
        let mesh = self.meshes.add(rounded_box(half, 0.2, 3).mesh(kind));
        self.commands.spawn((
            visual(mesh, &surface),
            Transform::from_translation(at),
            RigidBody::Static,
            Collider::cuboid(half.x * 2.0, half.y * 2.0, half.z * 2.0),
            ground,
            world_layers(),
        ));
    }
}

fn build(
    mut build: Builder,
    args: Res<Args>,
    mut program: ResMut<Program>,
    mut camera: Query<(&mut Transform, &mut LensFocus), With<GameCamera>>,
) {
    let wanted = scene_details(&args);
    let acts: Vec<&Act> = ACTS
        .iter()
        .chain(puppets::ACTS)
        .filter(|act| match act.play {
            _ if act.name == wanted => true,
            // From above there is only the roof to see.
            _ if act.name.ends_with(DARK) => false,
            Play::Puppet(_) => wanted == "cars",
            Play::Cues(_) => wanted.is_empty(),
        })
        .collect();
    if acts.is_empty() {
        let names: Vec<_> = ACTS
            .iter()
            .chain(puppets::ACTS)
            .map(|act| act.name)
            .collect();
        error!("no such act; there are {}", names.join(", "));
    }
    let single = acts.len() == 1;
    let rows = acts.len().div_ceil(COLUMNS);
    for (i, act) in acts.into_iter().enumerate() {
        let origin = if single {
            Vec3::ZERO
        } else {
            Vec3::new((i % COLUMNS) as f32, 0.0, (i / COLUMNS) as f32) * CELL
        };
        let floor = if single { CELL * 1.6 } else { CELL };
        build.slab(
            Vec3::new(floor * 0.5 - 0.2, 1.0, floor * 0.5 - 0.2),
            origin - Vec3::Y,
            act.ground,
        );
        if act.name.starts_with("hits-") || ["gatling", "rail", "torch-wall"].contains(&act.name) {
            build.slab(
                Vec3::new(14.0, 4.0, 1.0),
                origin + Vec3::new(0.0, 4.0, -8.0),
                act.ground,
            );
        }
        if act.name.ends_with(DARK) {
            build.slab(
                Vec3::new(floor * 0.5, 0.5, floor * 0.5),
                origin + Vec3::Y * ROOF,
                GroundSurface::Hardwood,
            );
        }
        if let Play::Puppet(role) = act.play {
            puppets::enter(&mut build.commands, role, origin, act.ground, i as u8);
        }
        program.acts.push((act, origin));
    }

    build.commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.93, 0.82),
            illuminance: 14_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        // From behind the camera's shoulder, so that the walls are lit.
        Transform::default().looking_to(Vec3::new(-0.52, -0.62, -0.58), Vec3::Y),
    ));
    // The light of the room: soft, from above.
    let sky = build.surfaces.get(SurfaceKind::LampShade);
    let middle = Vec3::new((COLUMNS as f32 - 1.0) / 2.0, 0.0, (rows as f32 - 1.0) / 2.0) * CELL;
    let middle = if single { Vec3::ZERO } else { middle };
    let half = if single {
        Vec3::new(40.0, 0.5, 40.0)
    } else {
        Vec3::new(130.0, 0.5, 90.0)
    };
    let mesh = build
        .meshes
        .add(rounded_box(half, 0.2, 2).mesh(SurfaceKind::LampShade));
    build.commands.spawn((
        visual(mesh, &sky),
        // Off to the side, so that it does not stand in the sun.
        Transform::from_translation(middle + Vec3::new(-110.0, 120.0, -150.0))
            .with_rotation(Quat::from_rotation_x(0.9)),
    ));

    if let (None, Ok((mut eye, mut lens))) = (&args.camera, camera.single_mut()) {
        let (from, to) = if single {
            (Vec3::new(-8.0, 9.0, 23.0), Vec3::new(0.0, 2.2, 0.0))
        } else {
            (middle + Vec3::new(0.0, 150.0, 105.0), middle)
        };
        *eye = Transform::from_translation(from).looking_at(to, Vec3::Y);
        lens.distance = from.distance(to);
        lens.strength = 0.0;
    }
}

fn act(mut commands: Commands, mut cues: MessageWriter<FxCue>, mut program: ResMut<Program>) {
    let program = &mut *program;
    let tick = program.tick;
    program.tick += 1;
    for (index, (act, origin)) in program.acts.iter().enumerate() {
        // Neighbours do not go off at the same moment.
        let shift = if program.acts.len() == 1 {
            0
        } else {
            index as u32 * 7
        };
        let mut stage = Stage {
            cues: Vec::new(),
            shots: Vec::new(),
            puddles: Vec::new(),
            dice: &mut program.dice,
            origin: *origin,
            ground: act.ground,
        };
        if let Play::Cues(play) = act.play {
            play(&mut stage, (tick + shift) % LOOP);
        }
        cues.write_batch(stage.cues);
        for shot in stage.shots {
            commands.spawn(shot);
        }
        for puddle in stage.puddles {
            commands.spawn(puddle);
        }
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time>,
    mut shots: Query<(Entity, &mut DemoShot, &mut Transform)>,
) {
    let step = time.delta_secs();
    for (entity, mut shot, mut at) in &mut shots {
        shot.velocity.y -= shot.gravity * step;
        at.translation += shot.velocity * step;
        at.rotate_local_y(TAU * step);
        shot.left -= step;
        if shot.left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn dry(
    mut commands: Commands,
    time: Res<Time>,
    mut puddles: Query<(Entity, &DemoPuddle, &mut GroundPatch)>,
) {
    let step = time.delta_secs();
    for (entity, puddle, mut patch) in &mut puddles {
        patch.time_left -= step;
        if patch.time_left < puddle.ignites {
            patch.burning = patch.time_left;
        }
        if patch.time_left <= 0.0 {
            commands.entity(entity).despawn();
        }
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Program>()
        .add_viewer_scene("vfx", build)
        .add_systems(
            FixedUpdate,
            (act, fly, dry, puppets::perform)
                .chain()
                .run_if(in_state(AppState::Viewer)),
        );
}
