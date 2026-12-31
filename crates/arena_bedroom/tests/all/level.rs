//! The room as data: everything stands on something, everything can be reached.

use arena_bedroom::level::{Level, world::StaticWorld};
use arena_bedroom::toy_collider;
use asset_gen::prelude::Detail;
use avian3d::prelude::SimpleCollider;
use bevy::prelude::*;
use core_sim::arena::ArenaInfo;
use core_sim::nav::{NavGraph, NavZone, NodeId};
use core_sim::pickups::PickupKind;
use core_sim::shells::Shell;
use std::sync::OnceLock;

struct Room {
    level: Level,
    world: StaticWorld,
}

fn room() -> &'static Room {
    static ROOM: OnceLock<Room> = OnceLock::new();
    ROOM.get_or_init(|| {
        let level = Level::build(Detail::SolidsOnly);
        let world = StaticWorld::new(&level.piece.solids);
        Room { level, world }
    })
}

fn info() -> &'static ArenaInfo {
    &room().level.info
}

#[test]
fn the_level_data_has_no_mistakes() {
    assert_eq!(room().level.problems, Vec::<String>::new());
}

/// Whoever puts something new into the room finds out here that a tower of blocks stands there.
#[test]
fn loose_things_have_room() {
    let Room { level, world } = room();
    let mut bad = Vec::new();
    for (id, prop) in level.props.iter().enumerate() {
        let def = &level.toys[prop.toy];
        let Some(shape) = toy_collider(def) else {
            bad.push(format!("{} {id} has no shape", def.name));
            continue;
        };
        let home = prop.home;
        let lifted = home.with_translation(home.translation + Vec3::Y * 0.2);
        if prop.rolls.is_none() && world.touches(&shape, lifted) {
            bad.push(format!(
                "{} {id} sticks in something at {:.1}",
                def.name, home.translation
            ));
        }
        // The lowest things of a cluster stand on the room, the others on them.
        let lowest = level
            .props
            .iter()
            .filter(|p| p.cluster == prop.cluster)
            .map(|p| p.home.translation.y)
            .fold(f32::MAX, f32::min);
        let foot = shape.aabb(home.translation, home.rotation, 0.0).min.y;
        let p = home.translation;
        let ground = world.ground(p.x, p.z, foot + 0.4).map_or(f32::MIN, |g| g.0);
        if p.y - lowest < 0.3 && foot - ground > 0.4 {
            bad.push(format!(
                "{} {id} hangs {:.1} above the ground at {p:.1}",
                def.name,
                foot - ground
            ));
        }
    }
    assert_eq!(bad, Vec::<String>::new());
}

#[test]
fn there_is_enough_of_everything() {
    let i = info();
    let team = |t: u8| i.spawns.iter().filter(|s| s.team == Some(t)).count();
    let free = i
        .spawns
        .iter()
        .filter(|s| s.team.is_none() && s.grid.is_none());
    assert!(free.count() >= 12);
    assert!(team(0) >= 6 && team(1) >= 6);
    for place in 0..12 {
        let same = i.spawns.iter().filter(|s| s.grid == Some(place)).count();
        assert_eq!(same, 1, "grid place {place}");
    }
    assert!(i.spawns.len() >= 24);
    assert!(i.pickups.len() >= 16);
    assert!(i.zones.len() >= 6);
    assert!(i.checkpoints.len() >= 14);
    assert!(
        (150..=400).contains(&i.nav.nodes.len()),
        "{}",
        i.nav.nodes.len()
    );
}

/// A big rig, 12 long and 6 wide, fits on every spawn and stands level enough.
#[test]
fn spawns_stand_on_free_ground() {
    let world = &room().world;
    let mut bad = Vec::new();
    for (n, s) in info().spawns.iter().enumerate() {
        let turn = Quat::from_rotation_y(s.yaw);
        let place = format!("spawn {n} at {}", s.position);
        for x in [-3.0, 0.0, 3.0] {
            for z in [-6.0, -3.0, 0.0, 3.0, 6.0] {
                let p = s.position + turn * Vec3::new(x, 0.0, z);
                let ground = world.ground(p.x, p.z, s.position.y + 6.0);
                let y = ground.map_or(f32::NAN, |g| g.0);
                if (y - s.position.y).abs() >= 1.6 || y.is_nan() {
                    bad.push(format!("{place}: ground at {p} is {y}"));
                }
            }
        }
        for z in [-3.0, 0.0, 3.0] {
            let p = s.position + turn * Vec3::new(0.0, 0.0, z);
            if world.blocked(p + Vec3::Y * 0.6, 3.0) {
                bad.push(format!("{place}: something stands near {p}"));
            }
        }
    }
    assert_eq!(bad, Vec::<String>::new());
}

/// A match begins with a full run into the open and a view of the room, never in front of a board: at
/// the height of a windscreen nothing stands within 80 units ahead of a car, over its whole width.
#[test]
fn every_start_looks_into_the_room() {
    const RUN: f32 = 80.0;
    let world = &room().world;
    let mut bad = Vec::new();
    for (n, s) in info().spawns.iter().enumerate() {
        let turn = Quat::from_rotation_y(s.yaw);
        for side in [-1.6, 0.0, 1.6] {
            let eye = s.position + turn * Vec3::new(side, 2.5, 0.0);
            if let Some((free, _)) = world.cast(eye, turn * Vec3::NEG_Z, RUN) {
                bad.push(format!("spawn {n} at {}: {free:.0} units", s.position));
            }
        }
    }
    assert_eq!(bad, Vec::<String>::new());
}

#[test]
fn pads_zones_and_gates_are_on_the_ground() {
    let world = &room().world;
    let mut bad = Vec::new();
    let mut check = |what: String, p: Vec3, lowest: f32, highest: f32| {
        let h = world.ground(p.x, p.z, p.y + 2.5).map(|g| p.y - g.0);
        if !h.is_some_and(|h| (lowest..highest).contains(&h)) {
            bad.push(format!("{what} at {p}: {h:?} above the ground"));
        }
    };
    let fuel = |air: bool| {
        let all = info().pickups.iter();
        all.filter(|p| p.kind == PickupKind::Fuel && p.air == air)
            .count()
    };
    println!(
        "fuel: {} on the ground, {} in the air",
        fuel(false),
        fuel(true)
    );
    assert!((30..=70).contains(&fuel(false)) && fuel(true) >= 16);
    for (n, pad) in info().pickups.iter().enumerate() {
        if pad.air {
            // Room for a car all around it, and nothing to simply drive up to it on.
            let floor = world.ground(pad.position.x, pad.position.z, pad.position.y);
            let high = floor.is_none_or(|g| pad.position.y - g.0 > 10.0);
            let free = !world.blocked(pad.position - Vec3::Y * 1.5, 5.0);
            assert!(high && free, "pickup {n} at {}: {floor:?}", pad.position);
            continue;
        }
        check(format!("pad {n}"), pad.position, 0.3, 2.4);
    }
    for zone in &info().zones {
        check(format!("zone {}", zone.name), zone.position, -1.2, 1.2);
    }
    for (n, gate) in info().checkpoints.iter().enumerate() {
        check(format!("gate {n}"), gate.position, -1.2, 1.2);
        assert!((gate.forward.length() - 1.0).abs() < 1e-3);
    }
    assert_eq!(bad, Vec::<String>::new());
}

/// Cars fly. From anywhere in the air there is a wall or the ceiling in every direction.
#[test]
fn nobody_flies_out_of_the_room() {
    let world = &room().world;
    let mut holes = Vec::new();
    for x in -11..=11 {
        for y in 1..=11 {
            for z in -9..=9 {
                let from = Vec3::new(x as f32, y as f32, z as f32) * 20.0;
                for way in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::Z, Vec3::NEG_Z] {
                    if world.cast(from, way, 600.0).is_none() {
                        holes.push(format!("from {from} towards {way}"));
                    }
                }
            }
        }
    }
    assert!(
        holes.is_empty(),
        "{} ways out, such as {:?}",
        holes.len(),
        &holes[..holes.len().min(8)]
    );
}

/// The nodes a shell can get to from `start`.
fn reach(nav: &NavGraph, start: NodeId, shell: Shell) -> Vec<bool> {
    let spec = shell.spec();
    let mut seen = vec![false; nav.nodes.len()];
    let mut open = vec![start];
    seen[start as usize] = true;
    while let Some(at) = open.pop() {
        for link in nav.links_from(at) {
            if link.passable(spec.class, spec.size.x) && !seen[link.to as usize] {
                seen[link.to as usize] = true;
                open.push(link.to);
            }
        }
    }
    seen
}

#[test]
fn every_shell_gets_everywhere_and_back() {
    let nav = &info().nav;
    let start = nav.nearest(Vec3::new(10.0, 0.0, 40.0)).unwrap();
    for shell in Shell::ALL {
        let name = shell.spec().name;
        let seen = reach(nav, start, shell);
        for zone in [
            NavZone::Rug,
            NavZone::UnderBed,
            NavZone::Closet,
            NavZone::Drawers,
            NavZone::DresserTop,
            NavZone::BedTop,
            NavZone::Track,
            NavZone::Desk,
            NavZone::Bookshelf,
        ] {
            let there = nav
                .nodes
                .iter()
                .zip(&seen)
                .any(|(n, s)| *s && n.zone == zone);
            assert!(there, "{name} cannot get to {zone:?}");
        }
        let stuck: Vec<&String> = (0..seen.len())
            .filter(|id| seen[*id] && !reach(nav, *id as NodeId, shell)[start as usize])
            .map(|id| &room().level.node_names[id])
            .collect();
        let first = &room().level.node_names[start as usize];
        assert!(
            stuck.is_empty(),
            "{name} never gets back to {first} from {stuck:?}"
        );
    }
}

#[test]
fn a_way_leads_from_gate_to_gate() {
    let i = info();
    for (n, gate) in i.checkpoints.iter().enumerate() {
        let next = &i.checkpoints[(n + 1) % i.checkpoints.len()];
        let (a, b) = (
            i.nav.nearest(gate.position).unwrap(),
            i.nav.nearest(next.position).unwrap(),
        );
        for (which, node) in [("gate", a), ("next", b)] {
            let p = i.nav.node(node).position;
            let d = p.distance(if which == "gate" {
                gate.position
            } else {
                next.position
            });
            assert!(d < 30.0, "gate {n}: nearest node of {which} is {d} away");
        }
        for shell in Shell::ALL {
            let seen = reach(&i.nav, a, shell);
            assert!(seen[b as usize], "{} from gate {n}", shell.spec().name);
        }
    }
}

#[test]
fn a_server_without_eyes_builds_the_same_room() {
    let full = Level::build(Detail::Full);
    let bare = &room().level;
    assert!(bare.piece.parts.is_empty() && !full.piece.parts.is_empty());
    assert_eq!(full.piece.solids.len(), bare.piece.solids.len());
    for (a, b) in full.piece.solids.iter().zip(&bare.piece.solids) {
        assert_eq!(format!("{a:?}"), format!("{b:?}"));
    }
    assert_eq!(format!("{:?}", full.props), format!("{:?}", bare.props));
    assert_eq!(format!("{:?}", full.info), format!("{:?}", bare.info));
}
