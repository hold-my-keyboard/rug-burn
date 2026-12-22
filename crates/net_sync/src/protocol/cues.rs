//! [`FxCue`]s on the wire.
//!
//! The cues that fly most often (shots with their tracers, impacts and hits) get a hand-made format
//! of about a dozen bytes. Every other cue is sent as `postcard`, tagged so that a new variant added
//! to [`FxCue`] later works without anybody touching this file.

use crate::wire::*;
use bevy::prelude::*;
use core_sim::prelude::*;

const FIRED: u8 = 1;
const TRACER: u8 = 2;
const IMPACT: u8 = 3;
const RAM: u8 = 4;
const HIT: u8 = 5;
/// Any other cue: a length and then `postcard`.
const OTHER: u8 = 255;

const NO_SLOT: u8 = 255;
/// Contact impulses are sent in steps of 8 and cut off at the top.
const STRENGTH_STEP: f32 = 8.0;
/// Damage is sent in tenths of a hit point.
const DAMAGE_STEP: f32 = 0.1;

/// A cue that must not get lost, as opposed to one that is worthless a moment later.
pub fn is_important(cue: &FxCue) -> bool {
    !matches!(
        cue,
        FxCue::Fired { .. }
            | FxCue::Tracer { .. }
            | FxCue::Impact { .. }
            | FxCue::Ram { .. }
            | FxCue::Landed { .. }
            | FxCue::Boosted { .. }
            | FxCue::MineBeep { .. }
            | FxCue::Hit { killed: false, .. }
    )
}

fn put_small<T: serde::Serialize>(p: &mut Put, value: &T) {
    // Small enums come to one or two bytes.
    if let Ok(bytes) = postcard::to_stdvec(value) {
        p.0.extend_from_slice(&bytes);
    }
}

fn take_small<T: serde::de::DeserializeOwned>(t: &mut Take) -> Result<T, WireError> {
    let (value, rest) = postcard::take_from_bytes::<T>(t.0).map_err(|_| WireError)?;
    t.0 = rest;
    Ok(value)
}

/// Writes one cue.
pub fn encode_cue(cue: &FxCue, out: &mut Vec<u8>) {
    let mut p = Put(out);
    match cue {
        FxCue::Fired {
            slot,
            weapon,
            muzzle,
            direction,
        } => {
            p.u8(FIRED).u8(slot.0);
            put_small(&mut p, weapon);
            p.position3(*muzzle).direction(*direction);
        }
        FxCue::Tracer { weapon, from, to } => {
            p.u8(TRACER);
            put_small(&mut p, weapon);
            p.position3(*from).position3(*to);
        }
        FxCue::Impact {
            weapon,
            point,
            normal,
            material,
        } => {
            p.u8(IMPACT);
            put_small(&mut p, weapon);
            put_small(&mut p, material);
            p.position3(*point).direction(*normal);
        }
        FxCue::Ram {
            a,
            b,
            point,
            normal,
            strength,
        } => {
            p.u8(RAM).u8(a.0).u8(b.map_or(NO_SLOT, |s| s.0));
            p.position3(*point)
                .direction(*normal)
                .u16(pack_scaled(*strength / STRENGTH_STEP, 1.0).max(0) as u16);
        }
        FxCue::Hit {
            victim,
            by,
            source,
            amount,
            point,
            part,
            killed,
        } => {
            p.u8(HIT)
                .u8(victim.0)
                .u8(by.map_or(NO_SLOT, |s| s.0))
                .u8(u8::from(*killed));
            put_small(&mut p, source);
            put_small(&mut p, part);
            p.position3(*point)
                .u16(pack_scaled(*amount, DAMAGE_STEP).max(0) as u16);
        }
        other => {
            let bytes = postcard::to_stdvec(other).unwrap_or_default();
            p.u8(OTHER).varint(bytes.len() as u32);
            p.0.extend_from_slice(&bytes);
        }
    }
}

/// Reads one cue back.
pub fn decode_cue(t: &mut Take) -> Result<FxCue, WireError> {
    Ok(match t.u8()? {
        FIRED => FxCue::Fired {
            slot: SlotId(t.u8()?),
            weapon: take_small(t)?,
            muzzle: t.position3()?,
            direction: t.direction()?,
        },
        TRACER => FxCue::Tracer {
            weapon: take_small(t)?,
            from: t.position3()?,
            to: t.position3()?,
        },
        IMPACT => FxCue::Impact {
            weapon: take_small(t)?,
            material: take_small(t)?,
            point: t.position3()?,
            normal: t.direction()?,
        },
        RAM => FxCue::Ram {
            a: SlotId(t.u8()?),
            b: match t.u8()? {
                NO_SLOT => None,
                slot => Some(SlotId(slot)),
            },
            point: t.position3()?,
            normal: t.direction()?,
            strength: f32::from(t.u16()?) * STRENGTH_STEP,
        },
        HIT => {
            let victim = SlotId(t.u8()?);
            let by = match t.u8()? {
                NO_SLOT => None,
                slot => Some(SlotId(slot)),
            };
            let killed = t.u8()? != 0;
            FxCue::Hit {
                victim,
                by,
                killed,
                source: take_small(t)?,
                part: take_small(t)?,
                point: t.position3()?,
                amount: f32::from(t.u16()?) * DAMAGE_STEP,
            }
        }
        OTHER => {
            let len = t.varint()? as usize;
            if len > t.left() {
                return Err(WireError);
            }
            let (bytes, rest) = t.0.split_at(len);
            t.0 = rest;
            postcard::from_bytes(bytes).map_err(|_| WireError)?
        }
        _ => return Err(WireError),
    })
}

/// Most cues one message carries. More become another message.
pub const MAX_CUES_PER_BATCH: usize = 48;

/// Writes a list of cues as message bodies.
pub fn encode_batches<'a>(cues: &'a [&'a FxCue]) -> impl Iterator<Item = Vec<u8>> + 'a {
    cues.chunks(MAX_CUES_PER_BATCH).map(|chunk| {
        let mut out = Vec::with_capacity(chunk.len() * 14 + 1);
        Put(&mut out).varint(chunk.len() as u32);
        for cue in chunk {
            encode_cue(cue, &mut out);
        }
        out
    })
}

/// Reads a message body. A damaged batch gives the cues that were readable before the damage.
pub fn decode_batch(bytes: &[u8]) -> Vec<FxCue> {
    let mut t = Take(bytes);
    let Ok(count) = t.varint() else {
        return Vec::new();
    };
    let mut cues = Vec::new();
    for _ in 0..count.min(MAX_CUES_PER_BATCH as u32) {
        match decode_cue(&mut t) {
            Ok(cue) => cues.push(cue),
            Err(_) => break,
        }
    }
    cues
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<FxCue> {
        let gun = DamageSource::Primary(PrimaryWeapon::NailGatling);
        vec![
            FxCue::Fired {
                slot: SlotId(3),
                weapon: gun,
                muzzle: Vec3::new(10.0, 3.0, -20.0),
                direction: Vec3::new(0.3, 0.1, -0.9).normalize(),
            },
            FxCue::Tracer {
                weapon: gun,
                from: Vec3::new(10.0, 3.0, -20.0),
                to: Vec3::new(30.0, 2.0, -60.0),
            },
            FxCue::Impact {
                weapon: DamageSource::Secondary(SecondaryWeapon::CapMines),
                point: Vec3::new(30.0, 2.0, -60.0),
                normal: Vec3::Y,
                material: HitMaterial::Vehicle,
            },
            FxCue::Ram {
                a: SlotId(1),
                b: None,
                point: Vec3::new(1.0, 1.0, 1.0),
                normal: Vec3::X,
                strength: 1234.0,
            },
            FxCue::Wrecked {
                slot: SlotId(2),
                by: Some(SlotId(5)),
                source: DamageSource::Ram,
                point: Vec3::new(5.0, 6.0, 7.0),
            },
            FxCue::Announce(Announcement::Countdown(2)),
            FxCue::Hit {
                victim: SlotId(2),
                by: None,
                source: gun,
                amount: 12.34,
                point: Vec3::new(5.0, 6.0, 7.0),
                part: PartId::Hood,
                killed: false,
            },
        ]
    }

    fn encode_batch(cues: &[FxCue]) -> Vec<u8> {
        encode_batches(&cues.iter().collect::<Vec<_>>())
            .next()
            .unwrap()
    }

    #[test]
    fn cues_round_trip() {
        let cues = sample();
        let back = decode_batch(&encode_batch(&cues));
        assert_eq!(back.len(), cues.len());
        match (&cues[0], &back[0]) {
            (
                FxCue::Fired {
                    muzzle: a,
                    direction: da,
                    ..
                },
                FxCue::Fired {
                    muzzle: b,
                    direction: db,
                    ..
                },
            ) => {
                assert!(a.distance(*b) < 0.05 && da.angle_between(*db) < 0.04);
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(
            back[4],
            FxCue::Wrecked {
                by: Some(SlotId(5)),
                ..
            }
        ));
        assert_eq!(back[5], FxCue::Announce(Announcement::Countdown(2)));
        match back[6] {
            FxCue::Hit {
                by: None,
                amount,
                part: PartId::Hood,
                killed: false,
                ..
            } => assert!((amount - 12.34).abs() < 0.06),
            other => panic!("{other:?}"),
        }
        match back[3] {
            FxCue::Ram {
                b: None, strength, ..
            } => assert!((strength - 1232.0).abs() <= 8.0),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_shot_is_small() {
        let mut out = Vec::new();
        for cue in &sample()[..3] {
            encode_cue(cue, &mut out);
        }
        assert!(
            out.len() <= 48,
            "{} bytes for fired, tracer and impact",
            out.len()
        );
    }

    #[test]
    fn damaged_batches_do_not_panic() {
        let bytes = encode_batch(&sample());
        for cut in 0..bytes.len() {
            let _ = decode_batch(&bytes[..cut]);
        }
        let mut noise = bytes.clone();
        for (i, b) in noise.iter_mut().enumerate() {
            *b = b.wrapping_mul(31).wrapping_add(i as u8);
        }
        let _ = decode_batch(&noise);
        assert!(decode_batch(&[]).is_empty());
        assert!(decode_batch(&[200, 1]).len() <= MAX_CUES_PER_BATCH);
    }

    #[test]
    fn a_flood_of_cues_is_split() {
        let many = vec![sample()[0]; MAX_CUES_PER_BATCH + 5];
        let refs: Vec<&FxCue> = many.iter().collect();
        let counts: Vec<usize> = encode_batches(&refs)
            .map(|bytes| decode_batch(&bytes).len())
            .collect();
        assert_eq!(counts, [MAX_CUES_PER_BATCH, 5]);
        assert_eq!(encode_batches(&[]).count(), 0);
    }

    #[test]
    fn important_cues_are_the_ones_that_change_the_story() {
        let cues = sample();
        assert!(!is_important(&cues[0]) && !is_important(&cues[1]) && !is_important(&cues[3]));
        assert!(is_important(&cues[4]) && is_important(&cues[5]));
    }
}
