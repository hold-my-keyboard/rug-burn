//! One rule at a time, with cars that do what the test says.

use crate::stage::{Drivers, Log, RING, Stage, person, yaw_of};
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::prelude::*;

const RAM: DamageSource = DamageSource::Ram;

/// A running match in which nobody drives on their own.
fn quiet(config: MatchConfig) -> Stage {
    let mut stage = Stage::new();
    stage.world().insert_resource(Drivers::Nobody);
    stage.start(config, vec![]);
    stage.wait_for_go();
    stage.clear_log();
    stage
}

fn rules(mode: GameMode) -> MatchConfig {
    MatchConfig::for_mode(mode)
}

/// A hit as the combat code reports it.
fn hit(stage: &mut Stage, victim: u8, by: u8, amount: f32) {
    let point = stage.position(victim);
    stage.send(FxCue::Hit {
        victim: SlotId(victim),
        by: Some(SlotId(by)),
        source: DamageSource::Primary(PrimaryWeapon::NailGatling),
        amount,
        point,
        part: PartId::Hood,
        killed: false,
    });
}

/// The first seat of each team, and a second one of team 0.
fn two_and_one(stage: &mut Stage) -> (u8, u8, u8) {
    let of = |stage: &mut Stage, team: u8| -> Vec<u8> {
        (0..12)
            .filter(|i| stage.combatant(SlotId(*i)).team == team)
            .collect()
    };
    let (first, second) = (of(stage, 0), of(stage, 1));
    (first[0], first[1], second[0])
}

#[test]
fn wrecks_streaks_and_assists_are_counted_and_called() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    let max = {
        let car = stage.car(3);
        stage.get::<Health>(car).max
    };
    // Seat 5 does a good part of the work, seat 6 only scratches the paint.
    hit(&mut stage, 3, 5, max * 0.5);
    hit(&mut stage, 3, 6, max * 0.05);
    stage.ticks(1);
    stage.wreck(3, Some(2), RAM);
    stage.ticks(1);
    stage.wreck(4, Some(2), RAM);
    stage.ticks(1);
    stage.wreck(5, Some(2), RAM);
    stage.ticks(1);
    stage.wreck(2, Some(7), RAM);
    stage.ticks(1);
    let scores = stage.scores();
    let of = |slot: u8| scores[&SlotId(slot)];
    assert_eq!((of(2).wrecks, of(2).points, of(2).deaths), (3, 3, 1));
    assert_eq!((of(2).streak, of(2).best_streak), (0, 3));
    assert_eq!((of(3).deaths, of(3).points), (1, 0));
    assert_eq!((of(5).assists, of(6).assists), (1, 0));
    assert_eq!(stage.log().assists, [(SlotId(5), SlotId(3))]);
    use Announcement as A;
    let by = SlotId(2);
    assert_eq!(
        stage.calls(),
        [
            A::FirstWreck { by },
            A::Streak { by, count: 3 },
            A::StreakEnded {
                of: by,
                by: Some(SlotId(7)),
                count: 3
            },
        ]
    );
}

#[test]
fn a_wrecked_car_comes_back_with_a_shield_that_ends_when_it_fires() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    stage.seconds(2.5);
    stage.wreck(3, Some(2), RAM);
    stage.ticks(1);
    assert!(!stage.cars().contains_key(&SlotId(3)));
    stage.seconds(2.9);
    assert!(!stage.cars().contains_key(&SlotId(3)));
    stage.seconds(0.2);
    let car = stage.car(3);
    assert!(stage.get::<Status>(car).shielded > 1.5);
    assert!(stage.get::<Health>(car).share() == 1.0);
    let input = &mut *stage.world().get_mut::<DriveInput>(car).unwrap();
    input.fire_primary = true;
    stage.ticks(2);
    assert_eq!(stage.get::<Status>(car).shielded, 0.0);
}

#[test]
fn respawns_keep_away_from_the_enemy_and_from_the_wreck() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    // Everybody stands in the west of the room.
    for slot in 0..12u8 {
        let (row, column) = (slot / 4, slot % 4);
        let to = Vec3::new(
            -150.0 - 16.0 * f32::from(row),
            0.3,
            f32::from(column) * 14.0 - 60.0,
        );
        stage.place(slot, to, 0.0);
    }
    stage.seconds(0.5);
    for slot in 0..4 {
        stage.wreck(slot, Some(11), RAM);
    }
    stage.seconds(3.2);
    let back: Vec<Vec3> = (0..4).map(|slot| stage.position(slot)).collect();
    for (slot, p) in back.iter().enumerate() {
        assert!(p.x > 20.0, "seat {slot} came back at {p}");
        for other in &back[slot + 1..] {
            assert!(p.distance(*other) > 12.0);
        }
    }
}

#[test]
fn friendly_fire_costs_the_team_a_point() {
    let mut stage = quiet(MatchConfig {
        friendly_fire: true,
        ..rules(GameMode::TeamDemolition)
    });
    let (a, mate, enemy) = two_and_one(&mut stage);
    stage.wreck(enemy, Some(a), RAM);
    stage.ticks(1);
    assert_eq!(stage.state().team_score, [1, 0]);
    stage.wreck(mate, Some(a), RAM);
    stage.ticks(1);
    assert_eq!(stage.state().team_score, [0, 0]);
    let scores = stage.scores();
    let score = scores[&SlotId(a)];
    assert_eq!((score.wrecks, score.points, score.streak), (1, 0, 0));
}

#[test]
fn without_friendly_fire_an_accident_among_mates_costs_nothing() {
    let mut stage = quiet(rules(GameMode::TeamDemolition));
    let (a, mate, enemy) = two_and_one(&mut stage);
    stage.wreck(enemy, Some(a), RAM);
    stage.wreck(mate, Some(a), DamageSource::Fall);
    stage.ticks(1);
    assert_eq!(stage.state().team_score, [1, 0]);
    let scores = stage.scores();
    assert_eq!(scores[&SlotId(a)].wrecks, 1);
    assert_eq!(scores[&SlotId(mate)].deaths, 1);
}

#[test]
fn a_match_waits_for_the_arena() {
    let mut stage = Stage::new();
    let info = stage.world().remove_resource::<ArenaInfo>().unwrap();
    stage.world().insert_resource(ArenaInfo::default());
    stage.start(rules(GameMode::RaceToKill), vec![]);
    stage.seconds(1.0);
    assert_eq!(stage.state().phase, MatchPhase::Idle);
    stage.world().insert_resource(info);
    stage.ticks(1);
    assert_eq!(stage.state().phase, MatchPhase::Countdown);
    assert_eq!(stage.scores()[&SlotId(0)].gate, 1);
}

#[test]
fn the_last_minute_pays_double_and_a_tie_goes_to_sudden_death() {
    let mut stage = quiet(rules(GameMode::TeamDemolition));
    let (a, _, enemy) = two_and_one(&mut stage);
    stage.world().resource_mut::<MatchState>().clock = 60.5;
    stage.seconds(1.0);
    assert_eq!(stage.calls(), [Announcement::OneMinuteLeft]);
    stage.wreck(enemy, Some(a), RAM);
    stage.seconds(4.0);
    assert_eq!(stage.state().team_score, [2, 0]);
    stage.wreck(a, Some(enemy), RAM);
    stage.ticks(1);
    assert_eq!(stage.state().team_score, [2, 2]);

    stage.world().resource_mut::<MatchState>().clock = 0.5;
    stage.seconds(1.0);
    assert!(stage.state().sudden_death && stage.state().phase == MatchPhase::Live);
    assert!(stage.state().clock > 55.0);
    stage.seconds(4.0);
    stage.wreck(a, Some(enemy), RAM);
    stage.ticks(1);
    assert_eq!(stage.state().phase, MatchPhase::Over);
    assert_eq!(stage.state().winning_team, Some(1));
    assert!(stage.results().sudden_death);
    assert_eq!(
        stage.calls().last(),
        Some(&Announcement::MatchOver {
            winner: None,
            team: Some(1)
        })
    );
}

#[test]
fn only_a_car_alone_in_the_zone_scores_and_the_zone_moves_on() {
    let mut stage = quiet(rules(GameMode::KingOfTheDresser));
    let spot = |stage: &Stage| {
        let zone = stage.state().zone as usize;
        stage.app.world().resource::<ArenaInfo>().zones[zone].position
    };
    // The spots are free of cars at the start.
    let first = stage.state().zone;
    for slot in 0..12 {
        let side = f32::from(slot) * 16.0 - 90.0;
        stage.place(slot, Vec3::new(side, 0.3, 200.0), 0.0);
    }
    let center = spot(&stage) + Vec3::Y * 0.3;
    stage.place(4, center, 0.0);
    stage.seconds(3.0);
    assert_eq!(stage.state().zone_owner, Some(SlotId(4)));
    let held = stage.scores()[&SlotId(4)];
    assert!((held.zone_seconds - 3.0).abs() < 0.1 && held.points == 2);
    assert_eq!(
        stage.calls(),
        [Announcement::ZoneCaptured { by: SlotId(4) }]
    );

    stage.place(5, center + Vec3::X * 12.0, 0.0);
    stage.seconds(1.0);
    assert!(stage.state().zone_contested && stage.state().zone_owner.is_none());
    let now = stage.scores()[&SlotId(4)];
    assert!(now.zone_seconds - held.zone_seconds < 0.1);

    // A wreck counts for the record, not for the crown.
    stage.wreck(4, Some(5), RAM);
    stage.seconds(1.0);
    let taker = stage.scores()[&SlotId(5)];
    assert!(taker.wrecks == 1 && taker.points <= 1 && taker.zone_seconds > 0.8);

    stage.clear_log();
    let left = stage.state().zone_clock;
    stage.seconds(left - MatchState::ZONE_WARNING + 0.1);
    assert!(stage.state().zone_warning());
    let next = stage.state().next_zone;
    stage.seconds(MatchState::ZONE_WARNING);
    assert_eq!(stage.state().zone, next);
    assert_ne!(next, first);
    let calls = stage.calls();
    assert!(calls.contains(&Announcement::ZoneMoving));
    assert!(calls.contains(&Announcement::ZoneMoved { spot: next }));
}

#[test]
fn falling_out_of_the_room_is_a_wreck_for_whoever_pushed() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    hit(&mut stage, 3, 8, 10.0);
    stage.ticks(1);
    stage.place(3, Vec3::new(0.0, 0.3, 500.0), 0.0);
    stage.place(4, Vec3::new(0.0, -80.0, 0.0), 0.0);
    stage.ticks(2);
    let scores = stage.scores();
    assert_eq!(scores[&SlotId(8)].wrecks, 1);
    assert_eq!(scores[&SlotId(4)].deaths, 1);
    assert_eq!(
        stage.log().wrecked,
        [(SlotId(3), Some(SlotId(8))), (SlotId(4), None)]
    );
    stage.seconds(3.2);
    assert_eq!(stage.cars().len(), 12);
}

/// The physics engine has lost its mind about one car.
#[derive(Resource)]
struct Broken(SlotId);

fn break_car(
    mut commands: Commands,
    broken: Option<Res<Broken>>,
    mut cars: Query<(&Vehicle, &mut Position, &mut LinearVelocity)>,
) {
    let Some(broken) = broken else { return };
    for (vehicle, mut position, mut velocity) in &mut cars {
        if vehicle.slot == broken.0 {
            position.0 = Vec3::NAN;
            velocity.0 = Vec3::NAN;
        }
    }
    commands.remove_resource::<Broken>();
}

#[test]
fn a_position_that_is_not_a_number_costs_the_car_and_nothing_else() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    stage.app.add_systems(
        FixedPostUpdate,
        break_car
            .after(PhysicsSystems::Last)
            .before(SimPostSet::Impacts),
    );
    stage.world().insert_resource(Broken(SlotId(3)));
    stage.seconds(3.5);
    assert_eq!(stage.cars().len(), 12);
    assert_eq!(stage.scores()[&SlotId(3)].deaths, 1);
    assert!((0..12).all(|slot| stage.position(slot).is_finite()));
}

#[test]
fn a_driver_who_gets_nowhere_is_put_back_on_the_road() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    // Nose against a block.
    stage.place(3, Vec3::new(45.0, 0.3, 31.0), 0.0);
    for _ in 0..(8.0 * TICK_HZ) as usize {
        let car = stage.car(3);
        stage.world().get_mut::<DriveInput>(car).unwrap().throttle = 0.5;
        stage.ticks(1);
        if !stage.log().put_back.is_empty() {
            break;
        }
    }
    let (slot, from, to) = stage.log().put_back[0];
    assert!(slot == SlotId(3) && from.distance(to) > 10.0);
    assert!((to.with_y(0.0).length() - RING).abs() < 5.0, "{to}");
    let car = stage.car(3);
    assert!(stage.get::<LinearVelocity>(car).length() < 5.0);
}

#[test]
fn holding_the_reset_button_works_unless_somebody_is_shooting() {
    let mut stage = quiet(rules(GameMode::Deathmatch));
    stage.seconds(4.0);
    let hold = |stage: &mut Stage, slot: u8, seconds: f32| {
        for _ in 0..(seconds * TICK_HZ as f32) as usize {
            let car = stage.car(slot);
            stage.world().get_mut::<DriveInput>(car).unwrap().flip = true;
            stage.ticks(1);
        }
        let car = stage.car(slot);
        stage.world().get_mut::<DriveInput>(car).unwrap().flip = false;
    };
    hold(&mut stage, 2, 1.5);
    assert_eq!(stage.log().put_back.len(), 1);
    hit(&mut stage, 5, 6, 5.0);
    hold(&mut stage, 5, 1.5);
    assert_eq!(stage.log().put_back.len(), 1);
}

/// Drives a car round the ring from one gate to just past another, by hand.
fn carry_round(stage: &mut Stage, slot: u8, from: f32, to: f32) {
    let steps = ((to - from).abs() * 200.0).ceil() as usize;
    for i in 0..=steps {
        let turn = from + (to - from) * i as f32 / steps as f32;
        let (sin, cos) = (turn * std::f32::consts::TAU).sin_cos();
        let at = Vec3::new(sin * RING, 0.3, -cos * RING);
        let ahead = Vec3::new(cos, 0.0, sin) * (to - from).signum();
        stage.place(slot, at, yaw_of(ahead));
        stage.ticks(1);
    }
}

#[test]
fn a_race_counts_gates_in_order_and_laps_at_the_line() {
    let mut stage = quiet(MatchConfig {
        laps: 2,
        ..rules(GameMode::RaceToKill)
    });
    let gate = |stage: &mut Stage| {
        let score = stage.scores()[&SlotId(3)];
        (score.lap, score.gate)
    };
    assert_eq!(gate(&mut stage), (0, 1));
    carry_round(&mut stage, 3, -0.02, 0.02);
    assert_eq!(gate(&mut stage), (0, 1), "the start line is no lap");
    carry_round(&mut stage, 3, 0.02, 0.27);
    assert_eq!(gate(&mut stage), (0, 3));
    assert_eq!(stage.scores()[&SlotId(3)].rank, 1);
    // Back through the gate and forward again changes nothing.
    carry_round(&mut stage, 3, 0.27, 0.23);
    carry_round(&mut stage, 3, 0.23, 0.27);
    assert_eq!(gate(&mut stage), (0, 3));
    carry_round(&mut stage, 3, 0.27, 1.02);
    assert_eq!(gate(&mut stage), (1, 1));
    let score = stage.scores()[&SlotId(3)];
    assert!(score.best_lap > 1.0 && score.finish == 0);
    assert_eq!(stage.calls(), [Announcement::FinalLap { by: SlotId(3) }]);
    carry_round(&mut stage, 3, 1.02, 2.01);
    let score = stage.scores()[&SlotId(3)];
    assert_eq!((score.lap, score.finish, score.rank), (2, 1, 1));
    assert!(stage.state().closing && stage.state().clock <= 10.0);
    let car = stage.car(3);
    assert!(stage.app.world().get::<Ghost>(car).is_some());
    stage.seconds(11.0);
    assert_eq!(stage.state().winner, Some(SlotId(3)));
    let results = stage.results();
    assert_eq!(results.seats[0].score.finish, 1);
    assert_eq!(results.seats.len(), 12);
}

#[test]
fn a_racer_comes_back_at_the_last_gate_and_the_winner_of_a_duel_gets_boost() {
    let mut stage = quiet(rules(GameMode::RaceToKill));
    carry_round(&mut stage, 3, 0.0, 0.28);
    carry_round(&mut stage, 4, 0.0, 0.2);
    let killer = stage.car(4);
    stage.world().get_mut::<VehicleState>(killer).unwrap().boost = 0.1;
    stage.world().get_mut::<Health>(killer).unwrap().current = 40.0;
    stage.wreck(3, Some(4), RAM);
    stage.ticks(1);
    assert!(stage.get::<VehicleState>(killer).boost > 0.95);
    assert!(stage.get::<Health>(killer).current > 50.0);
    stage.seconds(2.1);
    // Gate 2 of 8 is at a quarter turn.
    let back = stage.position(3);
    assert!(back.distance(Vec3::X * RING) < 30.0, "{back}");
    let car = stage.car(3);
    let nose = stage.get::<Rotation>(car).0 * Vec3::NEG_Z;
    assert!(nose.z > 0.8, "faces {nose}");
    assert_eq!(stage.scores()[&SlotId(3)].gate, 3);
}

#[test]
fn a_racer_who_fails_again_and_again_gets_past_the_trouble() {
    let mut stage = quiet(rules(GameMode::RaceToKill));
    // Gate 2 at a quarter turn is done, gate 3 is next. Trouble waits halfway.
    carry_round(&mut stage, 3, 0.0, 0.25 + 0.5 / 8.0);
    let turn = |p: Vec3| (p.x.atan2(-p.z) / std::f32::consts::TAU).rem_euclid(1.0);
    let mut turns = Vec::new();
    for _ in 0..8 {
        stage.wreck(3, None, DamageSource::Hazard);
        stage.seconds(2.1);
        turns.push(turn(stage.position(3)));
    }
    assert_eq!(stage.scores()[&SlotId(3)].gate, 3, "no gate for free");
    assert!(
        (turns[0] - 0.25).abs() < 0.02,
        "first at the gate: {turns:?}"
    );
    // A little further than the gate: it comes back rolling.
    assert!(
        turns[..2].iter().all(|t| *t > 0.15 && *t < 0.27),
        "{turns:?}"
    );
    assert!(
        turns[2] > 0.25 + 0.5 / 8.0,
        "then beyond where it had come to: {turns:?}"
    );
    assert!(turns[2..].windows(2).all(|t| t[1] >= t[0] - 1e-3));
    assert!(
        turns[7] > 0.34 && turns[7] < 0.375,
        "but not beyond the next gate: {turns:?}"
    );
}

#[test]
fn a_racer_who_leaves_the_room_loses_time_and_not_the_car() {
    let mut stage = quiet(rules(GameMode::RaceToKill));
    carry_round(&mut stage, 3, 0.0, 0.28);
    stage.place(3, Vec3::new(0.0, -60.0, 0.0), 0.0);
    stage.seconds(3.5);
    assert_eq!(stage.scores()[&SlotId(3)].deaths, 0);
    assert_eq!(stage.log().put_back.len(), 1);
    let (_, _, to) = stage.log().put_back[0];
    assert!(to.distance(Vec3::X * RING) < 30.0, "{to}");
    // Nobody drives, but it came back rolling along the course.
    let on = stage.position(3);
    assert!(on.z > to.z + 5.0, "from {to} to {on}");
}

#[test]
fn nobody_shoots_at_the_start_of_a_race() {
    let mut stage = quiet(rules(GameMode::RaceToKill));
    let car = stage.car(3);
    let pull = |stage: &mut Stage| {
        let mut input = stage.world().get_mut::<DriveInput>(car).unwrap();
        input.fire_primary = true;
        input.fire_secondary = true;
        stage.ticks(1);
        let input = stage.get::<DriveInput>(car);
        (input.fire_primary, input.fire_secondary)
    };
    assert_eq!(pull(&mut stage), (false, false));
    stage.seconds(MatchState::RACE_TRUCE);
    assert_eq!(pull(&mut stage), (true, true));
}

#[test]
fn a_person_begins_the_default_match_at_the_finest_place() {
    let mut stage = Stage::new();
    stage.world().insert_resource(Drivers::Nobody);
    let me = vec![person("Me", Shell::Brickhouse)];
    stage.start(rules(GameMode::Deathmatch), me);
    stage.ticks(2);
    let first = stage.app.world().resource::<ArenaInfo>().spawns[0].position;
    let here = stage.position(0);
    assert!(here.distance(first) < 3.0, "{here} instead of {first}");
}

#[test]
fn driving_against_the_course_is_noticed_and_forgiven() {
    let mut stage = quiet(rules(GameMode::RaceToKill));
    let wrong = |stage: &mut Stage| stage.scores()[&SlotId(3)].wrong_way;
    stage.place(3, Vec3::new(RING, 0.3, 60.0), yaw_of(Vec3::NEG_Z));
    let push = |stage: &mut Stage, velocity: Vec3, seconds: f32| {
        for _ in 0..(seconds * TICK_HZ as f32) as usize {
            let car = stage.car(3);
            stage.world().get_mut::<LinearVelocity>(car).unwrap().0 = velocity;
            stage.ticks(1);
        }
    };
    carry_round(&mut stage, 3, 0.0, 0.3);
    stage.place(3, Vec3::new(RING, 0.3, 20.0), yaw_of(Vec3::NEG_Z));
    push(&mut stage, Vec3::NEG_Z * 30.0, 0.8);
    assert!(!wrong(&mut stage), "a moment is no crime");
    push(&mut stage, Vec3::NEG_Z * 30.0, 0.6);
    assert!(wrong(&mut stage));
    stage.place(3, Vec3::new(RING, 0.3, 0.0), yaw_of(Vec3::Z));
    push(&mut stage, Vec3::Z * 30.0, 0.5);
    assert!(!wrong(&mut stage));
}

#[test]
fn people_join_and_leave_a_running_match() {
    let mut stage = Stage::new();
    stage.start(
        rules(GameMode::TeamDemolition),
        vec![person("Host", Shell::Brickhouse)],
    );
    stage.wait_for_go();
    stage.seconds(20.0);
    stage.clear_log();
    let bots = |stage: &mut Stage| {
        (0..12)
            .filter(|i| stage.combatant(SlotId(*i)).bot.is_some())
            .count()
    };
    assert_eq!(bots(&mut stage), 11);
    stage.send(JoinMatch {
        token: 77,
        seat: person("Guest", Shell::Longhaul),
    });
    stage.ticks(2);
    let answer = stage.log().answers[0];
    let slot = answer.slot.unwrap();
    assert_eq!(answer.token, 77);
    assert_eq!(stage.seats().len(), 12);
    assert_eq!(bots(&mut stage), 10);
    let guest = stage.combatant(slot);
    assert_eq!((guest.name.as_str(), guest.team), ("Guest", 1));
    assert_eq!(stage.scores()[&slot].deaths, 0);
    let car = stage.car(slot.0);
    assert_eq!(stage.get::<Vehicle>(car).shell, Shell::Longhaul);
    assert!(stage.calls().contains(&Announcement::Joined { slot }));

    stage.seconds(5.0);
    let before = stage.scores()[&slot];
    stage.send(LeaveMatch { slot });
    stage.ticks(2);
    let after = stage.combatant(slot);
    assert!(after.bot.is_some() && after.name != "Guest");
    assert_eq!(stage.scores()[&slot].deaths, before.deaths);
    assert!(stage.calls().contains(&Announcement::Left { slot }));

    // Twelve more people: the last one finds the room full.
    for token in 0..12 {
        stage.send(JoinMatch {
            token,
            seat: person("Crowd", Shell::Dustmite),
        });
    }
    stage.ticks(2);
    let answers: Vec<SeatAssigned> = stage.log().answers[1..].to_vec();
    assert_eq!(answers.iter().filter(|a| a.slot.is_some()).count(), 11);
    assert_eq!(answers[11].slot, None);
    assert_eq!(bots(&mut stage), 0);
    let teams = (0..12).filter(|i| stage.combatant(SlotId(*i)).team == 0);
    assert_eq!(teams.count(), 6);
}

#[test]
fn a_small_match_grows_with_its_visitors_and_nobody_joins_after_the_end() {
    let mut stage = Stage::new();
    stage.world().insert_resource(Drivers::Nobody);
    stage.send(JoinMatch {
        token: 1,
        seat: person("Early", Shell::Skiff),
    });
    stage.ticks(1);
    assert_eq!(stage.log().answers[0].slot, None);
    let config = MatchConfig {
        combatants: 1,
        ..rules(GameMode::RaceToKill)
    };
    stage.start(config, vec![person("Host", Shell::Skiff)]);
    stage.wait_for_go();
    for token in [2, 3] {
        stage.send(JoinMatch {
            token,
            seat: person("Friend", Shell::Zipline),
        });
    }
    stage.ticks(2);
    let slots: Vec<_> = stage.log().answers.iter().map(|a| a.slot).collect();
    assert_eq!(slots, [Some(SlotId(1)), Some(SlotId(2))]);
    assert_eq!(stage.cars().len(), 3);
    assert_ne!(
        stage.combatant(SlotId(1)).name,
        stage.combatant(SlotId(2)).name
    );
    assert_eq!(stage.scores()[&SlotId(2)].gate, 1);
}

#[test]
fn a_test_drive_starts_at_once_and_never_ends_by_points() {
    let mut stage = Stage::new();
    stage.world().insert_resource(Drivers::Nobody);
    let config = MatchConfig {
        combatants: 1,
        score_limit: 0,
        minutes: 60.0,
        ..default()
    };
    stage.start(config, vec![person("Me", Shell::Thimble)]);
    stage.seconds(0.6);
    assert_eq!(stage.state().phase, MatchPhase::Live);
    stage.seconds(5.0);
    assert_eq!(stage.state().phase, MatchPhase::Live);
    assert_eq!(stage.world().resource::<Log>().wrecked, []);
}

#[test]
fn nobody_drives_before_the_green_light_or_after_the_end() {
    let mut stage = Stage::new();
    stage.world().insert_resource(Drivers::Nobody);
    stage.start(rules(GameMode::Deathmatch), vec![]);
    stage.ticks(2);
    let full = |stage: &mut Stage| {
        for car in stage.cars().into_values() {
            let mut input = stage.world().get_mut::<DriveInput>(car).unwrap();
            input.throttle = 1.0;
            input.fire_primary = true;
        }
        stage.ticks(1);
    };
    let from = stage.position(3);
    for _ in 0..180 {
        full(&mut stage);
    }
    assert_eq!(stage.state().phase, MatchPhase::Countdown);
    assert!(stage.position(3).distance(from) < 1.0);
    stage.world().resource_mut::<MatchState>().phase = MatchPhase::Over;
    full(&mut stage);
    let car = stage.car(3);
    let input = stage.get::<DriveInput>(car);
    assert!(input.handbrake && !input.fire_primary && input.throttle == 0.0);
}
