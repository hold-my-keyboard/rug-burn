//! Bottom left: the player's car from above, every part in the colour of its condition, and how
//! much health is left.

mod outline;

use super::ink::{Align, Cells, Face, Icon, Ink, Paint, Pen, Stamp};
use super::roster::Roster;
use super::stage::{Anchor, Canvas};
use super::weapons::LEAN;
use crate::ui::color::*;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use core_sim::prelude::*;
use outline::{Layer, Outline, TEXELS_PER_UNIT};

const PLATE: Vec2 = Vec2::new(264.0, 146.0);
/// Left edge of the plate, right of the radar.
const LEFT: f32 = 318.0;
/// Middle of the car on the plate, and the space it may take.
const CAR: Vec2 = Vec2::new(74.0, 73.0);
const CAR_ROOM: Vec2 = Vec2::new(92.0, 122.0);
/// Seconds a part flashes after a hit, and blinks after it has come off.
const FLASH: f32 = 0.3;
const BLINK: f32 = 2.4;
/// From here on the plate raises an alarm.
const CRITICAL: f32 = 0.3;

/// One layer of a car, ready to be drawn.
#[derive(Clone, Copy)]
struct Drawing {
    layer: Layer,
    stamp: Stamp,
    middle: Vec2,
}

/// The top views made so far. One body style takes about a tenth of a second, so it is done in the
/// background while the match loads.
#[derive(Resource, Default)]
pub struct Figures {
    ready: HashMap<Shell, Vec<Drawing>>,
    busy: Option<(Shell, Task<Vec<Outline>>)>,
}

pub fn prepare(mut figures: ResMut<Figures>, mut ink: ResMut<Ink>, roster: Res<Roster>) {
    let figures = &mut *figures;
    if let Some((shell, task)) = &mut figures.busy {
        let Some(outlines) = block_on(poll_once(task)) else {
            return;
        };
        let keep = |outline: Outline| Drawing {
            layer: outline.layer,
            stamp: ink.keep(outline.tile),
            middle: outline.middle,
        };
        let drawings = outlines.into_iter().map(keep).collect();
        figures.ready.insert(*shell, drawings);
        figures.busy = None;
    }
    let Some(shell) = roster.my_seat().map(|seat| seat.shell) else {
        return;
    };
    if !figures.ready.contains_key(&shell) {
        let task = AsyncComputeTaskPool::get().spawn(async move { outline::of(shell) });
        figures.busy = Some((shell, task));
    }
}

/// What the display remembers to show changes.
#[derive(Default)]
pub struct Memory {
    parts: Parts,
    flash: [f32; PartId::COUNT],
    gone: [f32; PartId::COUNT],
    /// Health a moment ago, so that a hit is seen as a chunk.
    trail: f32,
}

impl Memory {
    fn follow(&mut self, parts: &Parts, share: f32, dt: f32) {
        for part in PartId::ALL {
            let index = part as usize;
            self.flash[index] = (self.flash[index] - dt / FLASH).max(0.0);
            self.gone[index] = (self.gone[index] - dt).max(0.0);
            if parts.get(part) < self.parts.get(part) - 0.004 {
                self.flash[index] = 1.0;
            }
            if parts.is_lost(part) && !self.parts.is_lost(part) {
                self.gone[index] = BLINK;
            }
        }
        self.parts = *parts;
        self.trail = if self.trail > share {
            share + (self.trail - share) * (-dt * 3.0).exp()
        } else {
            share
        };
    }
}

type Car<'a> = (
    &'a Vehicle,
    &'a Loadout,
    &'a Health,
    &'a Parts,
    &'a Status,
    &'a Turret,
    &'a Wheels,
);

pub fn draw(
    mut canvas: Canvas,
    mut memory: Local<Memory>,
    figures: Res<Figures>,
    roster: Res<Roster>,
    cars: Query<Car, With<LocalVehicle>>,
) {
    let Ok((vehicle, loadout, health, parts, status, turret, wheels)) = cars.single() else {
        *memory = Memory::default();
        return;
    };
    let share = health.share();
    memory.follow(parts, share, canvas.stage.dt);
    let now = canvas.stage.now;
    let color = roster.health_color(share);
    let minimal = canvas.stage.minimal;
    let mut corner = canvas.instrument(Anchor::BottomLeft);
    if minimal {
        let mut pen = corner.at(Vec2::new(-130.0, -PLATE.y));
        readout(&mut pen, share, memory.trail, color, now);
        return;
    }
    let mut pen = corner.at(Vec2::new(LEFT, -PLATE.y));
    let alarm = if share < CRITICAL {
        0.5 + 0.5 * (now * 7.0).sin()
    } else {
        0.0
    };
    let face = NIGHT.mix(&RED, alarm * 0.45);
    pen.plate(Rect::from_corners(Vec2::ZERO, PLATE), 12.0, LEAN, face);
    let figure = Figure {
        drawings: figures.ready.get(&vehicle.shell).map_or(&[], Vec::as_slice),
        spec: vehicle.spec(),
        loadout,
        parts,
        status,
        turret,
        wheels,
        memory: &memory,
        now,
    };
    figure.draw(&mut pen.at(CAR));
    readout(&mut pen, share, memory.trail, color, now);
}

/// Number and bar at the right side of the plate.
fn readout(pen: &mut Pen, share: f32, trail: f32, color: Color, now: f32) {
    let percent = (share * 100.0).ceil();
    let beat = if share < CRITICAL {
        1.0 + 0.08 * (now * 7.0).sin()
    } else {
        1.0
    };
    let text = format!("{percent:.0}");
    let paint = Paint::flat(WHITE).rim(4.0);
    let mut number = pen.at(Vec2::new(202.0, 54.0));
    let mut number = number.sized(beat);
    number.text(&text, Vec2::ZERO, 62.0, Face::Display, Align::Center, paint);
    let bar = Rect::new(140.0, 96.0, 246.0, 114.0);
    let cells = Cells { count: 5, gap: 3.0 };
    let empty = Paint::sticker(INK_SOFT, 3.0);
    pen.bar(bar, 4.0, LEAN, 1.0, cells, empty);
    pen.bar(bar, 4.0, LEAN, trail, cells, Paint::flat(WHITE));
    pen.bar(bar, 4.0, LEAN, share, cells, Paint::flat(color));
}

/// Like paper when whole, then yellow, then red.
fn condition(share: f32) -> Color {
    if share > 0.5 {
        YELLOW.mix(&PAPER, ((share - 0.5) / 0.4).clamp(0.0, 1.0))
    } else {
        RED.mix(&YELLOW, ((share - 0.1) / 0.4).clamp(0.0, 1.0))
    }
}

struct Figure<'a> {
    drawings: &'a [Drawing],
    spec: &'static ShellSpec,
    loadout: &'a Loadout,
    parts: &'a Parts,
    status: &'a Status,
    turret: &'a Turret,
    wheels: &'a Wheels,
    memory: &'a Memory,
    now: f32,
}

impl Figure<'_> {
    /// Colour of a part, `None` when there is nothing to see any more.
    fn part(&self, part: PartId) -> Option<Color> {
        let index = part as usize;
        if self.parts.is_lost(part) {
            let left = self.memory.gone[index];
            let lit = left > 0.0 && (left * 5.0).fract() < 0.55;
            return Some(if lit { RED_LIT } else { RED.with_alpha(0.2) });
        }
        let color = condition(self.parts.get(part));
        Some(color.mix(&WHITE, self.memory.flash[index]))
    }

    fn draw(&self, pen: &mut Pen) {
        let size = self.spec.size;
        // The wheels stick out a little, see `wheel_place`.
        let room = CAR_ROOM / Vec2::new(size.x + 0.6, size.z);
        let zoom = room.min_element();
        let texel = zoom / TEXELS_PER_UNIT;
        for index in 0..self.spec.wheels.len() {
            self.wheel(pen, index, zoom);
        }
        for drawing in self.drawings.iter().filter(|d| d.layer != Layer::Turret) {
            let paint = match drawing.layer {
                Layer::Whole => Paint::flat(INK).rim(2.5),
                Layer::Frame => Paint::flat(PAPER_DIM),
                Layer::Glass => Paint::flat(INK_SOFT),
                Layer::Part(part) => match self.part(part) {
                    Some(color) => Paint::flat(color),
                    None => continue,
                },
                Layer::Turret => continue,
            };
            pen.stamp(drawing.stamp, drawing.middle * zoom, texel, 0.0, paint);
        }
        if let Some(color) = self.part(PartId::Secondary) {
            let item = self.loadout.secondary;
            let at = item.mount(self.loadout.shell).xz() * zoom;
            pen.disc(at, 5.0, Paint::flat(color).rim(2.0));
        }
        self.gun(pen, zoom, texel);
    }

    fn gun(&self, pen: &mut Pen, zoom: f32, texel: f32) {
        // Positive yaw turns left, on screen that is against the clock.
        let turn = -self.turret.yaw;
        let mount = self.spec.primary_mount.xz() * zoom;
        let turret = self.drawings.iter().find(|d| d.layer == Layer::Turret);
        if let Some(drawing) = turret {
            let middle = mount + Vec2::from_angle(turn).rotate(drawing.middle * zoom);
            let paint = Paint::flat(PAPER_DIM).rim(2.0);
            pen.stamp(drawing.stamp, middle, texel, turn.to_degrees(), paint);
        }
        let Some(color) = self.part(PartId::Primary) else {
            return;
        };
        let ahead = Vec2::from_angle(turn).rotate(Vec2::NEG_Y);
        let reach = 2.1 * self.spec.mount_scale * zoom;
        let paint = Paint::flat(color).rim(2.0);
        pen.line(mount, mount + ahead * reach, 5.0, paint);
        pen.disc(mount, 6.5, paint);
    }

    fn wheel(&self, pen: &mut Pen, index: usize, zoom: f32) {
        let wheel = &self.spec.wheels[index];
        let hub = PartId::hub_at(wheel.pos);
        let at = wheel_place(self.spec, index) * zoom;
        if self.parts.is_lost(hub) {
            let blink = self.memory.gone[hub as usize];
            if blink <= 0.0 || (blink * 5.0).fract() < 0.55 {
                pen.icon(Icon::Cross, at, 13.0, 0.0, Paint::flat(RED_LIT));
            }
            return;
        }
        let popped = self.status.is_popped(index);
        let flash = self.memory.flash[hub as usize];
        let color = if popped {
            // A flat tyre blinks slowly for as long as it is flat.
            let lit = (self.now * 2.5).fract() < 0.6;
            if lit { RED_LIT } else { RED }
        } else {
            condition(self.parts.get(hub)).mix(&WHITE, flash)
        };
        let width = (wheel.width * zoom).max(6.0);
        let half = (wheel.radius * zoom - width / 2.0).max(1.0);
        let steer = self.wheels.each.get(index).map_or(0.0, |w| w.steer);
        let along = Vec2::from_angle(-steer).rotate(Vec2::Y) * half;
        pen.line(at - along, at + along, width, Paint::flat(color).rim(2.0));
    }
}

/// Wheels hide under the bodywork of most cars. Here they are pulled out to the edge, or nobody
/// would see that one is missing.
fn wheel_place(spec: &ShellSpec, index: usize) -> Vec2 {
    let wheel = &spec.wheels[index];
    let edge = spec.size.x / 2.0 - wheel.width * 0.15;
    let x = wheel.pos.x.abs().max(edge) * wheel.pos.x.signum();
    Vec2::new(x, wheel.pos.z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hit_flashes_and_a_lost_part_blinks_for_a_while() {
        let mut memory = Memory::default();
        let mut parts = Parts::default();
        memory.follow(&parts, 1.0, 0.016);
        assert_eq!(memory.flash, [0.0; PartId::COUNT]);
        parts.integrity[PartId::Hood as usize] = 0.6;
        memory.follow(&parts, 0.8, 0.016);
        assert_eq!(memory.flash[PartId::Hood as usize], 1.0);
        assert!(memory.trail > 0.95, "the lost health is still shown");
        parts.lose(PartId::Hood);
        memory.follow(&parts, 0.8, 0.016);
        assert_eq!(memory.gone[PartId::Hood as usize], BLINK);
        for _ in 0..200 {
            memory.follow(&parts, 0.8, 0.016);
        }
        assert_eq!(memory.gone[PartId::Hood as usize], 0.0);
        assert!((memory.trail - 0.8).abs() < 0.01);
    }

    #[test]
    fn every_wheel_can_be_seen_beside_the_body() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            for index in 0..spec.wheels.len() {
                let place = wheel_place(spec, index);
                let outside = place.x.abs() + spec.wheels[index].width / 2.0;
                assert!(outside > spec.size.x / 2.0, "{shell:?} wheel {index}");
            }
        }
    }

    #[test]
    fn worse_condition_is_redder() {
        let red = |share: f32| {
            let color = condition(share).to_srgba();
            color.red - (color.green + color.blue) / 2.0
        };
        assert!(red(0.05) > red(0.5) && red(0.5) > red(1.0));
        assert_eq!(condition(1.0).to_srgba(), PAPER.to_srgba());
    }
}
