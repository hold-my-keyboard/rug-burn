use super::*;
use crate::vehicles::dents::DentField;
use crate::vehicles::model::NodeAsset;
use crate::vehicles::role::Corner;

fn node(name: &str, parent: Option<usize>, rest: Vec3, global: Vec3) -> NodeAsset {
    NodeAsset {
        name: name.into(),
        parent,
        role: Role::of(name),
        rest: Transform::from_translation(rest),
        rest_global: Transform::from_translation(global),
        bounds: (Vec3::splat(-0.3), Vec3::splat(0.3)),
        groups: Vec::new(),
    }
}

/// Adds a strut from `upper` to `foot` the way the loader leaves it: turned so that its far end is
/// straight below.
fn add_strut(nodes: &mut Vec<NodeAsset>, name: &str, upper: Vec3, foot: Vec3) {
    let index = nodes.len();
    nodes.push(node(name, None, upper, upper));
    let turn = Quat::from_rotation_arc(Vec3::NEG_Y, (foot - upper).normalize());
    nodes[index].rest.rotation = turn;
    nodes[index].rest_global.rotation = turn;
    let down = Vec3::NEG_Y * (foot - upper).length();
    nodes.push(node(&format!("{name}_End"), Some(index), down, foot));
}

fn global(model: &ModelAsset, locals: &[Transform], mut index: usize) -> Transform {
    let mut at = locals[index];
    while let Some(parent) = model.nodes[index].parent {
        at = locals[parent] * at;
        index = parent;
    }
    at
}

fn find(model: &ModelAsset, name: &str) -> usize {
    model.nodes.iter().position(|n| n.name == name).unwrap()
}

const CORNERS: [(&str, Corner); 4] = [
    ("FL", Corner::FrontLeft),
    ("FR", Corner::FrontRight),
    ("RL", Corner::RearLeft),
    ("RR", Corner::RearRight),
];

/// A buggy with a full double wishbone suspension on all corners.
fn buggy() -> ModelAsset {
    let spec = Shell::Zipline.spec();
    let mut nodes = vec![node("Body", None, Vec3::ZERO, Vec3::ZERO)];
    for (suffix, corner) in CORNERS {
        let wheel = spec.wheels[corner.wheel(spec.wheels).unwrap()].pos;
        let at = |across: f32, up: f32| Vec3::new(wheel.x * across, wheel.y + up, wheel.z);
        let arm = nodes.len();
        nodes.push(node(
            &format!("Arm_{suffix}"),
            Some(0),
            at(0.3, -0.1),
            at(0.3, -0.1),
        ));
        let joint = at(0.85, -0.2);
        let end = joint - at(0.3, -0.1);
        nodes.push(node(&format!("Arm_{suffix}_End"), Some(arm), end, joint));
        nodes.push(node(&format!("Hub_{suffix}"), None, wheel, wheel));
        add_strut(
            &mut nodes,
            &format!("Shock_{suffix}"),
            at(0.4, 1.2),
            at(0.7, -0.1),
        );
        add_strut(
            &mut nodes,
            &format!("Link_{suffix}_Upper"),
            at(0.35, 0.3),
            at(0.85, 0.2),
        );
    }
    ModelAsset { nodes, ..default() }
}

fn bumpy() -> Motion {
    let mut motion = Motion::default();
    motion.lean[0].x = 0.06;
    motion.lean[1].x = -0.04;
    for (i, height) in [0.4, -0.3, 0.2, 0.0].into_iter().enumerate() {
        motion.pose.wheels[i].height = height;
    }
    motion
}

#[test]
fn at_rest_nothing_moves() {
    let model = buggy();
    let still = Motion::default();
    let locals = pose_body(
        &model,
        Shell::Zipline.spec(),
        &still,
        &Parts::default(),
        false,
    );
    for (local, node) in locals.iter().zip(&model.nodes) {
        assert!(
            (local.translation - node.rest.translation).length() < 1e-4
                && local.rotation.angle_between(node.rest.rotation) < 2e-3
                && (local.scale - Vec3::ONE).length() < 1e-3,
            "{}: {local:?}",
            node.name
        );
    }
}

#[test]
fn the_suspension_stays_connected_when_the_body_leans() {
    let model = buggy();
    let spec = Shell::Zipline.spec();
    let motion = bumpy();
    let locals = pose_body(&model, spec, &motion, &Parts::default(), false);
    let chassis = leaning(spec, &motion);
    for (suffix, corner) in CORNERS {
        let w = corner.wheel(spec.wheels).unwrap();
        let rise = Vec3::Y * motion.pose.wheels[w].height;
        let now = |name: &str| chassis * global(&model, &locals, find(&model, name));
        let rest = |name: &str| model.nodes[find(&model, name)].rest_global.translation;

        // The hub sits in the wheel and stays upright.
        let hub = now(&format!("Hub_{suffix}"));
        assert!((hub.translation - spec.wheels[w].pos - rise).length() < 1e-3);
        assert!(hub.rotation.angle_between(Quat::IDENTITY) < 2e-3);

        // An arm swings on a circle, so its joint misses the hub a little sideways only.
        let joint = format!("Arm_{suffix}_End");
        let gap = now(&joint).translation - rest(&joint) - rise;
        assert!(gap.y.abs() < 0.02, "{joint} is {gap} off");
        assert!(gap.length() < 0.2, "{joint} is {gap} off");

        // The strut stands on the arm, the link on the wheel. Both exactly.
        let arm = format!("Arm_{suffix}");
        let foot = format!("Shock_{suffix}_End");
        let on_arm = (now(&arm) * inverse(&model.nodes[find(&model, &arm)].rest_global))
            .transform_point(rest(&foot));
        assert!((now(&foot).translation - on_arm).length() < 1e-3, "{foot}");
        let link = format!("Link_{suffix}_Upper_End");
        let on_wheel = rest(&link) + rise;
        assert!(
            (now(&link).translation - on_wheel).length() < 1e-3,
            "{link}"
        );
    }
}

#[test]
fn a_short_arm_reaches_a_wheel_that_hangs_far_down() {
    let spec = Shell::Dustmite.spec();
    let wheel = spec.wheels[0].pos;
    let mut nodes = Vec::new();
    let inner = Vec3::new(wheel.x * 0.4, wheel.y + 0.1, wheel.z);
    add_strut(&mut nodes, "Arm_FL", inner, wheel);
    add_strut(&mut nodes, "Shaft_FL", inner + Vec3::Y * 0.1, wheel);
    let model = ModelAsset { nodes, ..default() };
    let mut motion = Motion::default();
    motion.pose.wheels[0].height = -2.0 * wheel.distance(inner);
    let locals = pose_body(&model, spec, &motion, &Parts::default(), false);
    let now = wheel + Vec3::Y * motion.pose.wheels[0].height;
    for end in ["Arm_FL_End", "Shaft_FL_End"] {
        let at = global(&model, &locals, find(&model, end)).translation;
        assert!(
            (at - now).length() < 1e-3,
            "{end} at {at}, the wheel at {now}"
        );
    }
}

#[test]
fn a_rear_axle_does_not_drag_the_front_rods_along() {
    let spec = Shell::Brickhouse.spec();
    let (front, rear) = (spec.wheels[0].pos, spec.wheels[2].pos);
    let mut nodes = vec![node("Axle_R", None, rear.with_x(0.0), rear.with_x(0.0))];
    add_strut(&mut nodes, "Link_FL_Tie", front * 0.5, front);
    let model = ModelAsset { nodes, ..default() };
    let mut motion = Motion::default();
    motion.pose.wheels[2].height = 0.5;
    motion.pose.wheels[3].height = 0.5;
    let locals = pose_body(&model, spec, &motion, &Parts::default(), false);
    let at = global(&model, &locals, find(&model, "Link_FL_Tie_End")).translation;
    assert!((at - front).length() < 1e-3, "{at} instead of {front}");
}

#[test]
fn masts_rise_with_the_lift_and_claws_open_on_their_own() {
    let nodes = vec![
        node("Lift", None, Vec3::Y, Vec3::Y),
        node("Lift_Open", None, Vec3::Y * 3.0, Vec3::Y * 3.0),
        node("Claw_L", Some(0), Vec3::X, Vec3::ONE),
        node("Claw_L_Open", Some(0), Vec3::X * 2.0, Vec3::ONE),
    ];
    let model = ModelAsset { nodes, ..default() };
    let mut motion = Motion::default();
    motion.pose.lift = 0.5;
    motion.claw = 1.0;
    let locals = pose_body(
        &model,
        Shell::Forkful.spec(),
        &motion,
        &Parts::default(),
        false,
    );
    assert_eq!(locals[0].translation, Vec3::Y * 2.0);
    assert_eq!(locals[2].translation, Vec3::X * 2.0);
}

#[test]
fn a_solid_axle_follows_its_own_pair_of_wheels() {
    let spec = Shell::Longhaul.spec();
    // The rear-most axle of a truck with two rear axles.
    let last = spec.wheels.iter().map(|w| w.pos.z).fold(f32::MIN, f32::max);
    let height = spec.wheels[0].pos.y;
    let at = Vec3::new(0.0, height, last);
    let mut nodes = vec![
        node("Body", None, Vec3::ZERO, Vec3::ZERO),
        node("Axle_R2", None, at, at),
    ];
    add_strut(
        &mut nodes,
        "Shock_RR",
        at + Vec3::new(1.0, 1.4, 0.0),
        at + Vec3::X * 1.1,
    );
    let model = ModelAsset { nodes, ..default() };
    let mut motion = Motion::default();
    for (i, wheel) in spec.wheels.iter().enumerate() {
        let mine = (wheel.pos.z - last).abs() < 0.1;
        motion.pose.wheels[i].height = match (mine, wheel.pos.x > 0.0) {
            (true, true) => 0.4,
            (true, false) => 0.0,
            // The other axles must not matter.
            (false, _) => -0.5,
        };
    }
    let locals = pose_body(&model, spec, &motion, &Parts::default(), false);
    assert!((locals[1].translation.y - height - 0.2).abs() < 1e-3);
    let right = locals[1].rotation * Vec3::X;
    assert!(right.y > 0.05 && right.z.abs() < 1e-4, "{right}");
    let foot = global(&model, &locals, find(&model, "Shock_RR_End")).translation;
    let bolted = locals[1].transform_point(Vec3::X * 1.1);
    assert!((foot - bolted).length() < 1e-3, "{foot} against {bolted}");
}

#[test]
fn end_pieces_of_a_strut_are_not_squeezed() {
    let spec = Shell::Zipline.spec();
    let wheel = spec.wheels[0].pos;
    let mut nodes = Vec::new();
    add_strut(&mut nodes, "Shock_FL", wheel + Vec3::Y * 1.5, wheel);
    nodes.push(node("Shock_FL_Lower", Some(0), Vec3::NEG_Y * 1.5, wheel));
    nodes[2].role = Role::StrutEnd;
    let model = ModelAsset { nodes, ..default() };
    let mut motion = Motion::default();
    motion.pose.wheels[0].height = 0.5;
    let locals = pose_body(&model, spec, &motion, &Parts::default(), false);
    assert!(
        (locals[0].scale.y - 2.0 / 3.0).abs() < 1e-3,
        "{}",
        locals[0].scale.y
    );
    let foot = global(&model, &locals, 2);
    assert!((foot.scale - Vec3::ONE).length() < 1e-3);
    assert!((foot.translation - wheel - Vec3::Y * 0.5).length() < 1e-3);
}

#[test]
fn every_road_wheel_of_a_tank_swings_its_own_arm() {
    let spec = Shell::Bulwark.spec();
    let wheel = spec.wheels[3].pos;
    let pivot = wheel + Vec3::new(0.0, 0.2, -0.8);
    let model = ModelAsset {
        nodes: vec![node("Arm_3", None, pivot, pivot)],
        ..default()
    };
    let mut motion = Motion::default();
    motion.pose.wheels[3].height = 0.2;
    let arm = pose_body(&model, spec, &motion, &Parts::default(), false)[0];
    let end = arm.transform_point(wheel - pivot);
    assert!((end.y - wheel.y - 0.2).abs() < 0.05, "{end}");
    assert!(
        (arm.rotation * Vec3::X - Vec3::X).length() < 1e-3,
        "turns around X"
    );
}

#[test]
fn loose_parts_swing_and_sound_ones_do_not() {
    let model = ModelAsset {
        nodes: vec![node("Part_Hood", None, Vec3::Y, Vec3::Y)],
        ..default()
    };
    let motion = Motion {
        speed: 50.0,
        clock: 0.7,
        ..default()
    };
    let mut parts = Parts::default();
    let spec = Shell::Brickhouse.spec();
    parts.integrity[PartId::Hood as usize] = 0.5;
    let hood = pose_body(&model, spec, &motion, &parts, false)[0];
    assert_eq!(hood, model.nodes[0].rest);
    parts.integrity[PartId::Hood as usize] = 0.05;
    let hood = pose_body(&model, spec, &motion, &parts, false)[0];
    let angle = hood.rotation.angle_between(Quat::IDENTITY);
    assert!(angle > 0.02 && angle < 0.3, "{angle}");
}

#[test]
fn what_stands_on_a_crumpled_body_sinks_in_with_it() {
    let bounds = (Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 1.5, 2.0));
    let field = DentField::new("Body", bounds);
    let mut nodes = vec![node("Body", None, Vec3::ZERO, Vec3::ZERO)];
    for (i, z) in [-1.5_f32, -0.5, 0.5, 1.5].into_iter().enumerate() {
        let at = Vec3::new(0.0, 1.5, z);
        nodes.push(node(
            ["Part_Hood", "Part_Topside", "Turret", "Antenna_0"][i],
            Some(0),
            at,
            at,
        ));
    }
    let fan = Vec3::new(0.0, 1.4, -1.5);
    nodes.push(node("Spin_Z_Fan", Some(1), Vec3::NEG_Y * 0.1, fan));
    let model = ModelAsset {
        nodes,
        dents: Some(field.clone()),
        ..default()
    };
    let spec = Shell::Dustmite.spec();
    let pose = |dented| pose_body(&model, spec, &Motion::default(), &Parts::default(), dented);
    let (whole, dented) = (pose(false), pose(true));
    for i in 1..5 {
        let moved = dented[i].translation - whole[i].translation;
        let below = field.sink(model.nodes[i].rest_global.translation);
        assert!(moved.distance(below) < 1e-4, "{}", model.nodes[i].name);
    }
    // The hood carries its fan, so the fan does not sink twice.
    assert_eq!(dented[5].translation, whole[5].translation);
}

#[test]
fn a_hard_landing_lifts_the_body_off_wheels_that_have_no_room() {
    let spec = Shell::Nightshift.spec();
    let mut motion = Motion {
        headroom: Some(headroom(Shell::Nightshift)),
        ..default()
    };
    assert_eq!(leaning(spec, &motion).translation.y, 0.0);
    motion.pose.wheels[1].height = 0.28;
    let body = leaning(spec, &motion).translation.y;
    assert!((0.28 - body - 0.12).abs() < 1e-5, "{body}");
}

#[test]
fn rudders_swing_to_the_side_the_car_turns_to() {
    let nodes = vec![node("Rudder_R", None, Vec3::Y, Vec3::Y)];
    let model = ModelAsset { nodes, ..default() };
    let edge = |yaw_rate| {
        let motion = Motion {
            yaw_rate,
            ..default()
        };
        let locals = pose_body(
            &model,
            Shell::Skiff.spec(),
            &motion,
            &Parts::default(),
            false,
        );
        locals[0].rotation * Vec3::Z
    };
    assert!(edge(1.0).x < -0.1, "left turn");
    assert!(edge(-1.0).x > 0.1, "right turn");
    assert!(edge(50.0).z > 0.85, "never sideways into the wind");
}
