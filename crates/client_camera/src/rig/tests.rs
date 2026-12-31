use super::*;

const DT: f32 = 1.0 / 60.0;
const HAND: Look = Look {
    holding: false,
    back: false,
    free: false,
    patience: 1.0,
};

fn car(yaw: f32, speed: f32) -> Subject {
    Subject {
        entity: Entity::PLACEHOLDER,
        shell: Shell::Brickhouse,
        position: Vec3::ZERO,
        rotation: Quat::from_rotation_y(yaw),
        velocity: direction(yaw, 0.0) * speed,
        air_time: 0.0,
        boosting: false,
        guided: false,
        top_speed: 56.0,
        trailer: false,
        taste: Taste::default(),
    }
}

/// Where the lens would be in an empty room.
fn eye(rig: &CameraRig) -> Vec3 {
    rig.pivot + rig.arm(rig.yaw, rig.pitch) * rig.reach()
}

/// Drives for some seconds, turning at `rate` radians/s.
fn drive(rig: &mut CameraRig, car: &mut Subject, rate: f32, look: Look, seconds: f32) {
    let speed = car.velocity.length();
    for _ in 0..(seconds / DT).round() as usize {
        car.rotation = Quat::from_rotation_y(rate * DT) * car.rotation;
        car.velocity = car.forward() * speed;
        car.position += car.velocity * DT;
        rig.update(car, &look, DT);
    }
}

#[test]
fn it_starts_behind_the_car_and_stays_there() {
    let mut car = car(0.7, 24.0);
    let mut rig = CameraRig::default();
    rig.update(&car, &HAND, DT);
    assert!(rig.cut && (rig.yaw - 0.7).abs() < 1e-3);
    drive(&mut rig, &mut car, 0.0, HAND, 2.0);
    assert!(!rig.cut && wrap(rig.yaw - 0.7).abs() < 1e-3);
    let over_roof = rig.pivot - car.position;
    assert!(
        over_roof.xz().length() < 0.05,
        "no lag at a steady speed: {over_roof}"
    );
    let eye = eye(&rig);
    assert!(
        (eye - car.position).dot(car.forward()) < -8.0,
        "eye is behind the car"
    );
}

#[test]
fn at_rest_the_lens_is_where_the_framing_says() {
    for shell in Shell::ALL {
        let mut car = car(0.4, 0.0);
        car.shell = shell;
        let mut rig = CameraRig::default();
        drive(&mut rig, &mut car, 0.0, HAND, 4.0);
        let frame = car.framing();
        let (back, height) = frame.eye();
        let eye = eye(&rig);
        assert!((eye.y - height).abs() < 0.05, "{shell:?}: {eye}");
        let behind = -eye.dot(car.forward());
        assert!((behind - back).abs() < 0.05, "{shell:?}: {eye}");
        // The picture looks further down than the aim line, and to no other side.
        let middle = rig.rotation() * Vec3::NEG_Z;
        assert!((rig.pitch - pitch_of(middle) - frame.dip).abs() < 1e-3);
        assert!((yaw_of(middle) - rig.yaw).abs() < 1e-3);
    }
}

#[test]
fn the_car_leads_into_a_turn_but_not_out_of_the_picture() {
    for (rate, least, most) in [(0.8, 0.05, 0.2), (2.0, 0.15, 0.36), (2.7, 0.2, TURN_LEASH)] {
        let mut car = car(0.0, 30.0);
        let mut rig = CameraRig::default();
        drive(&mut rig, &mut car, rate, HAND, 1.5);
        let lead = wrap(yaw_of(car.forward()) - rig.yaw);
        assert!(
            (least..=most).contains(&lead),
            "turning at {rate}: leads by {lead}"
        );
    }
}

/// Drives on for a while and says how fast the view turns at most, and how much that speed changes
/// from one frame to the next.
fn watch(rig: &mut CameraRig, car: &mut Subject, rate: f32, seconds: f32) -> (f32, f32) {
    let (mut fastest, mut jerk, mut before) = (0.0f32, 0.0f32, None);
    for _ in 0..(seconds / DT).round() as usize {
        let last = rig.yaw;
        drive(rig, car, rate, HAND, DT);
        let speed = wrap(rig.yaw - last) / DT;
        fastest = fastest.max(speed.abs());
        jerk = jerk.max(before.map_or(0.0, |b: f32| (speed - b).abs()));
        before = Some(speed);
    }
    (fastest, jerk)
}

#[test]
fn a_car_that_spins_does_so_in_the_picture() {
    let mut car = car(0.0, 18.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 1.0);
    // More than two turns, faster than anybody wants to be turned around.
    let (fastest, _) = watch(&mut rig, &mut car, 9.0, 1.6);
    assert!(fastest <= TURN_SPEEDS.1, "{fastest} rad/s");
    let (fastest, jerk) = watch(&mut rig, &mut car, 0.0, 3.0);
    assert!(fastest <= TURN_SPEEDS.1 && jerk < 1.2, "{fastest} {jerk}");
    let off = wrap(rig.yaw - yaw_of(car.forward()));
    assert!(off.abs() < 0.03, "behind the car again: {off}");
}

#[test]
fn a_crash_does_not_whip_the_view_around() {
    let mut car = car(0.0, 50.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 1.0);
    // It bounces off a wall: from now on it slides to the side, at a third of the speed.
    car.velocity = direction(1.0, 0.0) * 17.0;
    let mut last = rig.yaw;
    for _ in 0..40 {
        car.position += car.velocity * DT;
        rig.update(&car, &HAND, DT);
        let speed = wrap(rig.yaw - last).abs() / DT;
        assert!(speed < 2.0, "{speed} rad/s");
        last = rig.yaw;
    }
    assert!(rig.yaw > 0.1, "it does look into the slide: {}", rig.yaw);
}

#[test]
fn the_hand_aims_and_the_view_swings_back_when_left_alone() {
    let mut car = car(0.0, 24.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 0.5);
    rig.aim_by(Vec2::new(1.6, 0.2));
    rig.update(&car, &HAND, DT);
    assert!((rig.yaw - 1.6).abs() < 1e-3, "the mouse acts at once");
    // The car turns below, the view stays with the room.
    drive(&mut rig, &mut car, 1.0, HAND, 0.9);
    assert!((rig.yaw - 1.6).abs() < 1e-3 && rig.chase == 0.0);
    // Left alone it comes back, gently at first and without a jump.
    let mut last = rig.yaw;
    let mut fastest = 0.0f32;
    for _ in 0..240 {
        drive(&mut rig, &mut car, 0.0, HAND, DT);
        fastest = fastest.max(wrap(rig.yaw - last).abs() / DT);
        last = rig.yaw;
    }
    assert!(
        wrap(rig.yaw - yaw_of(car.forward())).abs() < 0.01,
        "back behind"
    );
    assert!(fastest < 3.5, "swings at {fastest} rad/s");
}

#[test]
fn firing_holds_an_aimed_view_and_standing_still_does_too() {
    let mut rig = CameraRig::default();
    let mut moving = car(0.0, 24.0);
    rig.update(&moving, &HAND, DT);
    rig.aim_by(Vec2::new(1.2, 0.0));
    let fire = Look {
        holding: true,
        ..HAND
    };
    drive(&mut rig, &mut moving, 0.0, fire, 4.0);
    assert!((rig.yaw - 1.2).abs() < 1e-3);
    let mut parked = car(0.0, 0.0);
    parked.position = moving.position;
    drive(&mut rig, &mut parked, 0.0, HAND, 4.0);
    assert!(
        (rig.yaw - 1.2).abs() < 1e-3,
        "a parked tank may look around"
    );
}

#[test]
fn drifts_and_jumps_turn_the_view_to_where_the_car_goes() {
    let mut slide = car(0.0, 30.0);
    // Nose along -Z, moving 40 degrees to the left of it.
    slide.velocity = direction(0.7, 0.0) * 30.0;
    let mut rig = CameraRig::default();
    for _ in 0..180 {
        slide.position += slide.velocity * DT;
        rig.update(&slide, &HAND, DT);
    }
    assert!(
        (0.3..0.5).contains(&rig.yaw),
        "looks into the slide: {}",
        rig.yaw
    );

    let mut fall = slide;
    fall.air_time = 0.8;
    fall.velocity = Vec3::new(0.0, -24.0, -24.0);
    for _ in 0..180 {
        rig.update(&fall, &HAND, DT);
    }
    assert!(rig.pitch < -0.3, "looks at the landing: {}", rig.pitch);
    assert!(rig.yaw.abs() < 0.05);

    // Reversing does not turn the camera around.
    let mut reverse = car(0.0, 0.0);
    reverse.velocity = Vec3::new(0.0, 0.0, 18.0);
    rig.release();
    for _ in 0..180 {
        rig.update(&reverse, &HAND, DT);
    }
    assert!(rig.yaw.abs() < 1e-3, "{}", rig.yaw);
}

#[test]
fn ramps_tilt_the_view_and_banks_roll_it_a_little() {
    let mut climb = car(0.0, 24.0);
    climb.rotation = Quat::from_rotation_x(30f32.to_radians());
    let mut rig = CameraRig::default();
    for _ in 0..240 {
        rig.update(&climb, &HAND, DT);
    }
    assert!((0.2..0.35).contains(&rig.pitch), "up a ramp: {}", rig.pitch);
    // The car stays where it is in the picture, and the eye over the ramp.
    let to_car = climb.position - eye(&rig);
    let below = rig.pitch - pitch_of(to_car);
    assert!((0.1..0.45).contains(&below), "{below} below the crosshair");
    let ground = (eye(&rig).z - climb.position.z) * -30f32.to_radians().tan();
    assert!(eye(&rig).y > ground + 2.0);

    let mut banked = car(0.0, 24.0);
    banked.rotation = Quat::from_rotation_z(0.7);
    rig.release();
    for _ in 0..240 {
        rig.update(&banked, &HAND, DT);
    }
    assert!(
        (0.02..0.08).contains(&rig.roll),
        "rolls with it: {}",
        rig.roll
    );
    let roof = banked.position + banked.rotation * Vec3::Y * banked.shell.spec().size.y;
    assert!(
        rig.pivot.distance(roof) > 1.0,
        "the pivot is clear of the roof"
    );
}

#[test]
fn a_tumbling_car_does_not_tumble_the_view() {
    let mut tumble = car(0.0, 12.0);
    let mut rig = CameraRig::default();
    for i in 0..300 {
        tumble.rotation = Quat::from_rotation_x(i as f32 * 0.08);
        rig.update(&tumble, &HAND, DT);
        assert!((-0.4..0.25).contains(&rig.pitch), "{}", rig.pitch);
    }
}

#[test]
fn looking_back_is_a_cut_and_returns_to_the_aimed_view() {
    let mut car = car(0.3, 24.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 0.5);
    rig.aim_by(Vec2::new(0.5, 0.1));
    let aimed = (rig.yaw, rig.pitch);
    let back = Look { back: true, ..HAND };
    rig.update(&car, &back, DT);
    assert!(rig.cut && wrap(rig.yaw - 0.3 - PI).abs() < 0.02);
    drive(&mut rig, &mut car, 0.0, back, 0.5);
    assert!(!rig.cut);
    rig.update(&car, &HAND, DT);
    assert!(rig.cut);
    assert!((rig.yaw - aimed.0).abs() < 1e-4 && (rig.pitch - aimed.1).abs() < 1e-4);
}

#[test]
fn a_respawn_is_a_cut_and_hard_stops_stay_within_reach() {
    let mut there = car(0.0, 56.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut there, 0.0, HAND, 1.0);
    // Into a wall: the camera swings closer, but keeps out of the car.
    there.velocity = Vec3::ZERO;
    let mut closest = f32::MAX;
    for _ in 0..60 {
        rig.update(&there, &HAND, DT);
        let eye = eye(&rig);
        closest = closest.min((eye - there.position).dot(-there.forward()));
    }
    assert!(closest > 6.0, "eye came within {closest}");
    there.position += Vec3::new(200.0, 10.0, 0.0);
    rig.update(&there, &HAND, DT);
    assert!(rig.cut && rig.pivot.distance(there.position) < 6.0);
}

#[test]
fn looking_up_keeps_the_eye_over_the_floor() {
    for shell in Shell::ALL {
        let mut car = car(0.0, 0.0);
        car.shell = shell;
        let mut rig = CameraRig::default();
        rig.update(&car, &HAND, DT);
        rig.aim_by(Vec2::new(0.0, 2.0));
        let eye = eye(&rig);
        assert!(eye.y > 1.2, "{shell:?}: {eye}");
        assert_eq!(rig.pitch, PITCH_UP);
    }
}

#[test]
fn circling_the_wreck_starts_from_the_last_picture() {
    let mut car = car(0.4, 36.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 1.0, HAND, 1.0);
    let wreck = car.position + Vec3::new(2.0, 1.5, 0.0);
    let mut last = eye(&rig);
    let start = rig.yaw;
    for _ in 0..180 {
        rig.circle(wreck, 19.0, None, DT);
        assert!(!rig.cut);
        let now = eye(&rig);
        assert!(now.distance(last) < 1.5, "jumped from {last} to {now}");
        last = now;
    }
    assert!(rig.pivot.distance(wreck) < 0.2);
    assert!((rig.pitch - CIRCLE_PITCH).abs() < 0.02 && wrap(rig.yaw - start) > 0.5);
    // The next car is a new picture.
    rig.update(&car, &HAND, DT);
    assert!(rig.cut && wrap(rig.yaw - yaw_of(car.forward())).abs() < 0.01);
    // Coming from somewhere else, there is nothing to continue.
    rig.release();
    rig.circle(Vec3::splat(100.0), 19.0, None, DT);
    assert!(rig.cut && rig.pivot.distance(Vec3::splat(100.0)) < 1e-2);
}

#[test]
fn a_flying_wreck_stays_in_the_picture() {
    let mut car = car(0.0, 48.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 1.0);
    // The blast throws it forward and up, then it falls, bounces and lies there.
    let (mut at, mut speed) = (car.position, Vec3::new(0.0, 15.0, -40.0));
    let mut last = eye(&rig);
    for _ in 0..180 {
        speed.y -= GRAVITY * DT;
        at += speed * DT;
        if at.y < 0.0 {
            at.y = 0.0;
            speed = Vec3::new(0.0, -speed.y * 0.3, speed.z * 0.6);
        }
        rig.circle(at, 19.0, None, DT);
        let eye = eye(&rig);
        let off = (rig.rotation() * Vec3::NEG_Z).angle_between(at - eye);
        assert!(off < 0.22, "{off} rad from the middle of the picture");
        assert!(eye.distance(last) < 2.5, "jumped from {last} to {eye}");
        last = eye;
    }
}

#[test]
fn the_circle_stops_with_the_culprit_in_the_picture() {
    let mut car = car(0.0, 36.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 0.5);
    let wreck = car.position;
    // He is behind us and to the left, so the camera has to turn by 150 degrees.
    let culprit = wreck + direction(2.6, 0.0) * 50.0;
    let (mut last, mut fastest) = (rig.yaw, 0.0f32);
    for _ in 0..240 {
        rig.circle(wreck, 19.0, Some(culprit), DT);
        fastest = fastest.max(wrap(rig.yaw - last).abs() / DT);
        last = rig.yaw;
    }
    assert!((rig.yaw - 2.6).abs() < 0.02, "{}", rig.yaw);
    assert!(fastest <= SEARCH_SPEED, "turned at {fastest} rad/s");
    // Somebody right on top of the wreck does not make it spin.
    for i in 0..120 {
        let nervous = wreck + Vec3::new((i as f32).sin(), 0.0, (i as f32).cos());
        rig.circle(wreck, 19.0, Some(nervous), DT);
    }
    assert!((0.4..0.9).contains(&(rig.yaw - 2.6)), "{}", rig.yaw);
}

#[test]
fn a_cut_to_the_open_side_of_the_wreck_stays_there() {
    let wreck = Vec3::new(40.0, 1.6, -20.0);
    let mut rig = CameraRig::default();
    rig.release();
    rig.circle(wreck, 19.0, None, DT);
    rig.circle_from(2.0, -0.65);
    assert!(rig.cut);
    let beyond = wreck + direction(2.0, 0.0) * 50.0;
    for _ in 0..120 {
        rig.circle(wreck, 19.0, Some(beyond), DT);
        assert!(!rig.cut);
        let off = wrap(rig.yaw - 2.0).abs() + (rig.pitch + 0.65).abs();
        assert!(off < 0.01, "it turned to {} {}", rig.yaw, rig.pitch);
    }
    // The next wreck is looked at from the usual height again.
    rig.release();
    rig.circle(wreck, 19.0, None, DT);
    assert!((rig.pitch - CIRCLE_PITCH).abs() < 1e-3);
}

#[test]
fn a_wall_behind_the_car_makes_the_view_look_down_on_it() {
    let mut car = car(0.3, 0.0);
    let mut rig = CameraRig::default();
    drive(&mut rig, &mut car, 0.0, HAND, 0.5);
    let level = rig.pitch;
    rig.squeeze = 1.0;
    drive(&mut rig, &mut car, 0.0, HAND, 2.5);
    let tilted = rig.pitch - level;
    assert!((tilted + SQUEEZE_TILT).abs() < 0.01, "{tilted}");
    // Whoever aims by hand keeps the view.
    rig.aim_by(Vec2::new(0.2, 0.1));
    let aimed = rig.pitch;
    rig.squeeze = 0.0;
    drive(&mut rig, &mut car, 0.0, HAND, 0.5);
    assert_eq!(rig.pitch, aimed);
}

#[test]
fn in_the_air_the_view_belongs_to_the_hands_and_returns_to_the_nose() {
    let mut rig = CameraRig::default();
    let flying = Subject {
        guided: true,
        air_time: 1.0,
        ..car(0.0, 60.0)
    };
    let run = |rig: &mut CameraRig, look: &Look, seconds: f32| {
        for _ in 0..(seconds * 60.0) as u32 {
            rig.update(&flying, look, 1.0 / 60.0);
        }
    };
    run(&mut rig, &HAND, 0.1);
    rig.aim_by(Vec2::new(0.8, 0.5));
    let (yaw, pitch) = (rig.yaw, rig.pitch);
    run(&mut rig, &HAND, 4.0);
    assert!((rig.yaw - yaw).abs() + (rig.pitch - pitch).abs() < 1e-4);
    assert!(!rig.free, "the car follows it");
    // The eye goes under a car that climbs, to keep it in the picture.
    assert!(rig.arm(rig.yaw, rig.pitch).y < -0.1);
    let free = Look { free: true, ..HAND };
    rig.aim_by(Vec2::new(1.0, -0.9));
    run(&mut rig, &free, 0.5);
    assert!(rig.free && (rig.yaw - yaw - 1.0).abs() < 1e-3);
    run(&mut rig, &HAND, 1.0);
    assert!(!rig.free && rig.yaw.abs() < 0.07, "{}", rig.yaw);
}
