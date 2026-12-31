//! Visitors who do not play by the rules.

use crate::common;

use bevy::prelude::*;
use common::*;
use core_sim::prelude::*;
use lightyear::connection::client_of::ClientOf;
use lightyear::prelude::client::Connected;
use lightyear::prelude::*;
use net_sync::protocol::messages::*;
use net_sync::server::ServerSettings;
use net_sync::{NetCommand, NetStatus};
use std::net::UdpSocket;

/// SplitMix64: the same nonsense every time.
struct Noise(u64);

impl Noise {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    fn bytes(&mut self, longest: usize) -> Vec<u8> {
        let length = 1 + self.below(longest);
        (0..length).map(|_| self.next() as u8).collect()
    }
}

fn why(peer: &Peer) -> Option<&str> {
    match peer.status() {
        NetStatus::Failed(why) => Some(why),
        _ => None,
    }
}

#[test]
fn another_version_is_told_so() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let mut old = Peer::player(Pace::Fast, "Old");
    old.0.add_systems(
        Update,
        |mut links: Query<&mut MessageSender<Version>, Added<Connected>>| {
            for mut link in &mut links {
                link.send::<LobbyChannel>(Version(PROTOCOL_VERSION + 7));
            }
        },
    );
    old.join(server.port());
    until(&mut [&mut server, &mut old], "a refusal", 900, |p| {
        why(p[1]).is_some()
    });
    assert!(
        why(&old).unwrap().contains("Update the game"),
        "{:?}",
        old.status()
    );
}

#[test]
fn a_flood_of_messages_is_cut_off() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    // The game itself collects its wishes, so he has to go around it.
    let world = bob.0.world_mut();
    let mut links = world.query_filtered::<&mut MessageSender<LobbyCommand>, With<Connected>>();
    for mut link in links.iter_mut(world) {
        for _ in 0..300 {
            link.send::<LobbyChannel>(LobbyCommand::SetReady(true));
        }
    }
    let peers = &mut [&mut server, &mut ann, &mut bob];
    until(peers, "Bob is shown the door", 600, |p| why(p[2]).is_some());
    until(peers, "Ann is alone", 600, |p| match p[1].status() {
        NetStatus::Lobby { players, .. } => players.len() == 1,
        _ => false,
    });
}

#[test]
fn noise_from_unknown_addresses_does_nothing() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let mut noise = Noise(1);
    // Many sockets, because every address could cost the server something.
    let sockets: Vec<UdpSocket> = (0..60)
        .map(|_| UdpSocket::bind("127.0.0.1:0").unwrap())
        .collect();
    for _ in 0..200 {
        for _ in 0..20 {
            let mut bytes = noise.bytes(1400);
            // The first byte of a packet tells netcode what kind it is.
            bytes[0] = noise.below(256) as u8 & if noise.below(2) == 0 { 0x07 } else { 0xff };
            let socket = &sockets[noise.below(sockets.len())];
            socket
                .send_to(&bytes, ("127.0.0.1", server.port()))
                .unwrap();
        }
        run(&mut [&mut server], 1);
    }
    run(&mut [&mut server], 60 * 20);
    let world = server.0.world_mut();
    let left = world
        .query_filtered::<(), With<ClientOf>>()
        .iter(world)
        .count();
    assert!(left <= 4, "{left} connections of nobody stay behind");
    two_in_the_lobby(&mut server, Pace::Fast);
}

/// Damages what this client sends, and adds packets of its own invention. All of it is encrypted
/// afterwards like any honest packet.
#[derive(Resource)]
struct Vandal(Noise);

fn vandalise(mut vandal: ResMut<Vandal>, mut links: Query<&mut Link, With<Connected>>) {
    let noise = &mut vandal.0;
    for mut link in &mut links {
        let honest: Vec<_> = link.send.drain().collect();
        for packet in honest {
            let mut bytes = packet.to_vec();
            for _ in 0..noise.below(6) {
                let at = noise.below(bytes.len());
                bytes[at] = noise.next() as u8;
            }
            if noise.below(8) == 0 {
                bytes.truncate(1 + noise.below(bytes.len()));
            }
            link.send.push(bytes.into());
        }
        for _ in 0..2 {
            let invention = noise.bytes(300);
            link.send.push(invention.into());
        }
    }
}

#[test]
fn damaged_packets_hurt_nobody_else() {
    let mut server = Peer::server(Pace::Fast, ServerSettings::default());
    let (mut ann, mut bob) = two_in_the_lobby(&mut server, Pace::Fast);
    ann.ask(NetCommand::Start(MatchConfig {
        combatants: 4,
        minutes: 10.0,
        score_limit: 0,
        ..default()
    }));
    until_live(&mut [&mut server, &mut ann, &mut bob], 4);
    bob.0.insert_resource(Vandal(Noise(2))).add_systems(
        PostUpdate,
        vandalise
            .after(lightyear::transport::plugin::TransportSystems::Send)
            .before(ConnectionSystems::Send),
    );
    let slot = ann.slot().unwrap();
    let mut longest_way: f32 = 0.0;
    for round in 0..1500 {
        let before = server.car(slot);
        head_for(
            &mut ann,
            Vec3::new(0.0, 0.0, if round / 200 % 2 == 0 { 50.0 } else { -50.0 }),
            1.0,
        );
        head_for(&mut bob, Vec3::ZERO, 1.0);
        run(&mut [&mut server, &mut ann, &mut bob], 1);
        // There is no car while she waits for a new one.
        if let (Some(before), Some(after)) = (before, server.car(slot)) {
            longest_way = longest_way.max(before.distance(after));
        }
        assert_eq!(server.seats().len(), 4);
    }
    assert!(longest_way > 0.2, "Ann can still drive");
    assert!(
        matches!(ann.status(), NetStatus::InMatch { .. }),
        "{:?}",
        ann.status()
    );
    for (_, position) in server.cars() {
        assert!(position.is_finite());
    }
}
