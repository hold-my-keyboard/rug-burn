//! Names and health over other cars: team mates always, rivals when the player looks at them.

use super::eye::Eye;
use super::ink::{Align, Cells, Face, Icon, Paint};
use super::roster::{Roster, Side};
use super::stage::Canvas;
use super::weapons::LEAN;
use crate::camera::Aim;
use crate::ui::color::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::layers::sight_filter;
use core_sim::prelude::*;

/// Rivals get their tag this close to the crosshair, in design pixels, and this near in the world.
const NEAR_CROSSHAIR: f32 = 210.0;
const RIVAL_RANGE: f32 = 230.0;
/// Seconds a tag stays after the car has left the crosshair or gone behind something.
const LINGER: f32 = 0.7;
/// Seconds between two looks whether a car is in sight.
const LOOK_AGAIN: f32 = 0.12;

/// Room a tag needs for itself, in design pixels: the bar or a longer name, and everything from the
/// name down to the mark below the bar.
const WIDTH: f32 = 128.0;
const LETTER: f32 = 14.0;
const HEIGHT: f32 = 68.0;
/// A tag that would have to stand further above its car than this is left out.
const HIGHEST: f32 = 150.0;

#[derive(Default)]
pub struct Sighting {
    /// Seconds the tag still stays.
    left: f32,
    /// Seconds until the next ray.
    wait: f32,
    in_sight: bool,
    /// Health bar, running after the real value so that a hit is seen as a chunk.
    trail: f32,
}

pub fn draw(
    mut canvas: Canvas,
    mut sightings: Local<HashMap<SlotId, Sighting>>,
    space: Space,
    eye: Res<Eye>,
    aim: Res<Aim>,
    roster: Res<Roster>,
    cars: Query<(
        &Vehicle,
        &GlobalTransform,
        &Health,
        &Status,
        Has<LocalVehicle>,
    )>,
) {
    let (dt, minimal) = (canvas.stage.dt, canvas.stage.minimal);
    sightings.retain(|slot, _| cars.iter().any(|(vehicle, ..)| vehicle.slot == *slot));
    let scale = canvas.stage.scale;
    let mut tags = Vec::new();
    for (vehicle, place, health, status, own) in &cars {
        if own || !health.alive() {
            continue;
        }
        let friend = roster.side(vehicle.slot) == Side::Friend;
        let height = vehicle.spec().size.y;
        let roof = place.translation() + Vec3::Y * (height + 1.6);
        let distance = eye.position.distance(roof);
        let sighting = sightings.entry(vehicle.slot).or_default();
        sighting.trail += (health.share() - sighting.trail) * (1.0 - (-dt * 5.0).exp());
        sighting.trail = sighting.trail.max(health.share());
        sighting.left -= dt;
        let Some(at) = eye.visible(roof, 0.0) else {
            continue;
        };
        // Under the crosshair, or beside it and in the sights of the gun.
        let aimed_at = [aim.target, aim.held].contains(&Some(vehicle.slot));
        let looked_at = aimed_at
            || (at.distance(eye.sight()) < NEAR_CROSSHAIR * scale && distance < RIVAL_RANGE);
        if friend || looked_at {
            sighting.wait -= dt;
            if sighting.wait <= 0.0 {
                sighting.wait = LOOK_AGAIN;
                let middle = place.translation() + Vec3::Y * height * 0.7;
                sighting.in_sight = friend || sees(&space, eye.position, middle);
            }
            if sighting.in_sight {
                sighting.left = LINGER;
            }
        }
        if sighting.left <= 0.0 || (minimal && !friend && !aimed_at) {
            continue;
        }
        tags.push(Tag {
            at,
            // Far tags shrink, but stay readable.
            size: (60.0 / distance.max(1.0)).clamp(0.62, 1.0),
            alpha: sighting.left / LINGER * 1.6,
            name: roster.name(vehicle.slot),
            color: roster.color(vehicle.slot),
            friend,
            health: health.share(),
            trail: sighting.trail,
            state: state(status),
        });
    }
    // The nearest car keeps its place, the others make room.
    tags.sort_by(|a, b| b.size.total_cmp(&a.size));
    for tag in &make_room(tags, scale) {
        tag.draw(&mut canvas);
    }
}

/// What is worth knowing about somebody else's car.
fn state(status: &Status) -> Option<(Icon, Color)> {
    if status.shielded > 0.0 {
        Some((Icon::Shield, MINT))
    } else if status.emp > 0.0 {
        Some((Icon::Emp, BLUE_LIT))
    } else if status.burning > 0.0 {
        Some((Icon::Fire, ORANGE))
    } else {
        None
    }
}

struct Tag<'a> {
    /// In window pixels.
    at: Vec2,
    size: f32,
    alpha: f32,
    name: &'a str,
    color: Color,
    friend: bool,
    health: f32,
    trail: f32,
    state: Option<(Icon, Color)>,
}

/// Pushes tags up until none covers another one. Earlier ones stay where they are.
fn make_room(tags: Vec<Tag>, scale: f32) -> Vec<Tag> {
    let mut placed: Vec<Tag> = Vec::with_capacity(tags.len());
    for mut tag in tags {
        let home = tag.at.y;
        // Every tag can be in the way once.
        for _ in 0..placed.len() {
            let above = placed.iter().find_map(|other| {
                let room = (tag.room() + other.room()) * scale / 2.0;
                let off = (tag.at - other.at).abs();
                (off.x < room.x && off.y < room.y - 0.01).then_some(other.at.y - room.y)
            });
            let Some(above) = above else {
                break;
            };
            tag.at.y = above;
        }
        if home - tag.at.y <= HIGHEST * scale {
            placed.push(tag);
        }
    }
    placed
}

impl Tag<'_> {
    /// In design pixels.
    fn room(&self) -> Vec2 {
        let name = self.name.chars().count() as f32 * LETTER;
        Vec2::new(name.max(WIDTH), HEIGHT) * self.size
    }

    fn draw(&self, canvas: &mut Canvas) {
        let color = self.color;
        let mut spot = canvas.spot(self.at);
        let mut faded = spot.faded(self.alpha);
        let mut pen = faded.sized(self.size);
        let paint = Paint::flat(color).rim(4.0);
        let at = Vec2::new(0.0, -26.0);
        pen.text(self.name, at, 24.0, Face::Bold, Align::Center, paint);
        let bar = Rect::from_center_size(Vec2::ZERO, Vec2::new(112.0, 11.0));
        let cells = Cells::default();
        pen.bar(bar, 3.0, LEAN, 1.0, cells, Paint::sticker(NIGHT, 3.5));
        pen.bar(bar, 3.0, LEAN, self.trail, cells, Paint::flat(WHITE));
        pen.bar(bar, 3.0, LEAN, self.health, cells, Paint::flat(color));
        if let Some((icon, color)) = self.state {
            let at = Vec2::new(-74.0, -2.0);
            pen.icon(icon, at, 26.0, 0.0, Paint::sticker(color, 3.5));
        }
        if self.friend {
            // Team mates are round, whatever the colours look like.
            pen.disc(Vec2::new(0.0, 20.0), 6.0, Paint::sticker(color, 3.5));
        } else {
            let at = Vec2::new(0.0, 21.0);
            pen.icon(Icon::Arrow, at, 19.0, 180.0, Paint::sticker(color, 3.5));
        }
    }
}

/// Nothing solid between the camera and the car.
fn sees(space: &Space, from: Vec3, to: Vec3) -> bool {
    let along = to - from;
    let Ok(direction) = Dir3::new(along) else {
        return true;
    };
    let filter = sight_filter();
    space
        .cast_ray(from, direction, along.length(), true, &filter)
        .is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(x: f32, y: f32) -> Tag<'static> {
        Tag {
            at: Vec2::new(x, y),
            size: 1.0,
            alpha: 1.0,
            name: "",
            color: WHITE,
            friend: false,
            health: 1.0,
            trail: 1.0,
            state: None,
        }
    }

    #[test]
    fn tags_of_a_pile_of_cars_stand_on_top_of_each_other() {
        let tags = vec![
            tag(500.0, 400.0),
            tag(520.0, 410.0),
            tag(490.0, 395.0),
            // This one would end up too far above its car.
            tag(505.0, 405.0),
            tag(900.0, 400.0),
        ];
        let placed = make_room(tags, 1.0);
        let heights: Vec<f32> = placed.iter().map(|tag| tag.at.y).collect();
        assert_eq!(heights, [400.0, 332.0, 264.0, 400.0]);
    }
}
