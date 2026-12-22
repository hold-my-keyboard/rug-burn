//! The loose parts of the world on the wire: props that moved and pickup pads that changed.
//!
//! Props are not entities on the network. Every copy of the game builds the same room with the
//! same [`PropId`]s, and the server only says where the ones that moved are now.

use crate::wire::*;
use bevy::prelude::*;
use core_sim::prelude::PropId;

/// Pickup cooldowns are sent in steps of half a second.
const COOLDOWN_STEP: f32 = 0.5;
/// More props or pads than this in one message are not believed.
const MAX_ITEMS: u32 = 1024;
/// Most props in one message, so that it fits into one packet.
pub const MAX_PROPS: usize = 64;

/// Where a prop is. The rotation is a whole quaternion: marbles and pencils spin every way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PropPose {
    pub position: Vec3,
    pub rotation: Quat,
    pub velocity: Vec3,
}

/// What the server has to say about a prop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PropNews {
    Moving(PropPose),
    /// Lies still at this place.
    Resting(PropPose),
    /// Broken or lost; it comes back later.
    Gone,
}

/// How long until a pad has its pickup again; 0 means it is there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PadState {
    pub pad: u16,
    pub cooldown: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delta {
    /// The tick of the server that this was true at.
    pub tick: u32,
    pub props: Vec<(PropId, PropNews)>,
    pub pads: Vec<PadState>,
}

const MOVING: u32 = 0;
const RESTING: u32 = 1;
const GONE: u32 = 2;

/// Props are written in id order, each id as the distance from the one before with the kind of news
/// in the two lowest bits. A moving prop takes 14 bytes.
pub fn encode(delta: &Delta) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + delta.props.len() * 15 + delta.pads.len() * 3);
    let mut p = Put(&mut out);
    p.u32(delta.tick);
    let mut props = delta.props.clone();
    props.sort_by_key(|(id, _)| *id);
    p.varint(props.len() as u32);
    let mut last = 0u32;
    for (id, news) in &props {
        let id = u32::from(id.0);
        let head = (id - last) << 2;
        last = id;
        match news {
            PropNews::Moving(pose) => {
                p.varint(head | MOVING)
                    .position3(pose.position)
                    .rotation(pose.rotation)
                    .velocity(pose.velocity);
            }
            PropNews::Resting(pose) => {
                p.varint(head | RESTING)
                    .position3(pose.position)
                    .rotation(pose.rotation);
            }
            PropNews::Gone => {
                p.varint(head | GONE);
            }
        }
    }
    p.varint(delta.pads.len() as u32);
    for pad in &delta.pads {
        p.varint(u32::from(pad.pad))
            .u8(pack_seconds(pad.cooldown, COOLDOWN_STEP));
    }
    out
}

pub fn decode(bytes: &[u8]) -> Result<Delta, WireError> {
    let mut t = Take(bytes);
    let tick = t.u32()?;
    let count = t.varint()?;
    if count > MAX_ITEMS {
        return Err(WireError);
    }
    let mut props = Vec::new();
    let mut id = 0u32;
    for _ in 0..count {
        let head = t.varint()?;
        id = id.checked_add(head >> 2).ok_or(WireError)?;
        let news = match head & 3 {
            MOVING => PropNews::Moving(PropPose {
                position: t.position3()?,
                rotation: t.rotation()?,
                velocity: t.velocity()?,
            }),
            RESTING => PropNews::Resting(PropPose {
                position: t.position3()?,
                rotation: t.rotation()?,
                velocity: Vec3::ZERO,
            }),
            GONE => PropNews::Gone,
            _ => return Err(WireError),
        };
        props.push((PropId(u16::try_from(id).map_err(|_| WireError)?), news));
    }
    let count = t.varint()?;
    if count > MAX_ITEMS {
        return Err(WireError);
    }
    let mut pads = Vec::new();
    for _ in 0..count {
        pads.push(PadState {
            pad: u16::try_from(t.varint()?).map_err(|_| WireError)?,
            cooldown: unpack_seconds(t.u8()?, COOLDOWN_STEP),
        });
    }
    Ok(Delta { tick, props, pads })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delta_round_trips() {
        let moving = PropPose {
            position: Vec3::new(10.0, 2.0, -5.0),
            rotation: Quat::from_rotation_x(1.0),
            velocity: Vec3::new(3.0, 0.0, -20.0),
        };
        let resting = PropPose {
            position: Vec3::new(-100.5, 1.0, 30.0),
            ..default()
        };
        let delta = Delta {
            tick: 12345,
            props: vec![
                (PropId(40), PropNews::Moving(moving)),
                (PropId(7), PropNews::Resting(resting)),
                (PropId(300), PropNews::Gone),
            ],
            pads: vec![PadState {
                pad: 3,
                cooldown: 21.5,
            }],
        };
        let bytes = encode(&delta);
        assert!(bytes.len() <= 5 + 15 + 12 + 3 + 3, "{} bytes", bytes.len());
        let back = decode(&bytes).unwrap();
        assert_eq!(back.tick, 12345);
        let ids: Vec<u16> = back.props.iter().map(|(id, _)| id.0).collect();
        assert_eq!(ids, [7, 40, 300], "sorted by id");
        let PropNews::Moving(pose) = back.props[1].1 else {
            panic!("{:?}", back.props[1]);
        };
        assert!(pose.position.distance(moving.position) < 0.02);
        assert!(pose.rotation.angle_between(moving.rotation) < 0.004);
        assert!(pose.velocity.distance(moving.velocity) < 1.0);
        assert_eq!(back.props[2].1, PropNews::Gone);
        assert_eq!(back.pads[0].pad, 3);
        assert!((back.pads[0].cooldown - 21.5).abs() < 0.3);
    }

    #[test]
    fn nonsense_is_an_error() {
        let good = encode(&Delta::default());
        for cut in 0..good.len() {
            assert!(decode(&good[..cut]).is_err());
        }
        let mut huge = vec![0u8; 4];
        Put(&mut huge).varint(1_000_000);
        assert!(decode(&huge).is_err());
        let mut big_id = vec![0u8; 4];
        Put(&mut big_id)
            .varint(1)
            .varint((70_000 << 2) | GONE)
            .u8(0);
        assert!(decode(&big_id).is_err());
        let mut strange = vec![0u8; 4];
        Put(&mut strange).varint(1).varint(3).u8(0);
        assert!(decode(&strange).is_err());
    }
}
