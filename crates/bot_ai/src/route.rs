//! Following a way: rounding it off, deciding how fast to take every bend, gathering speed for
//! jumps, meeting the landing of a drop, and noticing when the car is not on it any more.

use crate::field::Car;
use crate::roads::{Mobility, RoadMap, is_special};
use bevy::prelude::*;
use core_sim::prelude::*;

/// Free space kept between the car and the side of a road.
const SIDE_SPACE: f32 = 0.6;
/// Safety factor on the speed a jump asks for.
const JUMP_RESERVE: f32 = 1.07;
/// Seconds off the road before a new way is looked for.
const LOST_AFTER: f32 = 0.35;
/// Longest time spent backing up for a run-up.
const BACKING_LIMIT: f32 = 5.0;
/// Speed on a road just as wide as the car, and what every unit of free space beside it adds. The
/// same for all drivers: who is better may brake later, but nobody can drive narrower than narrow.
const NARROW_SPEED: f32 = 17.0;
const SPACE_SPEED: f32 = 7.0;
/// On a road with less space than this beside the car nobody dares more than this share of the
/// possible speed in bends.
const EDGY: f32 = 4.0;
const EDGY_CORNERING: f32 = 0.85;
/// A road with less space than this beside the car is entered straight: cars that come from the side
/// first drive to a point this far in front of it, if there is room.
const TIGHT_SQUEEZE: f32 = 3.0;
const LINE_UP: f32 = 16.0;
/// Smaller turns than this (radians) need no such point, and whoever has to turn right round gets
/// none either.
const FROM_THE_SIDE: std::ops::Range<f32> = 0.3..2.4;

/// A point on the way.
#[derive(Clone, Copy, Debug)]
pub struct Waypoint {
    pub at: Vec3,
    /// How to get here from the point before.
    pub kind: LinkKind,
    /// Index of the road, if this leg is one.
    pub road: Option<u32>,
    /// Half the free width of the way here, and what it is made of.
    pub room: f32,
    pub ground: GroundSurface,
    /// This close counts as passed.
    pub accept: f32,
    /// Fastest and slowest speed that work when passing this point.
    pub fastest: f32,
    pub slowest: f32,
    /// Fastest speed anywhere on the way here: narrow roads are no place for full throttle.
    pub cap: f32,
    /// This point stays where it is when corners are cut.
    pub fixed: bool,
}

impl Waypoint {
    /// A point in the open, without limits yet.
    fn free(at: Vec3, room: f32, ground: GroundSurface, accept: f32) -> Self {
        Self {
            at,
            kind: LinkKind::Drive,
            road: None,
            room,
            ground,
            accept,
            fastest: f32::INFINITY,
            slowest: 0.0,
            cap: f32::INFINITY,
            fixed: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Progress {
    Going,
    Arrived,
    /// Off the way. If a special road went wrong, its index.
    Lost(Option<u32>),
}

/// What to do right now to stay on the way.
#[derive(Clone, Copy, Debug)]
pub struct Lead {
    /// Point to steer at.
    pub point: Vec3,
    pub fastest: f32,
    pub slowest: f32,
    /// On or right before a jump, drop or booster: no swerving.
    pub straight: bool,
    /// Back up towards `point`.
    pub reverse: bool,
    /// The next jump does not work without boost.
    pub boost: bool,
    pub road: Option<u32>,
    /// Half the free width here, and where this piece of road began: the safe way back.
    pub room: f32,
    pub from: Vec3,
    pub progress: Progress,
}

#[derive(Clone, Debug, Default)]
pub struct Route {
    points: Vec<Waypoint>,
    /// The point being driven to.
    next: usize,
    lost_for: f32,
    /// Distance behind the take-off to back up to, and how long that has been going on.
    backing: Option<(f32, f32)>,
}

impl Route {
    pub fn is_empty(&self) -> bool {
        self.points.len() < 2
    }

    /// The points still ahead, for planning and drawing.
    pub fn ahead(&self) -> &[Waypoint] {
        self.points.get(self.next..).unwrap_or(&[])
    }

    /// Where the way ends.
    pub fn end(&self) -> Option<Vec3> {
        self.points.last().map(|p| p.at)
    }

    /// Whether the car is on, or about to enter, a road that must not be left half-way.
    pub fn committed(&self) -> bool {
        self.points
            .get(self.next)
            .is_some_and(|p| is_special(p.kind))
            || self.backing.is_some()
    }

    /// Lays out a way along `roads`, from where the car is to `goal`. `arrive` is the speed to have
    /// there, `cornering` the share of the possible bend speed the driver dares.
    pub fn along(
        map: &RoadMap,
        roads: &[u32],
        me: &Car,
        goal: Vec3,
        arrive: f32,
        mobility: &Mobility,
        cornering: f32,
    ) -> Self {
        let start = me.position;
        let mut points = vec![Waypoint::free(start, 12.0, me.ground, 3.0)];
        let half = mobility.width * 0.5;
        for (order, &index) in roads.iter().enumerate() {
            let road = &map.roads[index as usize];
            if order == 0 && !already_on(map, index, start) {
                let node = map.node(road.from);
                let accept = (node.radius * 0.5).clamp(2.5, 7.0);
                let room = node.radius.max(6.0);
                points.push(Waypoint::free(node.position, room, me.ground, accept));
            }
            let node = map.node(road.to);
            if road.width * 0.5 - half < TIGHT_SQUEEZE && !road.is_special() {
                // The whole car has to fit into the free circle, also while it turns.
                let free = map.node(road.from).radius - half * 1.3;
                line_up(&mut points, free, node.position);
            }
            let room = road.width * 0.5;
            let accept = (node.radius * 0.5).clamp(2.0, 7.0);
            points.push(Waypoint {
                kind: road.kind,
                road: Some(index),
                ..Waypoint::free(node.position, room, road.surface, accept)
            });
        }
        let last = points[points.len() - 1].at;
        if last.distance(goal) > 2.0 || points.len() == 1 {
            points.push(Waypoint::free(goal, 10.0, me.ground, 3.0));
        }
        let end = points.len() - 1;
        points[end].fastest = arrive.max(3.0);

        round_off(&mut points, half);
        plan_speeds(&mut points, mobility, half, cornering);
        Self {
            points,
            next: 1,
            lost_for: 0.0,
            backing: None,
        }
    }

    /// Call once per tick. `speed` is the speed along the nose, `boost` the tank if it may be used.
    pub fn follow(&mut self, me: &Car, speed: f32, boost: f32, mobility: &Mobility) -> Lead {
        let here = me.position;
        if self.is_empty() {
            return Lead {
                point: here,
                fastest: 0.0,
                slowest: 0.0,
                straight: false,
                reverse: false,
                boost: false,
                road: None,
                room: 10.0,
                from: here,
                progress: Progress::Arrived,
            };
        }
        while self.next + 1 < self.points.len() && self.passed(me) {
            self.next += 1;
            self.lost_for = 0.0;
        }
        let from = self.points[self.next - 1];
        let to = self.points[self.next];
        let leg = Leg::new(from.at, to.at);
        let done = leg.along(here);
        let left = (leg.length - done).max(0.0);
        let mut lead = Lead {
            point: self.pursuit(here, done, speed, mobility),
            fastest: (to.fastest.powi(2)
                + 2.0 * mobility.on(to.ground).usable_braking() * (left - 0.5).max(0.0))
            .sqrt()
            .min(to.cap),
            slowest: (to.slowest.powi(2) - 2.0 * mobility.acceleration * 0.5 * left)
                .max(0.0)
                .sqrt(),
            straight: is_special(to.kind),
            reverse: false,
            boost: false,
            road: to.road,
            room: to.room,
            from: from.at,
            progress: Progress::Going,
        };
        if self.next + 1 == self.points.len()
            && here.distance(to.at) < to.accept + mobility.length * 0.3
        {
            lead.progress = Progress::Arrived;
            return lead;
        }
        if let Some(road) = self.off_road(me, &leg, done, &from, &to) {
            lead.progress = Progress::Lost(road);
            return lead;
        }
        self.gather_speed(&mut lead, here, speed, boost, mobility);
        lead
    }

    fn passed(&self, me: &Car) -> bool {
        let from = self.points[self.next - 1];
        let to = self.points[self.next];
        let leg = Leg::new(from.at, to.at);
        let done = leg.along(me.position);
        let height = (me.position.y - to.at.y).abs();
        if is_special(to.kind) {
            return me.grounded
                && height < 6.0
                && (done > leg.length * 0.6 || me.position.distance(to.at) < to.accept * 2.0);
        }
        if height > 6.0 {
            return false;
        }
        if is_special(self.points[self.next + 1].kind) {
            // A take-off point has to be crossed, not approached.
            return done > leg.length - 0.8 && leg.aside(me.position).abs() < to.room + 1.0;
        }
        done > leg.length - to.accept && leg.aside(me.position).abs() < to.room + 4.0
            || me.position.distance(to.at) < to.accept
    }

    /// Notices that the car is not where the way says it should be.
    fn off_road(
        &mut self,
        me: &Car,
        leg: &Leg,
        done: f32,
        from: &Waypoint,
        to: &Waypoint,
    ) -> Option<Option<u32>> {
        if !me.grounded {
            return None;
        }
        let special = is_special(to.kind);
        let lost = if special {
            let floor = from.at.y.min(to.at.y);
            me.position.y < floor - 7.0 || (done > leg.length + 12.0)
        } else {
            let share = (done / leg.length.max(0.1)).clamp(0.0, 1.0);
            let height = from.at.y + (to.at.y - from.at.y) * share;
            (me.position.y - height).abs() > 6.5
                || leg.aside(me.position).abs() > to.room + 9.0
                || (done < -22.0 && self.backing.is_none())
        };
        if lost {
            self.lost_for += TICK;
        } else {
            self.lost_for = 0.0;
        }
        (self.lost_for > LOST_AFTER).then_some(if special { to.road } else { None })
    }

    /// Pulls the point being steered at back towards the next corner if the straight line to it
    /// would leave the road on the inside of that corner.
    fn round_the_corner(&self, here: Vec3, point: Vec3, leg: usize, half: f32) -> Vec3 {
        let cut = |to: Vec3, corner: Vec3| Leg::new(here, to).aside(corner).abs();
        for corner in self.next..leg {
            let (to, after) = (self.points[corner], self.points[corner + 1]);
            let play = (to.room.min(after.room) - half).max(0.4);
            if cut(point, to.at) <= play {
                continue;
            }
            let most = if corner + 1 == leg {
                (point - to.at).with_y(0.0).length()
            } else {
                (after.at - to.at).with_y(0.0).length()
            };
            let way = (after.at - to.at).normalize_or_zero();
            return [0.7, 0.45, 0.25, 0.1]
                .into_iter()
                .map(|share| to.at + way * most * share)
                .find(|nearer| cut(*nearer, to.at) <= play)
                .unwrap_or(to.at);
        }
        point
    }

    /// The point on the way a few car lengths ahead. Whoever steers slowly looks farther.
    fn pursuit(&self, here: Vec3, done: f32, speed: f32, mobility: &Mobility) -> Vec3 {
        let ahead = speed.abs() * (0.16 + 0.6 * mobility.steer_lag);
        let mut reach = (4.0 + ahead + mobility.length * 0.35).clamp(7.0, 30.0);
        let mut index = self.next;
        let mut start = done.max(0.0);
        loop {
            let leg = Leg::new(self.points[index - 1].at, self.points[index].at);
            let left = leg.length - start;
            if reach <= left || index + 1 == self.points.len() {
                let t = ((start + reach) / leg.length.max(0.1)).min(1.0);
                let point = leg.from.lerp(leg.to, t);
                let point = self.round_the_corner(here, point, index, mobility.width * 0.5);
                // Too close to steer at sensibly: look past it.
                if point.distance(here) < 2.0 {
                    return here + leg.direction * 4.0;
                }
                return point;
            }
            reach -= left.max(0.0);
            start = 0.0;
            index += 1;
        }
    }

    /// Makes sure a jump ahead is taken fast enough: with boost if needed, and by backing up when
    /// there is not enough road left to accelerate.
    fn gather_speed(
        &mut self,
        lead: &mut Lead,
        here: Vec3,
        speed: f32,
        boost: f32,
        mobility: &Mobility,
    ) {
        let Some((edge, need, road)) = self.jump_ahead(here) else {
            self.backing = None;
            return;
        };
        let leg = Leg::new(self.points[edge].at, self.points[edge + 1].at);
        let distance = -leg.along(here);
        if distance > 90.0 {
            return;
        }
        let steep = 0.0;
        if mobility.sprint(speed, distance, steep, 0.0) < need {
            lead.boost = true;
        }
        lead.slowest = lead.slowest.max(
            (need * need - 2.0 * mobility.acceleration * 0.45 * distance)
                .max(0.0)
                .sqrt(),
        );
        lead.straight |= distance < 12.0;

        // Only decide this close to the edge and lined up with it.
        let aside = leg.aside(here).abs();
        if self.backing.is_none()
            && distance < 30.0
            && aside < 6.0
            && speed < need * 0.8
            && mobility.sprint(speed, distance, steep, boost) < need * 0.96
        {
            let wanted = (1..12)
                .map(|i| i as f32 * 8.0)
                .find(|d| mobility.sprint(3.0, *d, steep, boost) > need * 1.02);
            match wanted {
                Some(wanted) if wanted > distance => self.backing = Some((wanted, 0.0)),
                Some(_) => {}
                None => lead.progress = Progress::Lost(road),
            }
        }
        if let Some((wanted, since)) = &mut self.backing {
            *since += TICK;
            if distance > *wanted || *since > BACKING_LIMIT {
                self.backing = None;
                return;
            }
            lead.point = leg.from - leg.direction * (*wanted + 6.0);
            lead.reverse = true;
            lead.fastest = 18.0;
            lead.slowest = 0.0;
            lead.boost = false;
            lead.straight = true;
        }
    }

    /// The next take-off within the next few points: its index, the speed it needs and its road.
    fn jump_ahead(&self, here: Vec3) -> Option<(usize, f32, Option<u32>)> {
        let mut distance = 0.0;
        for index in self.next..self.points.len() - 1 {
            distance += if index == self.next {
                here.distance(self.points[index].at)
            } else {
                self.points[index - 1].at.distance(self.points[index].at)
            };
            if distance > 110.0 {
                return None;
            }
            if let LinkKind::Jump { min_speed } = self.points[index + 1].kind {
                return Some((index, min_speed * JUMP_RESERVE, self.points[index + 1].road));
            }
        }
        None
    }
}

/// One straight piece of a way, measured in plan view.
struct Leg {
    from: Vec3,
    to: Vec3,
    direction: Vec3,
    length: f32,
}

impl Leg {
    fn new(from: Vec3, to: Vec3) -> Self {
        let flat = (to - from).with_y(0.0);
        Self {
            from,
            to,
            direction: flat.normalize_or(Vec3::NEG_Z),
            length: flat.length(),
        }
    }

    /// Distance covered along the leg.
    fn along(&self, point: Vec3) -> f32 {
        (point - self.from).dot(self.direction)
    }

    /// Distance to the side, positive on the right.
    fn aside(&self, point: Vec3) -> f32 {
        let right = Vec3::new(-self.direction.z, 0.0, self.direction.x);
        (point - self.from).dot(right)
    }
}

/// Whether the car already is on this road, so there is no need to go back to its start.
fn already_on(map: &RoadMap, index: u32, position: Vec3) -> bool {
    let road = &map.roads[index as usize];
    if road.is_special() {
        return false;
    }
    let (a, b) = (map.node(road.from), map.node(road.to));
    let leg = Leg::new(a.position, b.position);
    let done = leg.along(position);
    let share = done / leg.length.max(0.1);
    let height = a.position.y + (b.position.y - a.position.y) * share.clamp(0.0, 1.0);
    (0.0..=1.0).contains(&share)
        && leg.aside(position).abs() < road.width * 0.5 + 1.0
        && (position.y - height).abs() < 4.0
}

/// A narrow road begins at the last point and leads to `next`. Whoever comes from the side gets a
/// point in front of it first. The middle of the car may be up to `free` away from its start.
fn line_up(points: &mut Vec<Waypoint>, free: f32, next: Vec3) {
    let [.., before, start] = points[..] else {
        return;
    };
    let (coming, going) = (Leg::new(before.at, start.at), Leg::new(start.at, next));
    let distance = free.min(LINE_UP);
    let turn = coming.direction.angle_between(going.direction);
    if start.kind != LinkKind::Drive
        || !FROM_THE_SIDE.contains(&turn)
        || distance < 6.0
        // Who already stands at the beginning does not drive away from it first.
        || coming.length < distance * 1.5
    {
        return;
    }
    let ahead = Waypoint {
        at: start.at - going.direction * distance,
        accept: 3.0,
        fixed: true,
        ..start
    };
    points.insert(points.len() - 1, ahead);
}

/// Pulls corners towards the inside as far as the width of the road allows.
fn round_off(points: &mut [Waypoint], half_width: f32) {
    let original: Vec<Vec3> = points.iter().map(|p| p.at).collect();
    for _ in 0..4 {
        for i in 1..points.len().saturating_sub(1) {
            // The ends of ramps, jumps and boosters stay where they are.
            let bound = points[i].fixed || points[i - 1].fixed;
            if bound || points[i].kind != LinkKind::Drive || points[i + 1].kind != LinkKind::Drive {
                continue;
            }
            let room = points[i].room.min(points[i + 1].room);
            let limit = (room - half_width - SIDE_SPACE).clamp(0.0, 12.0);
            let middle = (points[i - 1].at + points[i + 1].at) * 0.5;
            let wanted = points[i].at.lerp(middle, 0.5);
            let shift = (wanted - original[i]).with_y(0.0).clamp_length_max(limit);
            points[i].at = original[i] + shift;
        }
    }
}

/// Sets how fast (and how slow) every point can be passed.
fn plan_speeds(points: &mut [Waypoint], mobility: &Mobility, half_width: f32, cornering: f32) {
    let count = points.len();
    for point in points.iter_mut().skip(1) {
        if !is_special(point.kind) {
            point.cap = NARROW_SPEED + SPACE_SPEED * (point.room - half_width).max(0.0);
        }
    }
    for i in 1..count - 1 {
        let before = Leg::new(points[i - 1].at, points[i].at);
        let after = Leg::new(points[i].at, points[i + 1].at);
        let turn = before.direction.angle_between(after.direction);
        if turn > 0.12 {
            let space = points[i].room.min(points[i + 1].room) - half_width;
            let cornering = if space < EDGY {
                cornering.min(EDGY_CORNERING)
            } else {
                cornering
            };
            let slack = space.max(0.6) + 0.5;
            let by_width = slack / (1.0 - (turn * 0.5).cos()).max(1e-3);
            let by_length = 0.7 * before.length.min(after.length).max(3.0)
                / (turn * 0.5).tan().clamp(0.05, 20.0);
            let radius = by_width.min(by_length.max(slack));
            // The more slippery side of the corner counts.
            let bend = mobility
                .on(points[i].ground)
                .bend_speed(radius)
                .min(mobility.on(points[i + 1].ground).bend_speed(radius));
            // A truck rolls on for a while before its wheels are turned.
            let late = if bend < mobility.top_speed {
                (1.5 - 2.0 * mobility.steer_lag).clamp(0.6, 1.0)
            } else {
                1.0
            };
            points[i].fastest = points[i].fastest.min((bend * cornering * late).max(6.0));
        }
        match points[i + 1].kind {
            LinkKind::Jump { min_speed } => {
                points[i].slowest = min_speed * JUMP_RESERVE;
                points[i].fastest = points[i].fastest.max(min_speed * 1.1).min(min_speed * 1.45);
                points[i].cap = points[i].cap.max(min_speed * 1.45);
            }
            LinkKind::Drop => {
                let ideal = drop_speed(points[i].at, points[i + 1].at, mobility.fall());
                points[i].slowest = (ideal * 0.55).clamp(6.0, 26.0);
                points[i].fastest = points[i].fastest.min((ideal * 1.2).max(9.0));
            }
            LinkKind::Ramp => {
                // Momentum for what the motor cannot do alone.
                let rise = points[i + 1].at.y - points[i].at.y;
                let length = points[i].at.distance(points[i + 1].at).max(0.1);
                let slope = (rise / length).clamp(-1.0, 1.0);
                let lack = 2.5 - mobility.on(points[i + 1].ground).pull(6.0, slope);
                if lack > 0.0 {
                    let momentum = (2.0 * lack * length * 1.2).sqrt();
                    points[i].slowest = momentum;
                    points[i + 1].cap = points[i + 1].cap.max(momentum);
                }
            }
            _ => {}
        }
    }
    let motor = mobility.acceleration * 0.5;
    for i in (1..count - 1).rev() {
        let gap = points[i].at.distance(points[i + 1].at);
        let brakes = mobility.on(points[i + 1].ground).usable_braking();
        if !is_special(points[i + 1].kind) {
            let brake_from = (points[i + 1].fastest.powi(2) + 2.0 * brakes * gap).sqrt();
            points[i].fastest = points[i].fastest.min(brake_from).min(points[i + 1].cap);
            let needed = (points[i + 1].slowest.powi(2) - 2.0 * motor * gap)
                .max(0.0)
                .sqrt();
            points[i].slowest = points[i].slowest.max(needed);
        }
        points[i].slowest = points[i].slowest.min(points[i].fastest);
        // A run-up is faster than comfortable.
        points[i].cap = points[i].cap.max(points[i].slowest);
    }
}

/// Speed over the edge that lands a car on the target below. `pull` is how hard it falls.
pub fn drop_speed(edge: Vec3, landing: Vec3, pull: f32) -> f32 {
    let fall = (edge.y - landing.y).max(0.5);
    let away = (landing - edge).with_y(0.0).length();
    away / (2.0 * fall / pull).sqrt()
}

#[cfg(test)]
pub(crate) mod tests;
