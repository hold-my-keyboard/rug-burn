//! Bottom left: the arena from above around the player, cut open over the car's head, with
//! everybody on it. Arrows say who is higher and who is lower, the ruler beside it how high.

use super::eye::Eye;
use super::ink::{Align, Face, Icon};
use super::ink::{Chart, Ink, MapView, Paint, Pen, Solid};
use super::match_bar::zone_state;
use super::roster::{Roster, Side};
use super::stage::{Anchor, Canvas};
use avian3d::prelude::*;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use client_ui::{color::*, edge};
use core_sim::prelude::*;

const RADIUS: f32 = 114.0;
/// Middle of the radar from the bottom left corner.
const MIDDLE: Vec2 = Vec2::new(166.0, -118.0);
/// Units from the middle to the edge, standing still and at full speed.
const RANGE: (f32, f32) = (95.0, 135.0);
/// How fast the range follows the speed.
const RANGE_RATE: f32 = 1.5;
/// Other cars this much higher or lower get an arrow.
const RISE: f32 = 9.0;
/// Floors up to this height above the wheels still belong to the car's level.
const HEADROOM: f32 = 7.0;
/// Marks stay this far inside the edge.
const MARGIN: f32 = 9.0;

/// Colour of the player's level and of the floors far below.
const OWN_LEVEL: Color = Color::srgb(0.50, 0.46, 0.64);
const FAR_BELOW: Color = Color::srgb(0.27, 0.23, 0.42);
const WOOD: Color = Color::srgb(0.96, 0.78, 0.47);

const RULER: Vec2 = Vec2::new(34.0, 232.0);
/// Height at the top of the ruler. Everything that can be driven on is lower.
const RULER_TOP: f32 = 165.0;

/// Frames without new solids until the arena counts as complete.
const SETTLED: u32 = 5;

/// Draws the map of an arena in the background, whenever one has been built.
#[derive(Default)]
pub struct Survey {
    drawing: Option<Task<Chart>>,
    /// Frames since the last new solid, `None` when the map is up to date.
    quiet: Option<u32>,
}

type Part<'a> = (
    &'a Collider,
    &'a Transform,
    &'a GroundSurface,
    &'a RigidBody,
);

/// Part of the room, and not a puddle that somebody has just sprayed on it.
fn is_solid(ground: GroundSurface, body: &RigidBody) -> bool {
    body.is_static() && !matches!(ground, GroundSurface::Oil | GroundSurface::Glue)
}

pub fn survey(
    mut survey: Local<Survey>,
    mut ink: ResMut<Ink>,
    arena: Res<ArenaInfo>,
    parts: Query<Part, Without<Sensor>>,
    fresh: Query<(&GroundSurface, &RigidBody), (Added<Collider>, Without<Sensor>)>,
) {
    if fresh.iter().any(|(ground, body)| is_solid(*ground, body)) {
        survey.quiet = Some(0);
        return;
    }
    if let Some(chart) = survey
        .drawing
        .as_mut()
        .and_then(|task| block_on(poll_once(task)))
    {
        ink.set_chart(chart);
        survey.drawing = None;
    }
    let Some(quiet) = &mut survey.quiet else {
        return;
    };
    *quiet += 1;
    if *quiet < SETTLED || survey.drawing.is_some() {
        return;
    }
    survey.quiet = None;
    let solids: Vec<Solid> = parts
        .iter()
        .filter(|(_, _, ground, body)| is_solid(**ground, body))
        .map(|(collider, place, ground, _)| Solid {
            collider: collider.clone(),
            place: *place,
            ground: *ground,
        })
        .collect();
    let (low, high) = (arena.bounds_min.xz(), arena.bounds_max.xz());
    let task = AsyncComputeTaskPool::get().spawn(async move { Chart::new(low, high, &solids) });
    survey.drawing = Some(task);
}

/// Places things on the radar.
struct Plot<'a> {
    eye: &'a Eye,
    center: Vec3,
    /// Units per pixel.
    zoom: f32,
}

impl Plot<'_> {
    /// Position on the radar, and whether it had to be moved in to the edge.
    fn place(&self, point: Vec3) -> (Vec2, bool) {
        let at = self.eye.flat((point - self.center).xz()) / self.zoom;
        let reach = RADIUS - MARGIN;
        (at.clamp_length_max(reach), at.length() > reach)
    }
}

type Others<'a> = (
    &'a Vehicle,
    &'a GlobalTransform,
    &'a Health,
    &'a VehicleState,
    Option<&'a VehicleStats>,
    Has<LocalVehicle>,
);

/// Everything the radar shows besides cars.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Things<'w, 's> {
    arena: Res<'w, ArenaInfo>,
    state: Res<'w, MatchState>,
    config: Res<'w, MatchConfig>,
    pickups: Query<'w, 's, &'static Pickup>,
    shots: Query<'w, 's, (&'static Projectile, &'static GlobalTransform)>,
    sentries: Query<'w, 's, (&'static Sentry, &'static GlobalTransform)>,
}

pub fn draw(
    mut canvas: Canvas,
    mut range: Local<f32>,
    eye: Res<Eye>,
    roster: Res<Roster>,
    things: Things,
    cars: Query<Others>,
) {
    let Some((own, place, _, motion, stats, _)) = cars.iter().find(|(.., local)| *local) else {
        *range = RANGE.0;
        return;
    };
    let top_speed = stats.map_or(own.spec().top_speed, |stats| stats.top_speed);
    let speed = (motion.speed.abs() / top_speed.max(1.0)).clamp(0.0, 1.0);
    let wanted = RANGE.0.lerp(RANGE.1, speed);
    *range += (wanted - *range) * (1.0 - (-canvas.stage.dt * RANGE_RATE).exp());
    if canvas.stage.minimal {
        return;
    }
    let now = canvas.stage.now;
    let me = place.translation();
    let plot = Plot {
        eye: &eye,
        center: me,
        zoom: range.max(1.0) / RADIUS,
    };
    let mut corner = canvas.instrument(Anchor::BottomLeft);
    let mut pen = corner.at(MIDDLE);
    let face = Rect::from_center_half_size(Vec2::ZERO, Vec2::splat(RADIUS));
    pen.plate(face, RADIUS, 0.0, NIGHT);
    things.map(&mut pen, &plot, &roster, now);
    pen.arc(
        Vec2::ZERO,
        RADIUS / 2.0,
        RADIUS,
        -eye.half_view(),
        2.0 * eye.half_view(),
        None,
        Paint::flat(WHITE.with_alpha(0.07)),
    );
    things.pickups(&mut pen, &plot);
    things.goals(&mut pen, &plot, &roster, now);

    for (sentry, place) in &things.sentries {
        let (at, far) = plot.place(place.translation());
        if !far {
            let paint = Paint::flat(roster.color(sentry.owner)).rim(2.5);
            pen.icon(Icon::Sentry, at, 19.0, 0.0, paint);
        }
    }

    let mut heights = Vec::new();
    for (vehicle, place, health, _, _, local) in &cars {
        if local || !health.alive() {
            continue;
        }
        let point = place.translation();
        let color = roster.color(vehicle.slot);
        let friend = roster.side(vehicle.slot) == Side::Friend;
        let (at, far) = plot.place(point);
        let mut mark = pen.at(at);
        let mut mark = mark.sized(if far { 0.72 } else { 1.0 });
        car(&mut mark, point.y - me.y, color, friend);
        heights.push((point.y, color));
    }
    for (shot, place) in &things.shots {
        if shot.kind == ProjectileKind::Missile
            && shot.target == roster.me
            && (now * 8.0).fract() < 0.6
        {
            pen.disc(
                plot.place(place.translation()).0,
                4.5,
                Paint::flat(RED).rim(2.5),
            );
        }
    }
    let heading = eye.turn(place.forward().xz());
    let paint = Paint::flat(YELLOW).rim(3.0);
    pen.icon(Icon::Arrow, Vec2::ZERO, 21.0, heading, paint);
    ruler(&mut corner.at(Vec2::new(0.0, -RULER.y)), me.y, &heights);
}

/// Round marks are friends, pointed ones are rivals. Arrows point to whoever is on another level.
fn car(pen: &mut Pen, rise: f32, color: Color, friend: bool) {
    let paint = Paint::flat(color).rim(2.5);
    if rise.abs() > RISE {
        let turn = if rise > 0.0 { 0.0 } else { 180.0 };
        pen.icon(Icon::Arrow, Vec2::ZERO, 17.0, turn, paint);
        if friend {
            pen.disc(Vec2::ZERO, 2.5, Paint::flat(INK));
        }
    } else if friend {
        pen.disc(Vec2::ZERO, 6.0, paint);
    } else {
        pen.diamond(Vec2::ZERO, 7.5, paint);
    }
}

impl Things<'_, '_> {
    fn map(&self, pen: &mut Pen, plot: &Plot, roster: &Roster, now: f32) {
        let zone = (self.config.mode == GameMode::KingOfTheDresser)
            .then(|| self.arena.zones.get(usize::from(self.state.zone)))
            .flatten()
            .map(|zone| {
                let blink = self.state.zone_contested && (now * 4.0).fract() < 0.5;
                let (_, color) = zone_state(&self.state, roster);
                let color = if blink { WHITE } else { color };
                (zone.position.xz(), zone.radius, color)
            });
        let view = MapView {
            center: plot.center,
            ahead: plot.eye.ahead(),
            zoom: plot.zoom,
            headroom: HEADROOM,
            zone,
        };
        pen.map(Vec2::ZERO, RADIUS, view, OWN_LEVEL, FAR_BELOW);
    }

    fn pickups(&self, pen: &mut Pen, plot: &Plot) {
        // The small ones are everywhere and would only cover the map.
        let shown = |p: &&Pickup| p.cooldown <= 0.0 && p.kind != PickupKind::Fuel;
        for pickup in self.pickups.iter().filter(shown) {
            let Some(pad) = self.arena.pickups.get(usize::from(pickup.pad)) else {
                continue;
            };
            let (at, far) = plot.place(pad.position);
            if far {
                continue;
            }
            let level = (pad.position.y - plot.center.y).abs() < RISE;
            let paint = Paint::flat(MINT).rim(2.5);
            let (size, alpha) = if level { (17.0, 1.0) } else { (14.0, 0.55) };
            let mut pen = pen.faded(alpha);
            pen.icon(Icon::pickup(pickup.kind), at, size, 0.0, paint);
        }
    }

    /// The next race gate, or the zone when it is off the map.
    fn goals(&self, pen: &mut Pen, plot: &Plot, roster: &Roster, now: f32) {
        let state = &self.state;
        match self.config.mode {
            GameMode::KingOfTheDresser => {
                let mut crown = |index: u8, color: Color| {
                    if let Some(zone) = self.arena.zones.get(usize::from(index)) {
                        let paint = Paint::flat(color).rim(3.0);
                        pen.icon(Icon::Crown, plot.place(zone.position).0, 22.0, 0.0, paint);
                    }
                };
                crown(state.zone, zone_state(state, roster).1);
                if state.zone_warning() && (now * 3.0).fract() < 0.6 {
                    crown(state.next_zone, WHITE);
                }
            }
            GameMode::RaceToKill => {
                let gates = &self.arena.checkpoints;
                let Some(me) = roster.my_seat().filter(|_| !gates.is_empty()) else {
                    return;
                };
                let next = usize::from(me.score.gate);
                for (ahead, color) in [(1, PAPER_DIM), (0, ORANGE)] {
                    let gate = &gates[(next + ahead) % gates.len()];
                    let across = Vec3::Y.cross(gate.forward).normalize_or_zero() * gate.half_width;
                    let (from, cut_off) = plot.place(gate.position - across);
                    let (to, also_cut_off) = plot.place(gate.position + across);
                    if cut_off && also_cut_off {
                        let at = plot.place(gate.position).0;
                        let size = if ahead == 0 { 22.0 } else { 15.0 };
                        pen.icon(Icon::Flag, at, size, 0.0, Paint::flat(color).rim(3.0));
                    } else {
                        pen.line(from, to, 5.0, Paint::flat(color).rim(2.5));
                    }
                }
            }
            GameMode::Deathmatch | GameMode::TeamDemolition => {}
        }
    }
}

/// A school ruler: how high everybody is, in centimetres of the kid's room.
fn ruler(pen: &mut Pen, height: f32, others: &[(f32, Color)]) {
    let area = Rect::from_corners(Vec2::ZERO, RULER);
    pen.slab(area, 6.0, Paint::sticker(WOOD, edge::NORMAL));
    let place = |height: f32| {
        let share = (height / RULER_TOP).clamp(0.0, 1.0);
        (RULER.y - 8.0) - share * (RULER.y - 16.0)
    };
    let ink = Paint::flat(INK_SOFT);
    for mark in 0..=(RULER_TOP / 10.0) as u32 {
        let y = place(mark as f32 * 10.0);
        let long = mark.is_multiple_of(5);
        let width = if long { 8.0 } else { 5.0 };
        let line = Rect::new(RULER.x - width, y - 0.8, RULER.x, y + 0.8);
        pen.slab(line, 0.0, ink);
        if long && mark > 0 {
            let at = Vec2::new(2.0, y);
            let text = (mark * 10).to_string();
            pen.text(&text, at, 13.0, Face::Bold, Align::Left, ink);
        }
    }
    for (height, color) in others {
        let at = Vec2::new(RULER.x, place(*height));
        pen.disc(at, 3.6, Paint::flat(*color).rim(2.0));
    }
    let at = Vec2::new(RULER.x + 5.0, place(height));
    pen.icon(Icon::Arrow, at, 17.0, -90.0, Paint::flat(YELLOW).rim(3.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn far_things_wait_at_the_edge() {
        let eye = Eye::looking(Vec3::new(0.0, 5.0, 0.0), Vec3::X);
        let plot = Plot {
            eye: &eye,
            center: Vec3::ZERO,
            zoom: 1.0,
        };
        // Looking along +X, so that is up on the radar and +Z is right.
        let (at, far) = plot.place(Vec3::new(50.0, 30.0, 20.0));
        assert!(at.distance(Vec2::new(20.0, -50.0)) < 0.1 && !far, "{at}");
        let (at, far) = plot.place(Vec3::new(-900.0, 0.0, 0.0));
        assert!(
            at.distance(Vec2::new(0.0, RADIUS - MARGIN)) < 0.5 && far,
            "{at}"
        );
    }
}
