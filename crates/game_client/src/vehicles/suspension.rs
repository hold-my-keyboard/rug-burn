//! Where the nodes of a body model are for a pose.
//!
//! The math runs on plain transforms, parents first. Suspension parts are the interesting ones: their
//! inner end is bolted to the leaning body, their outer end to a wheel that stays on the ground.

use super::model::{ModelAsset, Role, Station};
use super::pose::Motion;
use super::spring::flicker;
use bevy::prelude::*;
use core_sim::prelude::*;
use core_sim::shells::WheelSpec;

/// Below this condition a part is loose and rattles.
pub const LOOSE: f32 = 0.35;
/// Most a loose part swings, in radians.
const WOBBLE: f32 = 0.13;
/// Shaking of an exhaust pipe at full revs, in radians.
const SHAKE: f32 = 0.02;
/// How far a rudder turns for every radian/s the car turns, and at most, in radians.
const RUDDER: f32 = 0.25;
const MAX_RUDDER: f32 = 0.45;
/// Wheels this close to each other lengthways share an axle, in units.
const SAME_AXLE: f32 = 0.3;

/// A solid axle carries the rods and springs of wheels this near to it, lengthways, in units.
const AXLE_REACH: f32 = 1.0;

/// Undoes a transform. Exact for uniform scale, which is all a parent in a rig ever has.
pub fn inverse(t: &Transform) -> Transform {
    let rotation = t.rotation.inverse();
    let scale = t.scale.recip();
    Transform {
        translation: rotation * -t.translation * scale,
        rotation,
        scale,
    }
}

pub fn turned(rest: Transform, by: Quat) -> Transform {
    Transform {
        rotation: rest.rotation * by,
        ..rest
    }
}

/// How far the wheels of a shell can rise before the tyres touch the sheet metal, in units. The physics
/// lets some of them travel further.
pub fn headroom(shell: Shell) -> f32 {
    match shell {
        Shell::Brickhouse | Shell::Nightshift => 0.12,
        Shell::BigGulch | Shell::Ridgeback => 0.65,
        _ => f32::INFINITY,
    }
}

/// The body rests on its bump stops: where a wheel would come out through a fender, the whole body goes up
/// instead.
fn propped(spec: &ShellSpec, motion: &Motion) -> f32 {
    let Some(headroom) = motion.headroom else {
        return 0.0;
    };
    let wheels = motion.pose.wheels.iter().take(spec.wheels.len());
    let highest = wheels.map(|w| w.height).fold(0.0, f32::max);
    (highest - headroom).max(0.0)
}

/// The leaning body, turned about a point at axle height.
pub fn leaning(spec: &ShellSpec, motion: &Motion) -> Transform {
    let height = spec.wheels.first().map_or(0.6, |w| w.pos.y);
    let pivot = Vec3::Y * height;
    let turn = Quat::from_rotation_z(motion.lean[0].x) * Quat::from_rotation_x(motion.lean[1].x);
    Transform {
        translation: pivot - turn * pivot + Vec3::Y * propped(spec, motion),
        rotation: turn,
        ..default()
    }
}

/// One body model in one pose.
struct Poser<'a> {
    model: &'a ModelAsset,
    spec: &'a ShellSpec,
    motion: &'a Motion,
    /// From the axes of the car to those of the leaning body.
    to_chassis: Transform,
    local: Vec<Transform>,
    /// Relative to the chassis.
    global: Vec<Transform>,
}

/// Transforms of the nodes of the body model relative to their parents.
pub fn pose_body(
    model: &ModelAsset,
    spec: &ShellSpec,
    motion: &Motion,
    condition: &Parts,
    dented: bool,
) -> Vec<Transform> {
    let mut poser = Poser {
        model,
        spec,
        motion,
        to_chassis: inverse(&leaning(spec, motion)),
        local: model.nodes.iter().map(|n| n.rest).collect(),
        global: vec![Transform::IDENTITY; model.nodes.len()],
    };
    for i in 0..model.nodes.len() {
        poser.local[i] = poser.place(i, condition);
        if dented && stands_on_body(model, i) {
            let at = model.nodes[i].rest_global.translation;
            poser.local[i].translation += model.sink(at);
        }
        poser.global[i] = poser.parent(i) * poser.local[i];
    }
    // Struts last: their lower end hangs on an arm or an axle that may come after them in the list.
    for (i, node) in model.nodes.iter().enumerate() {
        if node.role.is_strut() {
            poser.aim(i);
        }
    }
    poser.local
}

/// Whether node `i` moves along when the metal under it gives way. What hangs on such a node is carried by
/// it anyway.
fn stands_on_body(model: &ModelAsset, i: usize) -> bool {
    let node = &model.nodes[i];
    let first = node
        .parent
        .is_none_or(|p| model.nodes[p].role == Role::Body);
    first
        && matches!(
            node.role,
            Role::Part(_)
                | Role::Turret
                | Role::Antenna
                | Role::Beacon
                | Role::Exhaust
                | Role::Key(_)
                | Role::Spin(_)
        )
}

impl Poser<'_> {
    fn parent(&self, i: usize) -> Transform {
        self.model.nodes[i]
            .parent
            .map_or(Transform::IDENTITY, |p| self.global[p])
    }

    fn parent_rest(&self, i: usize) -> Transform {
        self.model.nodes[i]
            .parent
            .map_or(Transform::IDENTITY, |p| self.model.nodes[p].rest_global)
    }

    /// Where a point that rises with wheel `w` is now, seen from the chassis.
    fn risen(&self, w: usize, point: Vec3) -> Vec3 {
        let up = Vec3::Y * self.motion.pose.wheels[w].height;
        self.to_chassis.transform_point(point + up)
    }

    /// The `End` marker below node `i`, relative to the model at rest.
    fn end_of(&self, i: usize) -> Option<usize> {
        self.model
            .nodes
            .iter()
            .position(|n| n.parent == Some(i) && n.role == Role::End)
    }

    fn place(&self, i: usize, condition: &Parts) -> Transform {
        let motion = self.motion;
        let node = &self.model.nodes[i];
        let rest = node.rest;
        match node.role {
            Role::Turret => turned(rest, Quat::from_rotation_y(motion.pose.yaw)),
            Role::Lift => self.opened(i, motion.pose.lift),
            Role::Claw => self.opened(i, motion.claw),
            Role::Spin(axis) => turned(rest, Quat::from_axis_angle(axis, motion.fan)),
            Role::Key(axis) => turned(rest, Quat::from_axis_angle(axis, motion.key)),
            Role::Antenna => turned(
                rest,
                Quat::from_rotation_z(motion.sway[0].x) * Quat::from_rotation_x(motion.sway[1].x),
            ),
            Role::Exhaust => {
                let amount = SHAKE * (0.25 + 0.75 * motion.pose.rpm);
                let shake = |seed| (flicker(motion.clock, 34.0, seed) - 0.5) * 2.0 * amount;
                let seed = i as u32 * 7;
                turned(
                    rest,
                    Quat::from_rotation_z(shake(seed)) * Quat::from_rotation_x(shake(seed + 1)),
                )
            }
            // Its free edge is at the rear: to turn the car left it has to swing left.
            Role::Rudder => {
                let angle = (-RUDDER * motion.yaw_rate).clamp(-MAX_RUDDER, MAX_RUDDER);
                turned(rest, Quat::from_rotation_y(angle))
            }
            Role::Part(part) => loose(rest, motion, condition.get(part), i as u32),
            Role::Arm(station) => self.arm(i, station),
            Role::Hub(station) => match station.wheel(self.spec.wheels) {
                Some(w) => {
                    // It keeps upright on the road, not on the leaning body.
                    let up =
                        Transform::from_translation(Vec3::Y * self.motion.pose.wheels[w].height);
                    inverse(&self.parent(i)) * self.to_chassis * up * node.rest_global
                }
                None => rest,
            },
            Role::Axle => inverse(&self.parent(i)) * self.to_chassis * self.axle(node.rest_global),
            _ => rest,
        }
    }

    /// On the way from the rest pose to the pose of the marker `<name>_Open` beside it.
    fn opened(&self, i: usize, share: f32) -> Transform {
        let node = &self.model.nodes[i];
        let open = self.model.nodes.iter().find(|n| {
            n.role == Role::Open
                && n.parent == node.parent
                && n.name.strip_suffix("_Open") == Some(&node.name)
        });
        open.map_or(node.rest, |open| Transform {
            translation: node.rest.translation.lerp(open.rest.translation, share),
            rotation: node.rest.rotation.slerp(open.rest.rotation, share),
            scale: node.rest.scale.lerp(open.rest.scale, share),
        })
    }

    /// An arm swings so that its outer joint rises with the wheel.
    fn arm(&self, i: usize, station: Station) -> Transform {
        let rest = self.model.nodes[i].rest;
        let Some(w) = station.wheel(self.spec.wheels) else {
            return rest;
        };
        let end = self.end_of(i).map(|e| &self.model.nodes[e]);
        let joint = end.map_or(self.spec.wheels[w].pos, |e| e.rest_global.translation);
        let moved = self.risen(w, joint);
        // Short arms cannot reach a wheel that hangs far down. Modelled like a strut, with the joint
        // straight below, they are stretched a little instead.
        if let Some(tip) = end.map(|e| e.rest.translation)
            && tip.y < 0.0
            && tip.x.hypot(tip.z) < -0.01 * tip.y
        {
            let far = inverse(&self.parent(i)).transform_point(moved);
            return strut(rest, -tip.y, far);
        }
        let from = inverse(&self.parent_rest(i)).transform_point(joint) - rest.translation;
        let aim = inverse(&self.parent(i)).transform_point(moved) - rest.translation;
        // The arm keeps its length, so its joint moves on a circle: right in height, a little closer.
        let up = aim.y.clamp(-0.97 * from.length(), 0.97 * from.length());
        let out = (from.length_squared() - up * up).sqrt();
        let to = aim.with_y(0.0).normalize_or_zero() * out + Vec3::Y * up;
        match (from.try_normalize(), to.try_normalize()) {
            (Some(from), Some(to)) => Transform {
                rotation: Quat::from_rotation_arc(from, to) * rest.rotation,
                ..rest
            },
            _ => rest,
        }
    }

    /// Where a solid axle is, relative to the car: it follows the mean of the wheels at its place and
    /// rolls with their left-right difference.
    fn axle(&self, rest: Transform) -> Transform {
        let away = |w: &WheelSpec| (w.pos.z - rest.translation.z).abs();
        let Some(nearest) = self.spec.wheels.iter().map(away).reduce(f32::min) else {
            return rest;
        };
        let pair = self
            .spec
            .wheels
            .iter()
            .enumerate()
            .filter(|(_, w)| away(w) < nearest + SAME_AXLE)
            .map(|(i, w)| (w.pos, self.motion.pose.wheels[i].height));
        let count = pair.clone().count().max(1) as f32;
        let middle = pair.clone().map(|(pos, _)| pos).sum::<Vec3>() / count;
        let rise = pair.clone().map(|(_, height)| height).sum::<f32>() / count;
        // Slope over the width, by least squares.
        let (mut up, mut across) = (0.0, 0.0);
        for (pos, height) in pair {
            let x = pos.x - middle.x;
            up += x * (height - rise);
            across += x * x;
        }
        let roll = Quat::from_rotation_z(if across > 1e-3 {
            (up / across).atan()
        } else {
            0.0
        });
        Transform {
            translation: middle + Vec3::Y * rise + roll * (rest.translation - middle),
            rotation: roll * rest.rotation,
            scale: rest.scale,
        }
    }

    /// Aims strut `i` at its far end, wherever the suspension has taken that, and stretches it.
    fn aim(&mut self, i: usize) {
        let Some(end) = self.end_of(i) else {
            return;
        };
        let node = &self.model.nodes[i];
        let bolted = self.model.nodes[end].rest_global.translation;
        let parent = self.parent(i);
        let far = inverse(&parent).transform_point(self.carried(node.role, bolted));
        let length = self.model.nodes[end].rest.translation.length();
        let mut at = strut(node.rest, length, far);
        if node.role == Role::Shaft {
            let spin = self.wheel_near(bolted).map_or(0.0, |w| self.motion.spin[w]);
            at = turned(at, Quat::from_rotation_y(spin));
        }
        self.local[i] = at;
        self.global[i] = parent * at;
        // End pieces keep their length: they undo the stretch for themselves.
        for (k, other) in self.model.nodes.iter().enumerate() {
            if other.parent == Some(i) {
                if other.role == Role::StrutEnd {
                    self.local[k].scale.y = other.rest.scale.y * node.rest.scale.y / at.scale.y;
                }
                self.global[k] = self.global[i] * self.local[k];
            }
        }
    }

    fn wheel_near(&self, point: Vec3) -> Option<usize> {
        let away = |w: &WheelSpec| w.pos.distance_squared(point);
        let wheels = self.spec.wheels.iter().enumerate();
        wheels
            .min_by(|a, b| away(a.1).total_cmp(&away(b.1)))
            .map(|(w, _)| w)
    }

    /// Where a point that is bolted to the suspension has gone, seen from the chassis.
    fn carried(&self, role: Role, point: Vec3) -> Vec3 {
        let nodes = &self.model.nodes;
        let ride = |carrier: usize| {
            let on_carrier = inverse(&nodes[carrier].rest_global).transform_point(point);
            self.global[carrier].transform_point(on_carrier)
        };
        let wheel = match role {
            Role::Shock(station) | Role::Link(station) => station.wheel(self.spec.wheels),
            _ => self.wheel_near(point),
        };
        if let Role::Shock(station) = role {
            // The arm called just `Arm_FL` carries the strut; with several, the first one does.
            let arms = || (0..nodes.len()).filter(|n| nodes[*n].role == Role::Arm(station));
            let plain = arms().find(|n| nodes[*n].name.matches('_').count() == 1);
            if let Some(arm) = plain.or_else(|| arms().next()) {
                return ride(arm);
            }
        }
        // A solid axle at this end of the car carries whatever is bolted to it.
        let place = wheel.map_or(point.z, |w| self.spec.wheels[w].pos.z);
        let away = |n: &usize| (nodes[*n].rest_global.translation.z - place).abs();
        let axle = (0..nodes.len())
            .filter(|n| nodes[*n].role == Role::Axle && away(n) < AXLE_REACH)
            .min_by(|a, b| away(a).total_cmp(&away(b)));
        match (axle, wheel) {
            (Some(axle), _) => ride(axle),
            (None, Some(w)) => self.risen(w, point),
            (None, None) => point,
        }
    }
}

/// A spring strut aimed at `end` and stretched to reach it. `length` is how long it is at rest; it
/// points down its own Y axis (the loader sees to that), so a compressed spring keeps its width.
fn strut(rest: Transform, length: f32, end: Vec3) -> Transform {
    let reach = end - rest.translation;
    if length < 1e-3 || reach.length() < 1e-3 {
        return rest;
    }
    let from = rest.rotation * Vec3::NEG_Y;
    Transform {
        rotation: Quat::from_rotation_arc(from, reach.normalize()) * rest.rotation,
        scale: rest.scale * Vec3::new(1.0, reach.length() / length, 1.0),
        ..rest
    }
}

/// A part that is about to fall off hangs crooked, swings with the car and rattles with the road.
fn loose(rest: Transform, motion: &Motion, condition: f32, seed: u32) -> Transform {
    let slack = ((LOOSE - condition) / LOOSE).clamp(0.0, 1.0);
    if slack <= 0.0 {
        return rest;
    }
    let side = if seed.is_multiple_of(2) { 1.0 } else { -1.0 };
    let rattle = (motion.speed.abs() / 40.0).min(1.0) + 0.3 * motion.pose.rpm;
    let shake = |s: u32| (flicker(motion.clock, 26.0, seed * 13 + s) - 0.5) * 0.5 * rattle;
    let amount = WOBBLE * slack;
    let swing = Vec3::new(
        motion.sway[1].x * 1.6 + shake(1),
        shake(2) * 0.6,
        side * 0.55 + motion.sway[0].x * 1.6 + shake(3),
    )
    .clamp_length_max(1.6)
        * amount;
    Transform {
        translation: rest.translation - Vec3::Y * 0.09 * slack,
        rotation: Quat::from_scaled_axis(swing) * rest.rotation,
        ..rest
    }
}

#[cfg(test)]
mod tests;
