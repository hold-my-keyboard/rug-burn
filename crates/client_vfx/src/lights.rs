//! Lamps that go off for a few frames: muzzle flashes, explosions, fire.
//!
//! The lamps are a fixed set that always exists. Ray-traced lighting keeps a memory of every light
//! source; lamps that come and go every few frames would upset it, lamps that change their
//! brightness do not.

use super::kit::to_the_eye;
use bevy::prelude::*;
use render_rt::prelude::GameCamera;
use render_rt::volumetrics::HazeShare;

/// Number of lamps. More flashes than this at once: the brightest and nearest win.
const LAMPS: usize = 20;
/// The range of a lamp is where its light falls below this many lux: in the dark, and in daylight.
const LOST: [f32; 2] = [15.0, 60.0];
/// Most light that one flash may throw at the camera, in lux: in the dark, and in daylight. What
/// stands right beside a blast near the camera is then as bright as in the sun, instead of the whole
/// picture being white.
const MOST: [f32; 2] = [60.0, 600.0];
/// Flashes closer to the camera than this are treated as if they were this far away.
const NEAREST: f32 = 6.0;
/// Share of a flash that shows in the dust in the air. With all of it a blast next to the car filled
/// the whole picture with milk for a tenth of a second.
const HAZE: f32 = 0.25;

/// Light for a moment.
#[derive(Clone, Copy, Debug)]
pub struct Flash {
    pub at: Vec3,
    pub color: LinearRgba,
    /// Candela at its brightest. The light on a surface is this divided by the squared distance: a
    /// flash of 100,000 is as bright as the sun through the window at 2.7 units.
    pub candela: f32,
    /// Size of the glowing thing, softens shadows.
    pub radius: f32,
    /// Seconds. 0 is exactly one frame: call again every frame for a light that stays.
    pub life: f32,
}

impl Default for Flash {
    fn default() -> Self {
        Self {
            at: Vec3::ZERO,
            color: LinearRgba::rgb(1.0, 0.72, 0.42),
            candela: 100_000.0,
            radius: 0.3,
            life: 0.05,
        }
    }
}

#[derive(Clone, Copy)]
struct Burning {
    flash: Flash,
    age: f32,
    /// The lamp it uses. Kept as long as it burns, so no light jumps from lamp to lamp.
    lamp: Option<usize>,
}

#[derive(Resource)]
pub struct Flashes {
    burning: Vec<Burning>,
    /// How bright it is where the player looks: 0 under a bed, 1 in the sun. The eye is used to that,
    /// so a flash in the dark has to be weaker. See [`super::kit::daylight`].
    pub daylight: f32,
}

impl Default for Flashes {
    fn default() -> Self {
        Self {
            burning: Vec::new(),
            daylight: 1.0,
        }
    }
}

impl Flashes {
    pub fn add(&mut self, flash: Flash) {
        self.burning.push(Burning {
            flash,
            age: 0.0,
            lamp: None,
        });
    }
}

/// One lamp of the pool.
#[derive(Component)]
pub struct Lamp;

/// The whole pool.
#[derive(Resource)]
pub struct Lamps(Vec<Entity>);

fn hang_up(mut commands: Commands) {
    let lamps = (0..LAMPS)
        .map(|i| {
            commands
                .spawn((
                    Lamp,
                    Name::new(format!("flash {i}")),
                    PointLight {
                        intensity: 0.0,
                        range: 1.0,
                        shadow_maps_enabled: false,
                        ..default()
                    },
                    HazeShare(HAZE),
                    // Out of the way while it is dark.
                    Transform::from_xyz(0.0, -500.0, 0.0),
                ))
                .id()
        })
        .collect();
    commands.insert_resource(Lamps(lamps));
}

/// Brightness over the life of a flash: full at once, then falling off quickly.
fn brightness(share: f32) -> f32 {
    (1.0 - share.clamp(0.0, 1.0)).powi(2)
}

/// What is left of a flash at this squared distance from the camera.
fn bearable(candela: f32, distance_squared: f32, daylight: f32) -> f32 {
    candela.min(to_the_eye(MOST, daylight) * distance_squared.max(NEAREST * NEAREST))
}

/// Gives every flash a lamp and dims it.
pub fn shine(
    time: Res<Time<Virtual>>,
    lamps: Res<Lamps>,
    mut flashes: ResMut<Flashes>,
    camera: Query<&GlobalTransform, With<GameCamera>>,
    mut lights: Query<(&mut PointLight, &mut Transform), With<Lamp>>,
) {
    let eye = camera.iter().next().map(GlobalTransform::translation);
    let daylight = flashes.daylight;
    let burning = &mut flashes.burning;
    let far = |b: &Burning| eye.map(|eye| b.flash.at.distance_squared(eye));
    let weight = |b: &Burning| {
        let bonus = if b.lamp.is_some() { 2.0 } else { 1.0 };
        b.flash.candela * bonus / (900.0 + far(b).unwrap_or(0.0))
    };
    burning.sort_unstable_by(|a, b| weight(b).total_cmp(&weight(a)));
    burning.truncate(LAMPS);
    let mut free: Vec<usize> = (0..LAMPS)
        .filter(|i| burning.iter().all(|b| b.lamp != Some(*i)))
        .collect();
    for b in burning.iter_mut() {
        if b.lamp.is_none() {
            b.lamp = free.pop();
        }
    }

    for (index, entity) in lamps.0.iter().enumerate() {
        let Ok((mut light, mut at)) = lights.get_mut(*entity) else {
            continue;
        };
        let Some(b) = burning.iter().find(|b| b.lamp == Some(index)) else {
            if light.intensity != 0.0 {
                light.intensity = 0.0;
                at.translation = Vec3::new(0.0, -500.0, 0.0);
            }
            continue;
        };
        let most = far(b).map_or(b.flash.candela, |far| {
            bearable(b.flash.candela, far, daylight)
        });
        let candela = most * brightness(b.age / b.flash.life.max(1e-3));
        light.intensity = candela * 4.0 * std::f32::consts::PI;
        light.color = b.flash.color.with_alpha(1.0).into();
        light.radius = b.flash.radius;
        light.range = (candela / to_the_eye(LOST, daylight))
            .sqrt()
            .clamp(5.0, 260.0);
        at.translation = b.flash.at;
    }

    let step = time.delta_secs();
    burning.retain_mut(|b| {
        b.age += step.max(1e-5);
        b.age < b.flash.life
    });
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Flashes>()
        .add_systems(Startup, hang_up)
        .add_systems(PostUpdate, shine.before(TransformSystems::Propagate));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins).add_plugins(plugin);
        app.update();
        app
    }

    fn lit(app: &mut App) -> Vec<f32> {
        let mut lights = app.world_mut().query::<&PointLight>();
        lights
            .iter(app.world())
            .map(|l| l.intensity)
            .filter(|i| *i > 0.0)
            .collect()
    }

    #[test]
    fn a_flash_lights_a_lamp_and_goes_out() {
        let mut app = world();
        app.world_mut().resource_mut::<Flashes>().add(Flash {
            life: 0.0,
            ..default()
        });
        app.update();
        assert_eq!(lit(&mut app).len(), 1);
        app.update();
        assert!(lit(&mut app).is_empty());
    }

    #[test]
    fn a_blast_at_the_camera_does_not_whiten_the_room() {
        // A car goes up ten units in front of the lens. Three units beside it: how many lux?
        let beside = |daylight| bearable(2_430_000.0, 100.0, daylight) / 9.0;
        // The sun on the floor of the room has 8000.
        assert!(beside(1.0) < 8_000.0 && beside(1.0) > 4_000.0);
        assert!(beside(0.0) < 1_000.0 && beside(0.0) > 300.0);
        // Standing in it is not worse, and across the room nothing is taken away.
        assert_eq!(
            bearable(2_430_000.0, 0.0, 1.0),
            bearable(2_430_000.0, 36.0, 1.0)
        );
        assert_eq!(bearable(2_430_000.0, 10_000.0, 1.0), 2_430_000.0);
    }

    #[test]
    fn a_hundred_flashes_share_the_lamps() {
        let mut app = world();
        for i in 0..100 {
            app.world_mut().resource_mut::<Flashes>().add(Flash {
                candela: 1000.0 * (i + 1) as f32,
                life: 1.0,
                ..default()
            });
        }
        app.update();
        let lit = lit(&mut app);
        assert_eq!(lit.len(), LAMPS);
        let dimmest = lit.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(
            dimmest > 75_000.0 * 4.0 * std::f32::consts::PI,
            "the brightest win"
        );
        let mut count = app.world_mut().query::<&PointLight>();
        assert_eq!(count.iter(app.world()).count(), LAMPS);
    }
}
