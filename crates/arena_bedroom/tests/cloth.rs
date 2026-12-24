//! No cloth goes through the furniture: not where it lies or hangs, and not in the closet, where cars push the clothes.
//!
//! `--example clip` lists and draws the places that this test complains about.

#[path = "common/cloth.rs"]
mod cloth;

use arena_bedroom::clothes::Clothes;
use arena_bedroom::level::Level;
use asset_gen::prelude::*;
use bevy::prelude::*;
use cloth::{Net, Shape, Solids};

/// Cloth that leans on something sinks into it this far.
const SUNK: f32 = 0.3;
/// Where things lie, one sees a little more of that than while they swing.
const LYING: f32 = 0.5;
/// So many square units may be flush with something hard.
const FLUSH: f32 = 0.2;

/// The clothes next to the shelf in the closet once swung right through its board, and their hems stood in the shoeboxes.
#[test]
fn clothes_in_the_closet_hang_and_swing_free_of_the_furniture() {
    let level = Level::build(Detail::Full);
    let solids = Solids::between(&level, cloth::CLOSET);
    let [lo, hi] = cloth::CLOSET;
    let mut hard = cloth::room(&level, 0.0);
    // The hangers' hooks go around the rail.
    hard.retain(|s| !s.cloth && s.name != "hanger_rail");
    hard.retain(|s| s.lo.cmple(hi).all() && s.hi.cmpge(lo).all());
    let mut wrong = Vec::new();
    for hanging in &Clothes::hung().0 {
        let ([west, east], over) = (hanging.reach, hanging.over);
        let places = [
            (0.0, 0.0),
            (0.0, over / 2.0),
            (west, over),
            (west / 2.0, over),
            (east / 2.0, over),
            (east, over),
        ];
        for (angle, lift) in places {
            let shapes = cloth::garment(hanging, angle, lift, 0.0);
            let (depth, at, what) = solids.deepest(&shapes);
            let place = format!(
                "{} at {angle:.2} with its hem up by {lift:.1}",
                hanging.name
            );
            if depth > SUNK {
                wrong.push(format!("{place} is {depth:.1} deep in {what}, at {at:.1}"));
            }
            for shape in &shapes {
                let net = Net::new(shape);
                for hard in hard.iter().filter(|h| h.meets(shape)) {
                    let bits = cloth::bits(&net, hard);
                    for bit in bits.iter().filter(|b| b.out > SUNK) {
                        let (out, tip) = (bit.out, bit.tip);
                        wrong.push(format!(
                            "{place} is {out:.1} through {}, at {tip:.1}",
                            hard.name
                        ));
                    }
                }
            }
        }
    }
    assert!(
        wrong.is_empty(),
        "{} places:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Cars of all speeds drive through the closet both ways, on the floor and over the boxes.
#[test]
fn cars_push_the_clothes_only_as_far_as_they_can_go() {
    let way = [
        (60.0, 236.0),
        (77.0, 244.0),
        (98.0, 246.0),
        (126.0, 226.0),
        (152.0, 244.0),
        (178.0, 236.0),
    ];
    let mut widest = [0.0f32; 2];
    for (speed, height, back, rate) in [
        (8.0, 1.5, false, 60.0),
        (45.0, 1.5, false, 60.0),
        (45.0, 1.5, true, 144.0),
        (110.0, 1.5, false, 30.0),
        (110.0, 1.5, true, 60.0),
        (60.0, 27.0, false, 60.0),
        (60.0, 27.0, true, 144.0),
    ] {
        let mut path: Vec<Vec3> = way.iter().map(|(x, z)| Vec3::new(*x, height, *z)).collect();
        if back {
            path.reverse();
        }
        let mut clothes = Clothes::hung();
        let dt = 1.0 / rate;
        let mut at = path[0];
        let mut next = 1;
        let mut quiet = 0.0;
        while quiet < 14.0 {
            // To the end of the way, then there is nobody until all have come to rest.
            let mut cars = Vec::new();
            if let Some(goal) = path.get(next) {
                let heading = (goal - at).normalize_or_zero();
                at += heading * speed * dt;
                cars.push((at, heading * speed));
                if at.distance(*goal) < speed * dt * 1.5 {
                    next += 1;
                }
            } else {
                quiet += dt;
            }
            clothes.step(&cars, None, dt);
            for cloth in &clothes.0 {
                let [west, east] = cloth.free();
                assert!(
                    cloth.angle >= west - 1e-4 && cloth.angle <= east + 1e-4,
                    "{} swings to {} with its hem up by {}",
                    cloth.name,
                    cloth.angle,
                    cloth.lift
                );
                widest = [widest[0].min(cloth.angle), widest[1].max(cloth.angle)];
            }
        }
        for cloth in &clothes.0 {
            let rests = cloth.angle.abs() < 0.01 && cloth.lift < 0.1;
            assert!(rests, "after {speed}: {cloth:?}");
        }
    }
    // They are no boards either.
    assert!(widest[0] < -0.12 && widest[1] > 0.12, "{widest:?}");
}

/// Whether two things that touch are meant to: strings run through what hangs on them, and mats lie under rugs.
fn belongs(cloth: &Shape, hard: &Shape) -> bool {
    // All parts of sculpted things are called that: the laces of a shoe go through its leather.
    let sculpted = hard.name == "model";
    let threaded = matches!(cloth.name, "string" | "cords" | "rope" | "ribbon" | "net");
    sculpted || threaded || hard.surface.kind == SurfaceKind::ShagRug
}

/// The folded clothes in the drawers once went through the wood of the side walls.
#[test]
fn no_cloth_in_the_room_comes_out_of_the_furniture() {
    let level = Level::build(Detail::Full);
    // As it is, and with the simpler shapes that one sees from further away.
    for far in [0.0, 150.0] {
        let room = cloth::room(&level, far);
        let mut wrong = Vec::new();
        for cloth in room.iter().filter(|s| s.cloth) {
            let near: Vec<&Shape> = room
                .iter()
                .filter(|h| !h.cloth && h.meets(cloth) && !belongs(cloth, h))
                .collect();
            if near.is_empty() {
                continue;
            }
            let net = Net::new(cloth);
            for hard in near {
                let (area, lo, hi) = cloth::flush(cloth, hard, &room);
                if area > FLUSH && lo.x.abs().max(hi.x.abs()) < 240.0 {
                    wrong.push(format!(
                        "{} ({:?}) is flush with {} ({:?}) between {lo:.1} and {hi:.1}, {area:.1} square units",
                        cloth.name, cloth.surface.kind, hard.name, hard.surface.kind
                    ));
                }
                for bit in cloth::bits(&net, hard) {
                    // Cloth may touch what it lies on in several places, and nobody sees behind the walls.
                    let hidden = bit.tip.x.abs() > 240.0 || cloth::open(&room, bit.tip, 5.0) == 0.0;
                    if bit.out > LYING && !bit.lies && !hidden {
                        wrong.push(format!(
                            "{} ({:?}) comes {:.1} out of {} ({:?}) at {:.1}",
                            cloth.name,
                            cloth.surface.kind,
                            bit.out,
                            hard.name,
                            hard.surface.kind,
                            bit.tip
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "from {far}:\n{}", wrong.join("\n"));
    }
}
