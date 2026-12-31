//! From knocking on the door to the podium, and out again.

use crate::common;

use bevy::prelude::*;
use common::*;
use core_sim::arena::PropHome;
use core_sim::prelude::*;
use net_sync::server::{Doors, ServerSettings};
use net_sync::{NetCommand, NetStatus};

fn rules(combatants: u8, minutes: f32) -> MatchConfig {
    MatchConfig {
        combatants,
        minutes,
        score_limit: 0,
        ..default()
    }
}

/// Everybody drives in circles through the middle of the room, each in their own way.
fn drive_about(peers: &mut [&mut Peer], round: usize) {
    for (i, peer) in peers.iter_mut().enumerate() {
        let angle = round as f32 * 0.01 + i as f32 * 2.0;
        let goal = Vec3::new(angle.sin(), 0.0, angle.cos()) * 60.0;
        head_for(peer, goal, 0.8);
    }
}

/// Nobody is wrecked in the next tick.
fn mend(server: &mut Peer) {
    server.set::<Health>(|_| true, |health| health.current = health.max);
    // A truck on the roof takes all of it at once.
    server.set::<Status>(
        |_| true,
        |status| (status.shielded, status.star) = (1.0, true),
    );
}

#[test]
fn a_match_from_the_lobby_to_the_podium_and_back() {
    let mut server = Peer::server(
        Pace::Fast,
        ServerSettings {
            results_seconds: 4.0,
            ..default()
        },
    );
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    // Twice, because the second match starts in a room that has seen one.
    for seed in [1, 2] {
        ann.ask(NetCommand::Start(MatchConfig {
            seed,
            ..rules(8, 0.5)
        }));
        let peers = &mut [&mut server, &mut ann, &mut bob];
        until_live(peers, 8);
        assert_ne!(peers[1].slot(), peers[2].slot());
        let mut round = 0;
        until(peers, "the end of the match", 60 * 120, |p| {
            round += 1;
            drive_about(&mut p[1..], round);
            p.iter().all(|peer| peer.state().phase == MatchPhase::Over)
        });
        until(peers, "results for everybody", 60, |p| {
            p.iter().all(|peer| !peer.results().is_empty())
        });
        assert_eq!(peers[0].results(), peers[1].results());
        assert_eq!(peers[0].results(), peers[2].results());
        let scores = peers[0].all::<Score>().len();
        assert_eq!(scores, 8);
        // The cars roll to a stop, and then everybody must have them in the same place.
        run(peers, 180);
        let truth = peers[0].cars();
        for peer in &mut peers[1..] {
            for ((slot, theirs), (_, real)) in peer.cars().into_iter().zip(&truth) {
                let off = theirs.distance(*real);
                assert!(off < 1.0, "{slot:?} is {off} units off after the match");
            }
        }
        until(peers, "everybody back in the lobby", 60 * 8, |p| {
            p[1..]
                .iter_mut()
                .all(|peer| in_lobby(peer) && peer.cars().is_empty() && peer.seats().is_empty())
        });
        // Whoever still looks at the podium keeps the numbers.
        assert!(!ann.results().is_empty());
    }
}

#[test]
fn joining_late_leaving_and_vanishing() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let port = server.port();
    let mut ann = Peer::player(Pace::Fast, "Ann");
    ann.join(port);
    until(&mut [&mut server, &mut ann], "Ann in the lobby", 900, |p| {
        in_lobby(p[1])
    });
    ann.ask(NetCommand::Start(rules(5, 20.0)));
    until_live(&mut [&mut server, &mut ann], 5);
    for round in 0..300 {
        drive_about(&mut [&mut ann], round);
        run(&mut [&mut server, &mut ann], 1);
    }

    // Bob comes into the running match and takes over a bot's car.
    let mut bob = Peer::player(Pace::Fast, "Bob");
    bob.join(port);
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until_live(peers, 5);
    let seat = |peer: &mut Peer| {
        let seats = peer.seats();
        assert_eq!(seats.len(), 5);
        seats.into_iter().find(|s| s.name == "Bob")
    };
    let his = seat(peers[0]).expect("a seat for Bob");
    assert_eq!(his.bot, None);
    assert_eq!(peers[2].slot(), Some(his.slot));
    until(peers, "Ann sees Bob's name", 60, |p| seat(p[1]).is_some());
    let before = peers[0].car(his.slot).unwrap();
    for _ in 0..180 {
        head_for(peers[2], Vec3::ZERO, 1.0);
        run(peers, 1);
    }
    let after = peers[0].car(his.slot).unwrap();
    assert!(
        before.distance(after) > 5.0,
        "the server moves Bob's car: {before} {after}"
    );

    // He leaves, and a bot drives on in the same car: nobody sees it vanish.
    until_live(peers, 5);
    let his_car = |peer: &mut Peer| {
        let world = peer.0.world_mut();
        let mut cars = world.query::<(Entity, &Vehicle)>();
        let car = cars.iter(world).find(|(_, car)| car.slot == his.slot);
        car.map(|(entity, _)| entity)
    };
    let seen = his_car(peers[1]);
    bob.ask(NetCommand::Leave);
    assert_eq!(*bob.status(), NetStatus::Offline);
    let peers = &mut [&mut server, &mut ann, &mut bob];
    for round in 0..120 {
        mend(peers[0]);
        run(peers, 1);
        assert_eq!(his_car(peers[1]), seen, "after {round} rounds");
    }
    until(peers, "a bot in Bob's seat", 300, |p| {
        let driver = |p: &mut Peer| p.seats().iter().find(|s| s.slot == his.slot)?.bot;
        driver(p[0]).is_some() && driver(p[1]).is_some()
    });
    until_live(&mut peers[..2], 5);
    assert!(peers[2].cars().is_empty() && peers[2].seats().is_empty());

    // He comes back into his own seat, and then his computer dies.
    bob.join(port);
    until_live(&mut [&mut server, &mut ann, &mut bob], 5);
    let slot = bob.slot().unwrap();
    assert_eq!(slot, his.slot);
    let throttle = |server: &mut Peer| {
        let world = server.0.world_mut();
        let mut cars = world.query::<(&Vehicle, &DriveInput)>();
        let his = cars.iter(world).find(|(car, _)| car.slot == slot);
        his.map(|(_, wish)| wish.throttle)
    };
    for _ in 0..30 {
        head_for(&mut bob, Vec3::ZERO, 1.0);
        run(&mut [&mut server, &mut ann, &mut bob], 1);
    }
    // There is no car while he waits for a new one.
    assert!(throttle(&mut server).is_none_or(|t| t == 1.0));
    drop(bob);
    run(&mut [&mut server, &mut ann], 60);
    assert!(
        throttle(&mut server).is_none_or(|t| t == 0.0),
        "his car rolls out"
    );
    until(
        &mut [&mut server, &mut ann],
        "the server notices that Bob is gone",
        60 * 15,
        |p| p[0].seats().iter().filter(|s| s.bot.is_none()).count() == 1,
    );
    until_live(&mut [&mut server, &mut ann], 5);
}

#[test]
fn four_people_drive_in_one_match() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let port = server.port();
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    let mut cleo = Peer::player(Pace::Fast, "Cleo");
    let mut dan = Peer::player(Pace::Fast, "Dan");
    cleo.join(port);
    dan.join(port);
    let peers = &mut [&mut server, &mut ann, &mut bob, &mut cleo, &mut dan];
    until(peers, "four in the lobby", 900, |p| {
        p[1..].iter().all(|peer| match peer.status() {
            NetStatus::Lobby { players, .. } => players.len() == 4,
            _ => false,
        })
    });
    peers[1].ask(NetCommand::Start(rules(4, 5.0)));
    until_live(peers, 4);
    let mut slots: Vec<_> = peers[1..].iter_mut().filter_map(|p| p.slot()).collect();
    slots.sort();
    slots.dedup();
    assert_eq!(slots.len(), 4, "everybody has a seat of their own");
    for round in 0..600 {
        drive_about(&mut peers[1..], round);
        mend(peers[0]);
        run(peers, 1);
    }
    for _ in 0..240 {
        for peer in &mut peers[1..] {
            peer.drive(DriveInput {
                handbrake: true,
                ..default()
            });
        }
        mend(peers[0]);
        run(peers, 1);
    }
    let truth = peers[0].cars();
    assert_eq!(truth.len(), 4);
    for (name, peer) in ["Ann", "Bob", "Cleo", "Dan"]
        .into_iter()
        .zip(&mut peers[1..])
    {
        let theirs = peer.cars();
        assert_eq!(theirs.len(), 4, "{name}");
        for ((slot, theirs), (_, real)) in theirs.into_iter().zip(&truth) {
            let off = theirs.distance(*real);
            assert!(off < 1.0, "{name} has {slot:?} {off} units off");
        }
    }
}

#[test]
fn a_change_of_the_car_always_arrives() {
    let drives = |shell| NetCommand::SetLoadout(Box::new(Loadout::stock(shell)));
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let port = server.port();
    let mut ann = Peer::player(Pace::Fast, "Ann");
    let mut bob = Peer::player(Pace::Fast, "Bob");
    ann.ask(drives(Shell::Skiff));
    ann.join(port);
    until(&mut [&mut server, &mut ann], "Ann in the lobby", 900, |p| {
        in_lobby(p[1])
    });
    // He changes his mind while he stands at the door.
    bob.ask(drives(Shell::Skiff));
    bob.join(port);
    bob.ask(drives(Shell::Bulwark));
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until(peers, "both see both cars", 900, |p| {
        p[1..].iter().all(|peer| match peer.status() {
            NetStatus::Lobby { players, .. } => {
                let shells = players.iter().map(|player| player.shell);
                shells.eq([Shell::Skiff, Shell::Bulwark])
            }
            _ => false,
        })
    });
    // And she in the moment before the start.
    ann.ask(drives(Shell::Dustmite));
    ann.ask(NetCommand::Start(rules(2, 5.0)));
    until_live(&mut [&mut server, &mut ann, &mut bob], 2);
    let mut cars = server.all::<Vehicle>();
    cars.sort_by_key(|car| car.slot);
    let shells: Vec<_> = cars.iter().map(|car| car.shell).collect();
    assert_eq!(shells, [Shell::Dustmite, Shell::Bulwark]);
}

#[test]
fn the_host_drives_too_and_takes_the_room_along() {
    let mut ann = Peer::player(Pace::Fast, "Ann");
    let mut bob = Peer::player(Pace::Fast, "Bob");
    ann.ask(NetCommand::Host { port: 0 });
    bob.join(ann.port());
    until(&mut [&mut ann, &mut bob], "both in Ann's lobby", 900, |p| {
        p.iter().all(|peer| match peer.status() {
            NetStatus::Lobby { players, .. } => players.len() == 2,
            _ => false,
        })
    });
    // Only she may start.
    bob.ask(NetCommand::Start(rules(4, 5.0)));
    run(&mut [&mut ann, &mut bob], 30);
    assert!(in_lobby(&ann) && in_lobby(&bob));
    ann.ask(NetCommand::Start(rules(4, 5.0)));
    let peers = &mut [&mut ann, &mut bob];
    until_live(peers, 4);
    let (hers, his) = (peers[0].slot().unwrap(), peers[1].slot().unwrap());
    assert_ne!(hers, his);
    let start = [peers[1].car(hers).unwrap(), peers[0].car(his).unwrap()];
    for _ in 0..180 {
        for peer in peers.iter_mut() {
            head_for(peer, Vec3::new(10.0, 0.0, 30.0), 1.0);
        }
        run(peers, 1);
    }
    let end = [peers[1].car(hers).unwrap(), peers[0].car(his).unwrap()];
    for (a, b) in start.iter().zip(&end) {
        assert!(a.distance(*b) > 10.0, "each sees the other drive: {a} {b}");
    }

    ann.ask(NetCommand::Leave);
    assert_eq!(*ann.status(), NetStatus::Offline);
    until(&mut [&mut ann, &mut bob], "Bob hears about it", 60, |p| {
        *p[1].status() == NetStatus::Failed("The host has left the game.".into())
    });
    // Both can play on alone.
    for peer in [&mut ann, &mut bob] {
        run(&mut [&mut *peer], 5);
        assert!(peer.cars().is_empty(), "no car stays behind");
        peer.0.world_mut().write_message(StartMatch {
            config: rules(3, 5.0),
            seats: vec![Seat {
                name: "Alone".into(),
                loadout: Loadout::default(),
                bot: None,
                local: true,
            }],
        });
        until_live(&mut [&mut *peer], 3);
        let slot = peer.slot().unwrap();
        let before = peer.car(slot).unwrap();
        for _ in 0..120 {
            head_for(peer, Vec3::ZERO, 1.0);
            run(&mut [&mut *peer], 1);
        }
        assert!(before.distance(peer.car(slot).unwrap()) > 5.0);
    }
}

#[test]
fn the_same_door_opens_again_at_once() {
    let mut ann = Peer::player(Pace::Fast, "Ann");
    ann.ask(NetCommand::Host { port: 0 });
    let port = ann.port();
    run(&mut [&mut ann], 30);
    ann.ask(NetCommand::Leave);
    ann.ask(NetCommand::Host { port });
    assert!(in_lobby(&ann), "{:?}", ann.status());
    assert_eq!(ann.port(), port);
    let mut bob = Peer::player(Pace::Fast, "Bob");
    bob.join(port);
    until(&mut [&mut ann, &mut bob], "Bob comes in", 900, |p| {
        in_lobby(p[1])
    });
}

#[test]
fn toys_end_up_in_the_same_place_everywhere() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    ann.ask(NetCommand::Start(rules(2, 20.0)));
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until_live(peers, 2);
    let tidy = peers[0].blocks();
    assert_eq!(tidy.len(), 16);
    for round in 0..900 {
        // Through the wall of blocks and back.
        let side = if round / 150 % 2 == 0 { 50.0 } else { -50.0 };
        head_for(peers[1], Vec3::new(-8.0, 0.0, side), 1.0);
        head_for(peers[2], Vec3::new(8.0, 0.0, -side), 1.0);
        run(peers, 1);
    }
    for _ in 0..420 {
        peers[1].drive(DriveInput::default());
        peers[2].drive(DriveInput::default());
        run(peers, 1);
    }
    let truth = peers[0].blocks();
    let moved = tidy
        .iter()
        .zip(&truth)
        .filter(|(a, b)| a.1.distance(b.1) > 2.0);
    let moved = moved.count();
    assert!(moved >= 3, "only {moved} blocks were hit: {truth:?}");
    for (name, peer) in ["Ann", "Bob"].into_iter().zip(&mut peers[1..]) {
        for ((id, theirs), (_, real)) in peer.blocks().into_iter().zip(&truth) {
            let off = theirs.distance(*real);
            assert!(off < 0.3, "{name} has {id:?} {off} units off");
        }
    }

    // One breaks, and comes back.
    let gone = |peer: &mut Peer| {
        peer.all::<PropHome>()
            .iter()
            .filter(|h| h.returns_in > 0.0)
            .count()
    };
    let id = truth[3].0;
    let home = tidy[3].1;
    let third = |h: &PropHome| h.position.distance(home) < 0.5;
    peers[0].set::<PropHome>(third, |h| h.returns_in = 9.0);
    until(peers, "the broken block is gone everywhere", 60, |p| {
        p.iter_mut().all(|peer| gone(peer) == 1)
    });
    peers[0].set::<PropHome>(third, |h| h.returns_in = 0.0);
    until(peers, "it is back everywhere", 60, |p| {
        p.iter_mut().all(|peer| gone(peer) == 0)
    });
    assert_eq!(truth[3].0, id);

    // Whoever comes later finds the same mess.
    let mut eve = Peer::player(Pace::Fast, "Eve");
    eve.join(server.port());
    until(
        &mut [&mut server, &mut ann, &mut bob, &mut eve],
        "Eve has the same room",
        900,
        |p| {
            p[3].blocks()
                .iter()
                .zip(&truth)
                .all(|(a, b)| a.1.distance(b.1) < 0.3)
        },
    );

    // An empty pad is empty for everybody.
    server.set::<Pickup>(|_| true, |pad| pad.cooldown = 7.0);
    until(
        &mut [&mut server, &mut ann, &mut bob, &mut eve],
        "everybody knows that the pad is empty",
        60,
        |p| {
            p.iter_mut()
                .all(|peer| peer.all::<Pickup>()[0].cooldown > 5.0)
        },
    );
}

#[test]
fn doors_that_stay_closed() {
    let mut server = Peer::server(
        Pace::Fast,
        ServerSettings {
            max_players: 1,
            ..default()
        },
    );
    let port = server.port();
    let mut ann = Peer::player(Pace::Fast, "Ann");
    ann.join(port);
    until(&mut [&mut server, &mut ann], "Ann in the lobby", 900, |p| {
        in_lobby(p[1])
    });
    let mut bob = Peer::player(Pace::Fast, "Bob");
    bob.join(port);
    until(
        &mut [&mut server, &mut ann, &mut bob],
        "Bob hears that it is full",
        900,
        |p| *p[2].status() == NetStatus::Failed("The server is full.".into()),
    );
    // Nobody lives there.
    drop(server);
    bob.join(port);
    until(
        &mut [&mut bob],
        "Bob gives up",
        60 * 10,
        |p| matches!(p[0].status(), NetStatus::Failed(why) if why.contains("No answer")),
    );
    // She was in, so her game knocks a few times more before it says so.
    until(
        &mut [&mut ann],
        "Ann sees that the server is gone",
        60 * 40,
        |p| matches!(p[0].status(), NetStatus::Failed(why) if why.contains("lost")),
    );
    bob.ask(NetCommand::Join {
        address: "not an address".into(),
    });
    assert!(matches!(bob.status(), NetStatus::Failed(_)));
}

#[test]
fn a_broken_line_is_mended() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    ann.ask(NetCommand::Start(rules(4, 20.0)));
    until_live(&mut [&mut server, &mut ann, &mut bob], 4);
    let slot = bob.slot().unwrap();
    let assists = |server: &mut Peer, more: u16| {
        let world = server.0.world_mut();
        let mut seats = world.query::<(&Combatant, &mut Score)>();
        let his = seats.iter_mut(world).find(|(seat, _)| seat.slot == slot);
        let (_, mut score) = his.expect("his seat");
        score.assists += more;
        score.assists
    };
    let before = assists(&mut server, 40);
    // Bob's computer sleeps for longer than anybody waits for it.
    run(&mut [&mut server, &mut ann], 60 * 12);
    let people = |peer: &mut Peer| peer.seats().iter().filter(|s| s.bot.is_none()).count();
    assert_eq!(people(&mut server), 1, "a bot drives for him");
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until(peers, "Bob's game knocks again", 60 * 15, |p| {
        matches!(p[2].status(), NetStatus::Connecting { .. })
    });
    until(peers, "Bob is back in the match", 60 * 15, |p| {
        matches!(p[2].status(), NetStatus::InMatch { .. })
    });
    until_live(peers, 4);
    assert_eq!(people(peers[0]), 2);
    assert_eq!(peers[2].slot(), Some(slot), "his own seat");
    assert!(assists(peers[0], 0) >= before, "with his own score");
}

#[test]
fn a_dragged_slider_does_not_look_like_a_flood() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    for seed in 0..400 {
        ann.ask(NetCommand::SetConfig(MatchConfig {
            seed,
            ..rules(4, 5.0)
        }));
        run(&mut [&mut server, &mut bob], 1);
    }
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until(peers, "everybody knows the last rules", 120, |p| {
        p[1..].iter().all(|peer| match peer.status() {
            NetStatus::Lobby { config, .. } => config.seed == 399,
            _ => false,
        })
    });
}

/// WebTransport has threads of its own, so this one runs in real time.
#[test]
fn the_web_door_leads_to_the_same_lobby() {
    let mut server = Peer::server(
        Pace::Real,
        ServerSettings {
            webtransport_port: Some(0),
            ..default()
        },
    );
    let (port, fingerprint) = server.0.world().resource::<Doors>().web.clone().unwrap();
    let mut ann = Peer::player(Pace::Real, "Ann");
    let mut bob = Peer::player(Pace::Real, "Bob");
    ann.join(server.port());
    // She has to be first, because the first one leads.
    let first = &mut [&mut server, &mut ann];
    until(first, "Ann in the lobby", 120 * 10, |p| in_lobby(p[1]));
    bob.ask(NetCommand::Join {
        address: format!("wt://127.0.0.1:{port}#{fingerprint}"),
    });
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until(peers, "both in the lobby", 120 * 10, |p| {
        p[1..].iter().all(|peer| match peer.status() {
            NetStatus::Lobby { players, .. } => players.len() == 2,
            _ => false,
        })
    });
    peers[1].ask(NetCommand::Start(rules(3, 5.0)));
    until_live(peers, 3);
    let slot = peers[2].slot().unwrap();
    let before = peers[0].car(slot).unwrap();
    let rounds = until(peers, "the server moves Bob's car", 120 * 10, |p| {
        head_for(p[2], Vec3::ZERO, 1.0);
        before.distance(p[0].car(slot).unwrap()) > 5.0
    });
    println!("Bob's car has moved after {rounds} rounds");
}
