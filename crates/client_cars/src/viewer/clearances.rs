//! Checks that everything fits together on every vehicle and lists what does not: wheels that cut into
//! fenders, guns that swing through roofs, items that float above their mount or sit on an antenna.
//!
//! `--scene viewer --model clearances` for all shells, `clearances:brickhouse` for one. The list is in
//! the log; there is nothing to see. It is no test, because a model in progress may have faults.

use super::scene_details;
use crate::vehicles::{barrel_pitch, headroom};
use asset_gen::prelude::*;
use asset_gen::tactical;
use asset_gen::weapons::{WeaponModel, WeaponPose};
use asset_gen::wheels::{Anchor, Turn, When, rim_style, running_gear, same_name};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use client_base::cli::Args;
use core_sim::prelude::*;
use std::f32::consts::TAU;

/// Things may go this deep into each other, or hover this high, before it is worth a look.
const BITE: f32 = 0.06;
const HOVER: f32 = 0.08;
/// Bolted-on bases are sunk a little on purpose.
const SUNK: f32 = 0.3;
/// Width of a column of [`Columns`], and the largest gap between sample points of the body.
const CELL: f32 = 0.08;
/// Slices of a wheel along its axle.
const SLICES: usize = 12;
/// Directions in which the outline of a track pod is measured. It is a triangle, not a box.
const SIDES: usize = 32;
/// Nodes that belong to the wheels and may touch them.
const SUSPENSION: [&str; 6] = ["Arm", "Hub", "Shock", "Link", "Axle", "Shaft"];

/// Every triangle of a model in the axes of the car, with the node it belongs to.
struct Shape {
    names: Vec<String>,
    triangles: Vec<([Vec3; 3], usize)>,
}

impl Shape {
    fn of(data: &ModelData, wanted: impl Fn(&[&str]) -> bool) -> Self {
        let mut triangles = Vec::new();
        for (index, node) in data.nodes.iter().enumerate() {
            let mut line = vec![node.name.as_str()];
            let mut above = node.parent;
            while let Some(i) = above {
                line.push(data.nodes[i].name.as_str());
                above = data.nodes[i].parent;
            }
            if !wanted(&line) {
                continue;
            }
            let at = data.global(index);
            for primitive in node.lods.first().into_iter().flatten() {
                let mesh = &primitive.mesh;
                triangles.extend(mesh.indices.as_chunks::<3>().0.iter().map(|corner| {
                    let place = |i: u32| at.transform_point(mesh.positions[i as usize]);
                    (
                        [place(corner[0]), place(corner[1]), place(corner[2])],
                        index,
                    )
                }));
            }
        }
        let names = data.nodes.iter().map(|n| n.name.clone()).collect();
        Self { names, triangles }
    }

    /// Points on the surface, none further than a cell from the next.
    fn samples(&self) -> Vec<(Vec3, usize)> {
        let mut points = Vec::new();
        for ([a, b, c], node) in &self.triangles {
            let longest = (b - a).length().max((c - b).length()).max((a - c).length());
            let steps = (longest / CELL).ceil().clamp(1.0, 60.0) as u32;
            for i in 0..=steps {
                for j in 0..=steps - i {
                    let (u, v) = (i as f32 / steps as f32, j as f32 / steps as f32);
                    points.push((a + (b - a) * u + (c - a) * v, *node));
                }
            }
        }
        points
    }
}

/// A model seen from above as a grid of columns. Each knows the heights at which a line from below
/// leaves (`true`) or enters the model, so it can tell inside from outside, also under an overhang.
struct Columns {
    low: Vec2,
    wide: usize,
    cells: Vec<Vec<(f32, bool, usize)>>,
}

impl Columns {
    fn new(shape: &Shape) -> Self {
        let points = shape.triangles.iter().flat_map(|(t, _)| t);
        let (mut low, mut high) = (Vec2::MAX, Vec2::MIN);
        for p in points {
            low = low.min(p.xz());
            high = high.max(p.xz());
        }
        if low.x > high.x {
            (low, high) = (Vec2::ZERO, Vec2::ZERO);
        }
        let count = ((high - low) / CELL).ceil().as_uvec2() + 1;
        let wide = count.x as usize;
        let mut cells = vec![Vec::new(); wide * count.y as usize];
        for ([a, b, c], node) in &shape.triangles {
            let (pa, pb, pc) = (a.xz(), b.xz(), c.xz());
            let area = (pb - pa).perp_dot(pc - pa);
            if area.abs() < 1e-7 {
                continue;
            }
            let from = ((pa.min(pb).min(pc) - low) / CELL).floor().as_uvec2();
            let to = ((pa.max(pb).max(pc) - low) / CELL).ceil().as_uvec2();
            for z in from.y..=to.y.min(count.y - 1) {
                for x in from.x..=to.x.min(count.x - 1) {
                    // Off the exact grid, so that no line runs along an edge.
                    let p = low + (Vec2::new(x as f32, z as f32) + 0.4637) * CELL;
                    let v = (p - pa).perp_dot(pc - pa) / area;
                    let w = (pb - pa).perp_dot(p - pa) / area;
                    if v >= 0.0 && w >= 0.0 && v + w <= 1.0 {
                        let y = a.y + (b.y - a.y) * v + (c.y - a.y) * w;
                        cells[z as usize * wide + x as usize].push((y, area < 0.0, *node));
                    }
                }
            }
        }
        Self { low, wide, cells }
    }

    fn column(&self, at: Vec3) -> &[(f32, bool, usize)] {
        let cell = ((at.xz() - self.low) / CELL).floor();
        if cell.min_element() < 0.0 || cell.x as usize >= self.wide {
            return &[];
        }
        let index = cell.y as usize * self.wide + cell.x as usize;
        self.cells.get(index).map_or(&[], Vec::as_slice)
    }

    /// How deep a point is inside the model, from above, and in which node.
    fn depth(&self, at: Vec3) -> Option<(f32, usize)> {
        let above = || self.column(at).iter().filter(|(y, ..)| *y > at.y);
        let inside = above()
            .map(|(_, leaves, _)| if *leaves { 1 } else { -1 })
            .sum::<i32>()
            > 0;
        inside
            .then(|| above().filter(|(_, leaves, _)| *leaves))?
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(y, _, node)| (y - at.y, *node))
    }
}

/// Sample points of a surface by the cell they are in, for the distance to it in any direction.
struct Skin(HashMap<IVec3, Vec<Vec3>>);

impl Skin {
    /// Cells looked at in every direction: further away is simply far.
    const REACH: i32 = 6;

    fn new(shape: &Shape) -> Self {
        let mut cells: HashMap<IVec3, Vec<Vec3>> = HashMap::default();
        for (point, _) in shape.samples() {
            cells.entry(Self::cell(point)).or_default().push(point);
        }
        Self(cells)
    }

    fn cell(at: Vec3) -> IVec3 {
        (at / CELL).floor().as_ivec3()
    }

    /// Distance to the surface among the cells `ring` steps away.
    fn at_ring(&self, at: Vec3, ring: i32) -> Option<f32> {
        let middle = Self::cell(at);
        let range = || -ring..=ring;
        let cells =
            range().flat_map(|x| range().flat_map(move |y| range().map(move |z| (x, y, z))));
        cells
            .filter(|(x, y, z)| x.abs().max(y.abs()).max(z.abs()) == ring)
            .filter_map(|(x, y, z)| self.0.get(&(middle + IVec3::new(x, y, z))))
            .flatten()
            .map(|p| p.distance(at))
            .min_by(f32::total_cmp)
    }

    /// Distance from the nearest of these points to the surface.
    fn distance(&self, points: &[Vec3]) -> f32 {
        for ring in 0..=Self::REACH {
            let near = points.iter().filter_map(|p| self.at_ring(*p, ring));
            if let Some(near) = near.min_by(f32::total_cmp) {
                return near;
            }
        }
        Self::REACH as f32 * CELL
    }
}

/// The deepest cut between two things and where it happens.
#[derive(Default)]
struct Worst(Option<(f32, String)>);

impl Worst {
    fn note(&mut self, depth: f32, what: impl FnOnce() -> String) {
        if self.0.as_ref().is_none_or(|(d, _)| *d < depth) {
            self.0 = Some((depth, what()));
        }
    }

    fn report(self, limit: f32, what: &str, faults: &mut Vec<String>) {
        if let Some((depth, place)) = self.0.filter(|(d, _)| *d > limit) {
            faults.push(format!("{what} {depth:.2} into {place}"));
        }
    }
}

/// Wheels in every position they can take, against the body.
fn wheels(shell: Shell, body: &ModelData, faults: &mut Vec<String>) {
    let spec = shell.spec();
    let shape = Shape::of(body, |line| {
        !line
            .iter()
            .any(|name| SUSPENSION.iter().any(|s| name.starts_with(s)))
    });
    let samples = shape.samples();
    let ways: [Vec2; SIDES] =
        std::array::from_fn(|k| Vec2::from_angle(TAU * k as f32 / SIDES as f32));
    for drivetrain in Drivetrain::ALL.into_iter().filter(|d| d.fits(shell)) {
        let gear = running_gear(shell, drivetrain, rim_style(shell, &PaintJob::default()));
        for (index, wheel) in spec
            .wheels
            .iter()
            .enumerate()
            .filter(|(_, w)| w.radius > 0.0)
        {
            let mut radius = [0.0_f32; SLICES];
            let mut half = 0.0_f32;
            let mut outline = [0.0_f32; SIDES];
            let mut pod = false;
            for part in &gear.parts {
                if part.anchor != Anchor::Wheel(index) || part.when == When::Popped {
                    continue;
                }
                pod |= matches!(part.turn, Turn::Belt { .. });
                let at = part.pose(0.0, 0.0);
                let Some(mesh) = part.shapes.first().and_then(|s| s.lods.first()) else {
                    continue;
                };
                let slice = wheel.width * 1.4 / SLICES as f32;
                for p in mesh.positions.iter().map(|p| at.transform_point(*p)) {
                    for (reach, way) in outline.iter_mut().zip(ways) {
                        *reach = reach.max(p.yz().dot(way));
                    }
                    half = half.max(p.x.abs());
                    let i = (p.x / slice + SLICES as f32 / 2.0) as usize;
                    let r = &mut radius[i.min(SLICES - 1)];
                    *r = r.max(p.yz().length());
                }
            }
            let mut worst = Worst::default();
            let lock = (spec.steer_degrees.to_radians() * wheel.steer).abs();
            let up = wheel.travel.min(headroom(shell));
            for lift in [0.0, up, -wheel.travel * 0.6] {
                for steer in [0.0, lock, -lock] {
                    let at = Transform::from_translation(wheel.pos + Vec3::Y * lift)
                        .with_rotation(Quat::from_rotation_y(steer));
                    let back = at.compute_affine().inverse();
                    for (point, node) in &samples {
                        let p = back.transform_point3(*point);
                        let depth = if pod {
                            let inside = half - p.x.abs();
                            if inside <= BITE {
                                continue;
                            }
                            let sides = outline.iter().zip(ways);
                            let sides = sides.map(|(reach, way)| reach - p.yz().dot(way));
                            sides.fold(inside, f32::min)
                        } else {
                            let slice = wheel.width * 1.4 / SLICES as f32;
                            let i = p.x / slice + SLICES as f32 / 2.0;
                            if i < 0.0 || i as usize >= SLICES {
                                continue;
                            }
                            (radius[i as usize] - p.yz().length()).min(half - p.x.abs())
                        };
                        if depth > BITE {
                            worst.note(depth, || {
                                format!(
                                    "{} at {point:.1} (lift {lift:.2}, steer {:.0} degrees)",
                                    shape.names[*node],
                                    steer.to_degrees()
                                )
                            });
                        }
                    }
                }
            }
            worst.report(BITE, &format!("{drivetrain:?} wheel {index} cuts"), faults);
        }
    }
}

/// The vertices of a weapon on the car, for one pose.
fn vertices(weapon: &WeaponModel, base: Transform, pose: &WeaponPose) -> Vec<Vec3> {
    let mut places: Vec<Transform> = Vec::new();
    let mut points = Vec::new();
    for (index, node) in weapon.data.nodes.iter().enumerate() {
        let above = node.parent.map_or(base, |p| places[p]);
        let at = above * weapon.local(index, pose);
        places.push(at);
        for primitive in node.lods.first().into_iter().flatten() {
            let step = primitive.mesh.positions.len() / 1500 + 1;
            let some = primitive.mesh.positions.iter().step_by(step);
            points.extend(some.map(|p| at.transform_point(*p)));
        }
    }
    points
}

fn load(slug: &str) -> Option<WeaponModel> {
    let path = asset_gen::assets_dir().join(format!("models/weapons/{slug}.glb"));
    Some(WeaponModel::from_data(slug, load_glb(path).ok()?))
}

/// Where a gun or an item stands on a car, and how large it is there.
fn seat(shell: Shell, at: Vec3) -> Transform {
    Transform::from_translation(at).with_scale(Vec3::splat(shell.spec().mount_scale))
}

/// Antennas are thin and bend, so nothing else is measured against them.
fn is_antenna(line: &[&str]) -> bool {
    line.iter().any(|name| name.starts_with("Antenna"))
}

/// How deep any of these points of a car is inside an item that stands at `seat`.
fn pierced(points: &[(Vec3, usize)], item: &ModelData, seat: Transform) -> Worst {
    let shape = Shape::of(item, |_| true);
    let (columns, skin) = (Columns::new(&shape), Skin::new(&shape));
    let back = seat.compute_affine().inverse();
    let mut worst = Worst::default();
    for (point, _) in points {
        let inside = back.transform_point3(*point);
        if let Some((_, node)) = columns.depth(inside) {
            let depth = skin.distance(&[inside]) * seat.scale.x;
            worst.note(depth, || format!("{} at {point:.1}", shape.names[node]));
        }
    }
    worst
}

/// Guns all the way round and items at rest and at work, against the body.
fn weapons(shell: Shell, body: &ModelData, faults: &mut Vec<String>) {
    let spec = shell.spec();
    let on_turret = |line: &[&str]| line.contains(&"Turret");
    let turret = body.find("Turret").map(|i| body.global(i).translation);
    let hull = Shape::of(body, |line| !is_antenna(line) && !on_turret(line));
    let whole = Shape::of(body, |line| !is_antenna(line));
    let antennas = Shape::of(body, is_antenna).samples();
    let (hull_columns, columns) = (Columns::new(&hull), Columns::new(&whole));
    let (hull_skin, skin) = (Skin::new(&hull), Skin::new(&whole));
    let hovers = |points: &[Vec3]| {
        let sunk = points.iter().any(|p| columns.depth(*p).is_some());
        Some(skin.distance(points)).filter(|gap| !sunk && *gap > HOVER)
    };
    let [sides, down, up] = spec.turret_limits.map(f32::to_radians);
    let low = barrel_pitch(shell, -down.abs());
    for gun in PrimaryWeapon::ALL {
        let Some(weapon) = load(gun.slug()) else {
            continue;
        };
        let base = seat(shell, spec.primary_mount);
        let rest = vertices(&weapon, base, &WeaponPose::default());
        if let Some(gap) = hovers(&rest) {
            faults.push(format!("{} hovers {gap:.2} away from the body", gun.slug()));
        }
        // What does not turn may be sunk into the roof, so the rest position sets the limit.
        let mut worst = Worst::default();
        for step in -12..=12 {
            let yaw = sides * step as f32 / 12.0;
            for pitch in [low, 0.0, up] {
                let (base, yaw_inside) = match turret {
                    Some(at) => {
                        let turn = Transform::from_translation(at)
                            .with_rotation(Quat::from_rotation_y(yaw));
                        (turn * Transform::from_translation(-at) * base, 0.0)
                    }
                    None => (base, yaw),
                };
                let pose = WeaponPose {
                    yaw: yaw_inside,
                    pitch,
                    ..default()
                };
                for point in vertices(&weapon, base, &pose) {
                    if let Some((_, node)) = hull_columns.depth(point) {
                        worst.note(hull_skin.distance(&[point]), || {
                            format!(
                                "{} at {point:.1} (yaw {:.0}, pitch {:.0} degrees)",
                                hull.names[node],
                                yaw.to_degrees(),
                                pitch.to_degrees()
                            )
                        });
                    }
                }
            }
        }
        worst.report(SUNK, &format!("{} goes", gun.slug()), faults);
    }
    for item in SecondaryWeapon::ALL.into_iter().filter(|i| i.fits(shell)) {
        let Ok(weapon) = tactical::mounted(item, shell) else {
            continue;
        };
        let base = seat(shell, item.mount(shell));
        for open in [0.0, 1.0] {
            let pose = WeaponPose { open, ..default() };
            let points = vertices(&weapon, base, &pose);
            let mut worst = Worst::default();
            for point in &points {
                if let Some((_, node)) = columns.depth(*point) {
                    let depth = skin.distance(&[*point]);
                    worst.note(depth, || format!("{} at {point:.1}", whole.names[node]));
                }
            }
            let state = if open > 0.0 { "open " } else { "" };
            worst.report(SUNK, &format!("{} {state}goes", item.slug()), faults);
            let mut posed = weapon.data.clone();
            for (index, node) in posed.nodes.iter_mut().enumerate() {
                node.transform = weapon.local(index, &pose);
            }
            let what = format!("an antenna sticks in the {state}{}:", item.slug());
            pierced(&antennas, &posed, base).report(BITE, &what, faults);
            if open == 0.0 && hovers(&points).is_some() {
                // A flat base may touch the body between its corners, so all of it is measured now.
                let all = Shape::of(&posed, |_| true).samples();
                let all: Vec<Vec3> = all.iter().map(|(p, _)| base.transform_point(*p)).collect();
                if let Some(gap) = hovers(&all) {
                    faults.push(format!(
                        "{} hovers {gap:.2} away from the body",
                        item.slug()
                    ));
                }
            }
        }
    }
}

/// Lists everything that does not fit.
pub fn show(args: Res<Args>) {
    let wanted = scene_details(&args);
    for shell in Shell::ALL {
        if !wanted.is_empty() && !same_name(wanted, shell.slug()) {
            continue;
        }
        let path = asset_gen::assets_dir().join(format!("models/vehicles/{}.glb", shell.slug()));
        let Ok(body) = load_glb(path) else {
            info!("{}: no model yet", shell.slug());
            continue;
        };
        let mut faults = Vec::new();
        wheels(shell, &body, &mut faults);
        weapons(shell, &body, &mut faults);
        info!("{}: {} things do not fit", shell.slug(), faults.len());
        for fault in faults {
            warn!("{}: {fault}", shell.slug());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_gen::mesh::rounded_box;
    use asset_gen::model::{ModelNode, ModelPrimitive};

    fn block(name: &str, half: Vec3, at: Vec3) -> ModelNode {
        ModelNode {
            name: name.into(),
            parent: None,
            transform: Transform::from_translation(at),
            lods: vec![vec![ModelPrimitive {
                mesh: rounded_box(half, 0.05, 2),
                surface: SurfaceKind::Chrome.into(),
            }]],
        }
    }

    #[test]
    fn columns_tell_inside_from_outside_and_from_under_a_roof() {
        let data = ModelData {
            nodes: vec![
                block("Body", Vec3::new(1.0, 0.5, 2.0), Vec3::Y * 0.5),
                block("Roof", Vec3::new(1.0, 0.1, 1.0), Vec3::Y * 3.0),
            ],
            ..default()
        };
        let shape = Shape::of(&data, |_| true);
        let columns = Columns::new(&shape);
        let (depth, node) = columns.depth(Vec3::new(0.2, 0.7, 0.3)).unwrap();
        assert!((depth - 0.3).abs() < 1e-3 && shape.names[node] == "Body");
        let under = Vec3::new(0.2, 2.0, 0.3);
        assert!(columns.depth(under).is_none(), "under the roof is outside");
        let skin = Skin::new(&shape);
        let beside = [Vec3::new(1.2, 0.5, 0.0), Vec3::new(9.0, 0.5, 0.0)];
        assert!((skin.distance(&beside) - 0.2).abs() < 0.05);
        assert_eq!(skin.distance(&beside[1..]), Skin::REACH as f32 * CELL);
        assert!(columns.depth(Vec3::new(5.0, 0.5, 0.0)).is_none());
    }

    #[test]
    fn an_antenna_through_an_item_is_a_fault() {
        let thin = Vec3::new(0.05, 1.0, 0.05);
        let car = ModelData {
            nodes: vec![
                block("Body", Vec3::ONE, Vec3::Y),
                block("Antenna_Left", thin, Vec3::new(-0.6, 3.0, 0.0)),
            ],
            ..default()
        };
        let whip = Shape::of(&car, is_antenna).samples();
        assert!(!whip.is_empty() && whip.iter().all(|(p, _)| p.y > 1.9));
        // A rack twice as large as its model, half a unit to each side of its mount.
        let rack = ModelData {
            nodes: vec![block("Rack", Vec3::splat(0.25), Vec3::ZERO)],
            ..default()
        };
        let seat = |x: f32| Transform {
            translation: Vec3::new(x, 3.0, 0.0),
            scale: Vec3::splat(2.0),
            ..default()
        };
        let (depth, place) = pierced(&whip, &rack, seat(-0.4)).0.unwrap();
        // Its axis stands 0.3 inside. The skin is a net of points, so it may count a little more.
        assert!(depth > 0.25 && depth < 0.6, "{depth}");
        assert!(place.starts_with("Rack"), "{place}");
        assert!(pierced(&whip, &rack, seat(0.4)).0.is_none());
    }
}
