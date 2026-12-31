//! What goes on in the room by itself: motes in the sunbeam, fluff under the bed, the wind of the
//! fan, booster pads, and the little lamps around the capture zone.

use super::kit::{Fx, daylight, shade};
use asset_gen::prelude::*;
use bevy::prelude::*;
use core_sim::arena::{ArenaClock, ArenaInfo, Volume, VolumeEffect};
use core_sim::layers::ground_filter;
use core_sim::modes::{GameMode, MatchConfig, MatchPhase, MatchState, TEAM_COLORS};
use core_sim::prelude::*;
use render_rt::prelude::*;
use std::f32::consts::TAU;

/// The air is filled this far around the camera.
const AIR_REACH: f32 = 46.0;
/// Places looked at per second. Only those in the sun or under a bed get something.
const AIR_RATE: f32 = 60.0;
/// Below this share of the room's light a place counts as the dusty dark under furniture.
const UNDER_ROOF: f32 = 0.7;
/// How far in front of the camera the light is looked at that the player is used to: well on the way to
/// the own car. Further on, the line of sight may already be below the floor.
const LOOK_AHEAD: f32 = 7.0;
/// How quickly the eye gets used to the light there, per second.
const ADAPTS: f32 = 1.5;
/// Further away than this, wind and pads are left alone.
const SEEN: f32 = 170.0;
/// Lamps around the zone. The gaps stay about the same for every size of zone.
const LAMP_SPACING: f32 = 3.4;
const MOST_LAMPS: usize = 72;

/// Dust that hangs in the air shows where the sun shines, and rolls about under the bed.
fn air(
    time: Res<Time<Virtual>>,
    settings: Res<RenderSettings>,
    cameras: Query<&GlobalTransform, With<GameCamera>>,
    mut fx: Fx,
) {
    let step = time.delta_secs().min(0.1);
    let Some(camera) = cameras.iter().next().filter(|_| step > 0.0) else {
        return;
    };
    let eye = camera.translation();
    let ahead = *camera.forward();
    let bright = daylight(fx.light_at(eye + ahead * LOOK_AHEAD));
    let known = fx.flashes.daylight;
    fx.flashes.daylight = known + (bright - known) * (ADAPTS * step).min(1.0);

    let middle = eye + ahead * AIR_REACH * 0.6;
    for _ in 0..fx.count(eye, AIR_RATE * step) {
        let at = middle + fx.dice.ball() * AIR_REACH;
        let light = fx.light_at(at);
        let drift = fx.dice.ball() * Vec3::new(1.6, 0.7, 1.6);
        if light[0] > 0.0 {
            // The light in the air (`render_rt::volumetrics`) brings its own specks.
            if settings.volumetrics {
                continue;
            }
            let size = fx.dice.range(0.025, 0.07);
            let puff = Puff {
                look: PuffLook::Mote,
                position: at,
                velocity: drift,
                life: fx.dice.range(3.0, 7.0),
                size: [size, size],
                drag: 0.05,
                swirl: 3.0,
                color: LinearRgba::rgb(0.85, 0.80, 0.72),
                light,
                ..default()
            };
            fx.puff(puff);
        } else if light[1] < UNDER_ROOF && fx.dice.chance(0.3) {
            let size = fx.dice.range(0.05, 0.14);
            let spot = fx.spot(at);
            let puff = Puff {
                look: PuffLook::Fibre,
                position: at,
                velocity: drift,
                life: fx.dice.range(4.0, 8.0),
                size: [size, size],
                drag: 0.05,
                lift: -0.12,
                swirl: 4.0,
                spin: fx.dice.range(-0.6, 0.6),
                color: LinearRgba::rgb(0.34, 0.33, 0.33),
                floor: spot.floor,
                light: spot.light,
                ..default()
            };
            fx.puff(puff);
        }
    }
}

/// Wind carries dust along; pads shoot light in the direction in which they throw.
fn volumes(
    time: Res<Time<Virtual>>,
    clock: Res<ArenaClock>,
    volumes: Query<(&Volume, &GlobalTransform)>,
    mut fx: Fx,
) {
    let step = time.delta_secs().min(0.1);
    if step == 0.0 {
        return;
    }
    for (volume, at) in &volumes {
        if fx.particles.distance(at.translation()) > SEEN {
            continue;
        }
        let (_, rotation, origin) = at.to_scale_rotation_translation();
        let half = volume.half;
        match volume.effect {
            VolumeEffect::Wind {
                strength,
                sway,
                period,
            } => {
                let swing = (clock.0 / period.max(0.1) * TAU).sin() * sway;
                let along = rotation * Quat::from_rotation_y(swing) * Vec3::NEG_Z;
                for _ in 0..fx.count(origin, 26.0 * step) {
                    let near = fx.dice.range(-0.2, 1.0);
                    let from = Vec3::new(
                        fx.dice.range(-0.7, 0.7) * half.x,
                        fx.dice.range(-0.8, 0.8) * half.y,
                        near * half.z,
                    );
                    let puff = Puff {
                        look: PuffLook::Smoke,
                        position: origin + rotation * from,
                        velocity: along * strength.min(90.0) * fx.dice.range(0.7, 1.2),
                        life: fx.dice.range(0.4, 0.9),
                        size: [0.5, fx.dice.range(1.2, 2.6)],
                        drag: 0.8,
                        swirl: 1.4,
                        spin: fx.dice.range(-1.0, 1.0),
                        color: LinearRgba::rgb(0.72, 0.70, 0.68),
                        opacity: 0.05,
                        ..default()
                    };
                    fx.puff(puff);
                }
            }
            VolumeEffect::Booster { .. } => {
                let along = rotation * Vec3::NEG_Z;
                for _ in 0..fx.count(origin, 34.0 * step) {
                    let from = Vec3::new(
                        fx.dice.range(-0.9, 0.9) * half.x,
                        -half.y + fx.dice.range(0.15, 0.7),
                        fx.dice.range(-0.3, 0.95) * half.z,
                    );
                    let life = fx.dice.range(0.22, 0.45);
                    let nits = fx.dice.range(4_000.0, 15_000.0);
                    fx.spark(Spark {
                        position: origin + rotation * from,
                        velocity: along * half.z * 1.6 / life,
                        life,
                        size: [0.05, 0.02],
                        drag: 0.0,
                        lift: 0.0,
                        stretch: 0.05,
                        color: shade(LinearRgba::rgb(0.12, 0.70, 1.0), nits),
                        fade: 1.2,
                        ..default()
                    });
                }
            }
            VolumeEffect::Drag { .. } => {}
        }
    }
}

/// One of the lamps on the floor around the zone. Its number, from 0 to 1 around the circle.
#[derive(Component)]
struct ZoneLamp(f32);

/// What the lamps show right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ZoneSign {
    zone: u8,
    color: [u8; 3],
}

/// Colour of a zone that belongs to nobody, and of one that is fought over.
const FREE: [u8; 3] = [255, 214, 130];
const CONTESTED: [u8; 3] = [255, 40, 26];

/// Builds the ring of lamps when the zone moves, and gives them its owner's colour.
fn zone_lamps(
    mut commands: Commands,
    (config, state, arena): (
        Option<Res<MatchConfig>>,
        Option<Res<MatchState>>,
        Option<Res<ArenaInfo>>,
    ),
    mut shown: Local<Option<ZoneSign>>,
    mut shape: Local<Option<Handle<Mesh>>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Surfaces,
    lamps: Query<Entity, With<ZoneLamp>>,
    cars: Query<(&Vehicle, &Loadout)>,
    fx: Fx,
) {
    let sign = config.zip(state).and_then(|(config, state)| {
        let on = config.mode == GameMode::KingOfTheDresser
            && matches!(state.phase, MatchPhase::Countdown | MatchPhase::Live);
        on.then(|| ZoneSign {
            zone: state.zone,
            color: zone_color(&state, &cars),
        })
    });
    // A new match throws the lamps away with the level; then they are made again.
    if *shown == sign && (sign.is_none() || !lamps.is_empty()) {
        return;
    }
    let moved = shown.map(|s| s.zone) != sign.map(|s| s.zone) || lamps.is_empty();
    *shown = sign;
    if moved {
        for lamp in &lamps {
            commands.entity(lamp).despawn();
        }
    }
    let Some(sign) = sign else { return };
    let surface = surfaces.get(Surface::tinted(SurfaceKind::ColorGlow, sign.color));
    if !moved {
        for lamp in &lamps {
            commands.entity(lamp).insert(coat(&surface));
        }
        return;
    }
    let Some(spot) = arena
        .as_ref()
        .and_then(|a| a.zones.get(usize::from(sign.zone)))
    else {
        return;
    };
    let mesh = shape.get_or_insert_with(|| {
        let bead = rounded_box(Vec3::new(0.26, 0.14, 0.62), 0.12, 3);
        meshes.add(bead.mesh(SurfaceKind::ColorGlow))
    });
    let count = ((TAU * spot.radius / LAMP_SPACING) as usize).clamp(8, MOST_LAMPS);
    for i in 0..count {
        let share = i as f32 / count as f32;
        let turn = Quat::from_rotation_y(share * TAU);
        let above = spot.position + turn * Vec3::X * spot.radius + Vec3::Y * 14.0;
        let Some((down, normal)) = fx.ray(above, Vec3::NEG_Y, 40.0, &ground_filter()) else {
            continue;
        };
        let place = above - Vec3::Y * (down - 0.12);
        commands.spawn((
            ZoneLamp(share),
            Name::new("zone lamp"),
            visual(mesh.clone(), &surface),
            Glow(1.0),
            Transform::from_translation(place)
                .with_rotation(Quat::from_rotation_arc(Vec3::Y, normal) * turn),
            DespawnOnExit(client_base::state::AppState::Match),
        ));
    }
}

fn zone_color(state: &MatchState, cars: &Query<(&Vehicle, &Loadout)>) -> [u8; 3] {
    if state.zone_contested {
        return CONTESTED;
    }
    if let Some(team) = state.zone_team {
        return TEAM_COLORS[usize::from(team) & 1];
    }
    state
        .zone_owner
        .and_then(|slot| cars.iter().find(|(car, _)| car.slot == slot))
        .map_or(FREE, |(_, loadout)| vivid(loadout.paint.base))
}

/// Dark paint makes no light: stretches a colour to full brightness.
fn vivid(color: [u8; 3]) -> [u8; 3] {
    let most = color.iter().copied().max().unwrap_or(0);
    if most < 24 {
        return FREE;
    }
    color.map(|c| (u32::from(c) * 255 / u32::from(most)) as u8)
}

/// Lets light run around the zone. It hurries when the zone is about to move.
fn zone_chase(
    time: Res<Time<Virtual>>,
    state: Option<Res<MatchState>>,
    mut lamps: Query<(&ZoneLamp, &GlobalTransform, &mut Glow, &SurfaceOf)>,
    mut fx: Fx,
) {
    let Some(state) = state.filter(|_| !lamps.is_empty()) else {
        return;
    };
    let (speed, waves) = if state.zone_warning() {
        (1.6, 6.0)
    } else {
        (0.25, 3.0)
    };
    let phase = (time.elapsed_secs_f64() * speed).fract() as f32;
    let step = time.delta_secs().min(0.1);
    for (lamp, at, mut glow, surface) in &mut lamps {
        let wave = ((lamp.0 * waves - phase) * TAU).cos() * 0.5 + 0.5;
        glow.set_if_neq(Glow(0.35 + 1.9 * wave.powi(3)));
        let point = at.translation();
        for _ in 0..fx.count(point, 1.1 * step) {
            let [r, g, b] = surface.0.color;
            let color = Color::srgb_u8(r, g, b).to_linear();
            let size = fx.dice.range(0.06, 0.14);
            let spark = Spark {
                shape: SparkShape::Glint,
                position: point + fx.dice.ball() * 0.4,
                velocity: Vec3::Y * fx.dice.range(3.0, 8.0),
                life: fx.dice.range(0.6, 1.3),
                size: [size, size * 0.3],
                drag: 0.4,
                lift: 0.0,
                color: shade(color, 6_000.0),
                fade: 1.0,
                ..default()
            };
            fx.spark(spark);
        }
    }
}

pub fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        (air, volumes, zone_lamps, zone_chase)
            .chain()
            .before(super::lights::shine)
            .before(TransformSystems::Propagate),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_cars_still_light_the_zone() {
        assert_eq!(vivid([10, 12, 9]), FREE);
        assert_eq!(vivid([60, 20, 0]), [255, 85, 0]);
        assert_eq!(vivid([255, 128, 1]), [255, 128, 1]);
    }
}
