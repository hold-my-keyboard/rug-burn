use super::*;
use crate::roads::tests::{link, node, square};

/// A stock car that stands somewhere and looks north. The tests of the other modules use it too.
pub(crate) fn car(shell: Shell, position: Vec3) -> Car {
    let spec = shell.spec();
    let build = Loadout::stock(shell);
    Car {
        entity: Entity::PLACEHOLDER,
        slot: SlotId(0),
        team: 0,
        shell,
        primary: build.primary,
        secondary: build.secondary,
        position,
        rotation: Quat::IDENTITY,
        velocity: Vec3::ZERO,
        spin: Vec3::ZERO,
        mass: spec.mass,
        top_speed: spec.top_speed,
        stats: VehicleStats::from_loadout(&build),
        life: 100.0,
        health: 1.0,
        shielded: false,
        stunned: false,
        overcharged: false,
        armed: true,
        equipped: true,
        gun: Vec3::NEG_Z,
        grounded: true,
        ground: GroundSurface::Hardwood,
        ghost: false,
    }
}

pub(crate) fn mobility(shell: Shell) -> Mobility {
    let build = Loadout::stock(shell);
    Mobility::of(shell, build.drivetrain, &VehicleStats::from_loadout(&build))
}

fn roads(map: &RoadMap, way: &[(NodeId, NodeId)]) -> Vec<u32> {
    way.iter()
        .map(|(a, b)| {
            map.roads
                .iter()
                .position(|r| r.from == *a && r.to == *b)
                .unwrap() as u32
        })
        .collect()
}

#[test]
fn a_sharp_bend_is_taken_slower_than_a_wide_one() {
    // A long straight, a right angle, and after another straight a gentle bend.
    let mut graph = NavGraph {
        nodes: vec![
            node(0.0, 0.0, 0.0),
            node(120.0, 0.0, 0.0),
            node(120.0, 0.0, 120.0),
            node(150.0, 0.0, 240.0),
        ],
        links: Vec::new(),
    };
    for (a, b) in [(0, 1), (1, 2), (2, 3)] {
        graph.links.push(link(a, b, LinkKind::Drive, 12.0));
    }
    let map = RoadMap::compile(&graph, 1);
    for shell in [Shell::Brickhouse, Shell::Longhaul] {
        let m = mobility(shell);
        let me = car(shell, Vec3::ZERO);
        let way = roads(&map, &[(0, 1), (1, 2), (2, 3)]);
        let route = Route::along(&map, &way, &me, graph.nodes[3].position, 54.0, &m, 1.0);
        let speeds: Vec<f32> = route.ahead().iter().map(|p| p.fastest).collect();
        assert!(speeds[0] < 38.0, "{shell:?} takes the corner at {speeds:?}");
        assert!(speeds[1] > speeds[0] * 1.3, "{shell:?}: {speeds:?}");
    }
}

#[test]
fn corners_are_cut_but_never_through_the_wall() {
    let mut graph = NavGraph {
        nodes: vec![
            node(0.0, 0.0, 0.0),
            node(60.0, 0.0, 0.0),
            node(60.0, 0.0, 60.0),
        ],
        links: Vec::new(),
    };
    graph.links.push(link(0, 1, LinkKind::Drive, 14.0));
    graph.links.push(link(1, 2, LinkKind::Drive, 14.0));
    let map = RoadMap::compile(&graph, 1);
    let m = mobility(Shell::Dustmite);
    let me = car(Shell::Dustmite, Vec3::ZERO);
    let route = Route::along(
        &map,
        &roads(&map, &[(0, 1), (1, 2)]),
        &me,
        graph.nodes[2].position,
        18.0,
        &m,
        1.0,
    );
    let corner = route.ahead()[0].at;
    let shift = corner.distance(graph.nodes[1].position);
    assert!(shift > 1.0 && shift <= 7.0 - 1.5, "moved by {shift}");
}

#[test]
fn jumps_ask_for_speed_and_a_run_up() {
    let map = RoadMap::compile(&square(), 1);
    let m = mobility(Shell::Zipline);
    let way = roads(&map, &[(5, 0), (0, 1), (1, 2)]);
    let far = car(Shell::Zipline, Vec3::new(-60.0, 0.0, 0.0));
    let goal = map.node(2).position;
    let mut route = Route::along(&map, &way, &far, goal, 24.0, &m, 1.0);
    let lead = route.follow(&far, 0.0, 1.0, &m);
    assert_eq!(lead.progress, Progress::Going);
    assert!(!lead.reverse, "there is enough road ahead");

    // Standing at the edge, the car has to go back first.
    let close = car(Shell::Zipline, Vec3::new(36.0, 0.0, 0.0));
    let mut route = Route::along(&map, &roads(&map, &[(1, 2)]), &close, goal, 24.0, &m, 1.0);
    let lead = route.follow(&close, 0.0, 0.0, &m);
    assert!(lead.reverse && lead.point.x < 30.0, "{lead:?}");
}

#[test]
fn being_pushed_off_is_noticed() {
    let map = RoadMap::compile(&square(), 1);
    let m = mobility(Shell::Dustmite);
    let start = car(Shell::Dustmite, Vec3::new(-60.0, 0.0, 0.0));
    let way = roads(&map, &[(5, 0), (0, 3)]);
    let goal = map.node(3).position;
    let mut route = Route::along(&map, &way, &start, goal, 24.0, &m, 1.0);
    let on = car(Shell::Dustmite, Vec3::new(-30.0, 0.0, 2.0));
    for _ in 0..60 {
        assert_eq!(route.follow(&on, 18.0, 0.0, &m).progress, Progress::Going);
    }
    let off = car(Shell::Dustmite, Vec3::new(-30.0, 0.0, 45.0));
    let lost = (0..60).any(|_| {
        matches!(
            route.follow(&off, 18.0, 0.0, &m).progress,
            Progress::Lost(_)
        )
    });
    assert!(lost);
}

#[test]
fn a_way_ends_with_an_arrival() {
    let map = RoadMap::compile(&square(), 1);
    let m = mobility(Shell::Dustmite);
    let mut me = car(Shell::Dustmite, Vec3::new(-60.0, 0.0, 0.0));
    let way = roads(&map, &[(5, 0), (0, 3)]);
    let goal = map.node(3).position;
    let mut route = Route::along(&map, &way, &me, goal, 0.0, &m, 1.0);
    let mut arrived = false;
    for _ in 0..4000 {
        let lead = route.follow(&me, 24.0, 0.0, &m);
        if lead.progress == Progress::Arrived {
            arrived = true;
            break;
        }
        assert_eq!(lead.progress, Progress::Going);
        let step = (lead.point - me.position).normalize_or_zero() * 24.0 * TICK;
        me.position += step;
    }
    assert!(arrived && me.position.distance(goal) < 6.0);
}

#[test]
fn drops_are_taken_at_the_speed_that_hits_the_landing() {
    let edge = Vec3::new(0.0, 30.0, 0.0);
    let speed = drop_speed(edge, Vec3::new(20.0, 0.0, 0.0), GRAVITY);
    let time = (2.0 * 30.0 / GRAVITY).sqrt();
    assert!((speed * time - 20.0).abs() < 0.01);
}

#[test]
fn narrow_roads_are_driven_slowly_by_everybody() {
    // A wide road, and after it a board hardly wider than the car.
    let mut graph = NavGraph {
        nodes: vec![
            node(0.0, 0.0, 0.0),
            node(100.0, 0.0, 0.0),
            node(200.0, 0.0, 0.0),
        ],
        links: Vec::new(),
    };
    graph.links.push(link(0, 1, LinkKind::Drive, 60.0));
    graph.links.push(link(1, 2, LinkKind::Drive, 8.0));
    let map = RoadMap::compile(&graph, 1);
    let m = mobility(Shell::Brickhouse);
    let me = car(Shell::Brickhouse, Vec3::ZERO);
    let way = roads(&map, &[(0, 1), (1, 2)]);
    let mut route = Route::along(&map, &way, &me, graph.nodes[2].position, 54.0, &m, 1.0);
    let wide = route.follow(&me, 18.0, 0.0, &m).fastest;
    let on = car(Shell::Brickhouse, Vec3::new(150.0, 0.0, 0.0));
    let narrow = route.follow(&on, 18.0, 0.0, &m).fastest;
    assert!(narrow < 40.0 && wide > narrow * 1.4, "{wide} then {narrow}");
}

#[test]
fn looking_ahead_does_not_cut_a_narrow_corner() {
    let mut graph = NavGraph {
        nodes: vec![
            node(0.0, 0.0, 0.0),
            node(60.0, 0.0, 0.0),
            node(60.0, 0.0, 60.0),
        ],
        links: Vec::new(),
    };
    graph.links.push(link(0, 1, LinkKind::Drive, 9.0));
    graph.links.push(link(1, 2, LinkKind::Drive, 9.0));
    let map = RoadMap::compile(&graph, 1);
    let m = mobility(Shell::Brickhouse);
    let start = car(Shell::Brickhouse, Vec3::ZERO);
    let way = roads(&map, &[(0, 1), (1, 2)]);
    let mut route = Route::along(&map, &way, &start, graph.nodes[2].position, 18.0, &m, 1.0);
    let corner = route.ahead()[0].at;
    let me = car(Shell::Brickhouse, Vec3::new(45.0, 0.0, 0.0));
    let lead = route.follow(&me, 36.0, 0.0, &m);
    let aside = Leg::new(me.position, lead.point).aside(corner).abs();
    assert!(aside < 4.6 - m.width * 0.5, "cuts it by {aside}: {lead:?}");
}

#[test]
fn whoever_steers_slowly_looks_farther_ahead() {
    let map = RoadMap::compile(&square(), 1);
    let way = roads(&map, &[(5, 0), (0, 3)]);
    let look = |shell: Shell| {
        let me = car(shell, Vec3::new(-60.0, 0.0, 0.0));
        let m = mobility(shell);
        let mut route = Route::along(&map, &way, &me, map.node(3).position, 24.0, &m, 1.0);
        let lead = route.follow(&me, 30.0, 0.0, &m);
        lead.point.distance(me.position) - m.length * 0.35
    };
    let (truck, buggy) = (look(Shell::Longhaul), look(Shell::Dustmite));
    assert!(truck > buggy + 2.0, "{truck} and {buggy}");
}

#[test]
fn a_narrow_ramp_is_entered_straight() {
    let mut graph = NavGraph {
        nodes: vec![
            node(0.0, 0.0, 0.0),
            node(60.0, 0.0, 0.0),
            node(60.0, 6.0, 40.0),
        ],
        links: Vec::new(),
    };
    graph.nodes[1].radius = 14.0;
    graph.links.push(link(0, 1, LinkKind::Drive, 30.0));
    graph.links.push(link(1, 2, LinkKind::Ramp, 8.0));
    let map = RoadMap::compile(&graph, 1);
    let m = mobility(Shell::Brickhouse);
    let way = roads(&map, &[(0, 1), (1, 2)]);
    let goal = graph.nodes[2].position;
    let first = |from: Vec3| {
        let me = car(Shell::Brickhouse, from);
        Route::along(&map, &way, &me, goal, 12.0, &m, 1.0).ahead()[0].at
    };
    let point = first(Vec3::ZERO);
    assert!(
        (point.x - 60.0).abs() < 0.5 && point.z < -6.0,
        "lines up at {point}"
    );
    // Who is almost there already goes straight to the foot of the ramp.
    assert!(first(Vec3::new(50.0, 0.0, 0.0)).z.abs() < 6.0);
}
