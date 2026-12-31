//! What a vehicle stands on, as a model of the rig: the parts that `asset_gen::wheels` makes, hung on
//! one pivot per wheel and per track.
//!
//! The generator knows how its parts move; this file only tells it how far everything has rolled.
//! Where it has nothing for a shell yet, plain boxes take the place.

use super::bake::levels_of;
use super::model::{LoadedGroup, LoadedModel, LoadedNode, LoadedShape, ModelAsset, Role};
use super::pose::Motion;
use asset_gen::mesh::{MeshData, lathe, rounded_box};
use asset_gen::surface::SurfaceKind;
use asset_gen::wheels::{
    Anchor, GearPart, RimStyle, RunningGear, Shape, Side, Turn, When, running_gear,
};
use bevy::prelude::*;
use core_sim::loadout::Drivetrain;
use core_sim::shells::{DriveKind, MAX_WHEELS, Shell, ShellSpec};
use core_sim::vehicle::Wheels;
use std::collections::HashSet;
use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

/// Makes the gear of a shell. Slow the first time, so it belongs on a worker thread.
pub fn load(shell: Shell, drivetrain: Drivetrain, style: RimStyle) -> LoadedModel {
    let mut gear = running_gear(shell, drivetrain, style);
    if gear.parts.is_empty() {
        gear.parts = box_parts(shell.spec());
    }
    let pivot = |name: String, role: Role, at: Vec3| LoadedNode {
        name,
        parent: None,
        role,
        rest: Transform::from_translation(at),
        rest_global: Transform::from_translation(at),
        bounds: default(),
        groups: Vec::new(),
    };
    let wheels = shell.spec().wheels;
    // Every wheel has a pivot, whatever hangs on it.
    let mut nodes: Vec<LoadedNode> = wheels
        .iter()
        .enumerate()
        .map(|(i, w)| pivot(format!("Wheel_{i}"), Role::Wheel(i as u8), w.pos))
        .collect();
    for (name, right) in [("Belt_L", false), ("Belt_R", true)] {
        nodes.push(pivot(name.into(), Role::Belt { right }, Vec3::ZERO));
    }
    let mut known = HashSet::new();
    for (index, part) in gear.parts.iter_mut().enumerate() {
        let parent = match part.anchor {
            Anchor::Wheel(i) if i < wheels.len() => i,
            Anchor::Wheel(_) => continue,
            Anchor::Track(side) => wheels.len() + usize::from(side == Side::Right),
        };
        let rest = part.pose(0.0, 0.0);
        let Some((lo, hi)) = part.shapes.first().and_then(|s| s.lods.first()?.bounds()) else {
            continue;
        };
        let kind = part.surface.kind;
        let shapes = part.shapes.iter().map(|shape| LoadedShape {
            // Left and right wheels are the same shape: it is only prepared once.
            levels: if known.insert(shape.key.clone()) {
                levels_of(&shape.lods, kind)
            } else {
                Vec::new()
            },
            key: Some(shape.key.clone()),
        });
        let shapes = shapes.collect();
        nodes.push(LoadedNode {
            name: part.name.into(),
            parent: Some(parent),
            role: Role::Gear(index as u16),
            rest,
            rest_global: nodes[parent].rest_global * rest,
            bounds: (lo, hi),
            groups: vec![LoadedGroup {
                surface: part.surface,
                lamp: None,
                radius: ((hi - lo).length() / 2.0).max(0.05),
                local: Transform::IDENTITY,
                shapes,
            }],
        });
        // The graphics card has the triangles from here on; only the number of shapes still counts.
        for shape in &mut part.shapes {
            shape.lods = Arc::default();
        }
    }
    LoadedModel {
        nodes,
        gear: Some(gear),
        ..default()
    }
}

/// How far everything has rolled, in units: per wheel, then the left and the right track.
fn travel(gear: &RunningGear, spec: &ShellSpec, motion: &Motion) -> [f32; MAX_WHEELS + 2] {
    let mut travel = motion.belts;
    if spec.drive == DriveKind::Tracked {
        // Road wheels turn with the belt that runs over them.
        for (i, wheel) in spec.wheels.iter().enumerate() {
            travel[i] = motion.belts[MAX_WHEELS + usize::from(wheel.pos.x > 0.0)];
        }
        return travel;
    }
    for (i, wheel) in spec.wheels.iter().enumerate() {
        let pod = |p: &GearPart| p.anchor == Anchor::Wheel(i) && is_belt(p);
        if !gear.parts.iter().any(pod) {
            travel[i] = motion.spin[i] * wheel.radius;
        }
    }
    travel
}

fn is_belt(part: &GearPart) -> bool {
    matches!(part.turn, Turn::Belt { .. })
}

fn slot(anchor: Anchor) -> usize {
    match anchor {
        Anchor::Wheel(i) => i.min(MAX_WHEELS - 1),
        Anchor::Track(side) => MAX_WHEELS + usize::from(side == Side::Right),
    }
}

/// Transforms of all nodes relative to their parents. `popped` has a bit per flat tyre, `offset` moves
/// every wheel around its centre.
pub fn pose_gear(
    model: &ModelAsset,
    spec: &ShellSpec,
    motion: &Motion,
    popped: u16,
    offset: Transform,
) -> Vec<Transform> {
    let Some(gear) = &model.gear else {
        return model.nodes.iter().map(|n| n.rest).collect();
    };
    let mut wheels = Wheels::default();
    for (wheel, pose) in wheels.each.iter_mut().zip(&motion.pose.wheels) {
        wheel.compression = pose.height;
        wheel.steer = pose.steer;
    }
    let travel = travel(gear, spec, motion);
    let anchor = |anchor| gear.anchor_pose(anchor, &wheels, popped) * offset;
    model
        .nodes
        .iter()
        .map(|node| match node.role {
            Role::Wheel(n) => anchor(Anchor::Wheel(usize::from(n))),
            Role::Belt { right } => {
                anchor(Anchor::Track(if right { Side::Right } else { Side::Left }))
            }
            Role::Gear(n) => gear.parts.get(usize::from(n)).map_or(node.rest, |part| {
                part.pose(travel[slot(part.anchor)], motion.clock)
            }),
            _ => node.rest,
        })
        .collect()
}

/// The belts of a gear with the shape each has to show now: node and shape.
pub fn belt_shapes(
    model: &ModelAsset,
    spec: &ShellSpec,
    motion: &Motion,
) -> impl Iterator<Item = (usize, usize)> {
    let parts = model.gear.as_ref().map(|g| (g, travel(g, spec, motion)));
    model.nodes.iter().enumerate().filter_map(move |(i, node)| {
        let (gear, travel) = parts.as_ref()?;
        let Role::Gear(n) = node.role else {
            return None;
        };
        let part = gear.parts.get(usize::from(n)).filter(|p| is_belt(p))?;
        Some((i, part.shape_at(travel[slot(part.anchor)])))
    })
}

/// Length of a link of the tracks or pods.
pub fn link_pitch(gear: &RunningGear) -> Option<f32> {
    gear.parts.iter().find_map(|p| match p.turn {
        Turn::Belt { pitch } => Some(pitch),
        _ => None,
    })
}

/// Rollers, belts and hover pads as plain shapes, for shells the generator has nothing for.
fn box_parts(spec: &ShellSpec) -> Vec<GearPart> {
    let mut parts = Vec::new();
    let mut add = |name, anchor, center, turn, surface: SurfaceKind, mesh: MeshData| {
        parts.push(GearPart {
            name,
            anchor,
            center,
            rest: Quat::IDENTITY,
            turn,
            when: When::Always,
            surface: surface.into(),
            shapes: vec![Shape {
                key: format!("box:{name}:{}:{anchor:?}", spec.slug),
                lods: Arc::new(vec![mesh]),
            }],
        });
    };
    let lying = Transform::from_rotation(Quat::from_rotation_z(-FRAC_PI_2));
    let disc = |radius: f32, half: f32| {
        let outline = [
            Vec2::new(0.02, -half),
            Vec2::new(radius, -half),
            Vec2::new(radius, half),
            Vec2::new(0.02, half),
        ];
        lathe(&outline, 24)
    };
    for (i, wheel) in spec.wheels.iter().enumerate() {
        let anchor = Anchor::Wheel(i);
        let (r, half) = (wheel.radius, wheel.width / 2.0);
        if r <= 0.0 {
            let down = Vec3::NEG_Y * 0.1;
            let pad = SurfaceKind::BlackPlastic;
            add("pad", anchor, down, Turn::Still, pad, disc(half, 0.08));
            let glow = SurfaceKind::EnergyGlow;
            add(
                "glow",
                anchor,
                down * 2.0,
                Turn::Still,
                glow,
                disc(half * 0.8, 0.03),
            );
            continue;
        }
        let roll = Turn::Roll { radius: r };
        let (surface, size) = if spec.drive == DriveKind::Tracked {
            (SurfaceKind::ZincAlloy, r * 0.8)
        } else {
            (SurfaceKind::TireRubber, r)
        };
        let mesh = disc(size, half).transformed(lying);
        add("wheel", anchor, Vec3::ZERO, roll, surface, mesh);
    }
    if spec.drive == DriveKind::Tracked {
        for side in Side::BOTH {
            let row = || spec.wheels.iter().filter(|w| Side::of(w.pos.x) == side);
            let Some(first) = row().next() else {
                continue;
            };
            let z = |start, pick: fn(f32, f32) -> f32| row().map(|w| w.pos.z).fold(start, pick);
            let (front, rear) = (z(f32::MAX, f32::min), z(f32::MIN, f32::max));
            let height = first.radius + 0.06;
            let half = Vec3::new(
                first.width / 2.0,
                height,
                (rear - front) / 2.0 + first.radius,
            );
            let center = first.pos.with_z((front + rear) / 2.0);
            let belt = rounded_box(half, first.radius * 0.9, 3);
            let rubber = SurfaceKind::TireRubber;
            add(
                "belt",
                Anchor::Track(side),
                center,
                Turn::Still,
                rubber,
                belt,
            );
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;
    use asset_gen::wheels::rim_style;
    use core_sim::loadout::PaintJob;

    #[test]
    fn every_shell_stands_on_something_with_every_drivetrain() {
        for shell in Shell::ALL {
            for drivetrain in Drivetrain::ALL.into_iter().filter(|d| d.fits(shell)) {
                let style = rim_style(shell, &PaintJob::default());
                let model = load(shell, drivetrain, style);
                for (i, wheel) in shell.spec().wheels.iter().enumerate() {
                    let node = &model.nodes[i];
                    assert_eq!(node.role, Role::Wheel(i as u8));
                    assert_eq!(node.rest.translation, wheel.pos);
                    let parts = model.nodes.iter().filter(|n| n.parent == Some(i));
                    assert!(parts.count() > 0, "{shell:?} {drivetrain:?} wheel {i}");
                }
            }
        }
    }

    #[test]
    fn a_shape_is_prepared_once_for_all_its_wheels() {
        let shell = Shell::Brickhouse;
        let style = rim_style(shell, &PaintJob::default());
        let model = load(shell, Drivetrain::Slick, style);
        let shapes = || {
            let groups = model.nodes.iter().flat_map(|n| &n.groups);
            groups.flat_map(|g| &g.shapes)
        };
        let keys: HashSet<_> = shapes().map(|s| s.key.as_ref()).collect();
        assert_eq!(
            shapes().filter(|s| !s.levels.is_empty()).count(),
            keys.len()
        );
        assert!(keys.len() < shapes().count());
    }
}
