//! Counts what goes over the wire, headers included, because that is what a player's line carries, and
//! says when it is too much for messages that can wait.

use bevy::prelude::*;
use lightyear::prelude::*;

/// Bytes of IP and UDP in front of every packet.
const HEADERS: usize = 28;
/// A player's line should not have to carry more than 256 kbit/s, in any second. That is this many
/// bytes a second, and so many more in one go, because packets leave in bursts.
const STEADY: f32 = 29_000.0;
const BURST: f32 = 2_500.0;

/// Totals of one connection since it was opened.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Traffic {
    pub received: u64,
    pub sent: u64,
    pub packets_received: u64,
    pub packets_sent: u64,
    /// Ticks in which the server did not have this driver's input yet and went on with the last one.
    pub guessed: u64,
    /// Bytes that went out faster than [`STEADY`] and have not been made up for yet.
    ahead: f32,
}

impl Traffic {
    /// Whether a message may go out that can just as well be left out, because the next one makes up
    /// for it. What must arrive and the places of the cars go first and never ask.
    pub fn has_room_for(&self, bytes: usize) -> bool {
        self.ahead + bytes as f32 <= BURST
    }

    fn pass_time(&mut self, seconds: f32) {
        self.ahead = (self.ahead - STEADY * seconds).max(0.0);
    }

    fn note_sent(&mut self, bytes: usize) {
        self.sent += bytes as u64;
        self.ahead += bytes as f32;
    }
}

/// A packet cannot be looked at inside its queue, so the queue is emptied and filled again.
fn count_received(mut links: Query<(&mut Link, &mut Traffic)>) {
    for (mut link, mut traffic) in &mut links {
        if link.recv.len() == 0 {
            continue;
        }
        let packets: Vec<_> = link.recv.drain().collect();
        traffic.packets_received += packets.len() as u64;
        for packet in packets {
            traffic.received += (packet.len() + HEADERS) as u64;
            link.recv.push_raw(packet);
        }
    }
}

fn count_sent(time: Res<Time<Real>>, mut links: Query<(&mut Link, &mut Traffic)>) {
    for (mut link, mut traffic) in &mut links {
        traffic.pass_time(time.delta_secs());
        if link.send.len() == 0 {
            continue;
        }
        let packets: Vec<_> = link.send.drain().collect();
        traffic.packets_sent += packets.len() as u64;
        for packet in packets {
            traffic.note_sent(packet.len() + HEADERS);
            link.send.push(packet);
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.register_required_components::<Link, Traffic>()
        .add_systems(
            PreUpdate,
            count_received
                .after(LinkSystems::Receive)
                .before(ConnectionSystems::Receive),
        )
        .add_systems(
            PostUpdate,
            count_sent
                .after(ConnectionSystems::Send)
                .before(LinkSystems::Send),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ten seconds with 30 packets each, and a message of 300 bytes that may go along with every one of
    /// them. Returns how many of those did, and the most bytes in one second.
    fn ten_seconds(packet: usize) -> (usize, usize) {
        let mut traffic = Traffic::default();
        let mut sent = Vec::new();
        let mut extras = 0;
        for _ in 0..300 {
            traffic.pass_time(1.0 / 30.0);
            let extra = traffic.has_room_for(300);
            extras += usize::from(extra);
            let bytes = packet + if extra { 300 } else { 0 };
            traffic.note_sent(bytes);
            sent.push(bytes);
        }
        let worst = sent.windows(30).map(|second| second.iter().sum::<usize>());
        (extras, worst.max().unwrap_or(0))
    }

    #[test]
    fn what_can_wait_makes_room_for_the_rest() {
        // 15 kB/s of cars and 9 of toys fit.
        assert_eq!(ten_seconds(500), (300, 24_000));
        // Of 24 and 9 only a part does, and the line never carries more than it should.
        let (extras, worst) = ten_seconds(800);
        assert!((150..200).contains(&extras), "{extras}");
        assert!(worst <= 32_000, "{worst}");
        // The cars alone are too much already.
        let (extras, worst) = ten_seconds(1_100);
        assert!(extras < 10, "{extras}");
        assert!(worst < 36_000, "{worst}");
    }
}
