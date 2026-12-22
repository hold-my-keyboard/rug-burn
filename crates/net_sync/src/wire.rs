//! Compact byte encodings for what is sent many times a second.
//!
//! Positions, speeds and angles are rounded to a fixed grid and written as whole bytes, so a car
//! costs a few dozen bytes per update instead of a few hundred. Every reader checks its length and
//! returns an error instead of panicking: bytes from the other side are never trusted.

use bevy::prelude::*;

/// Smallest step of a world position, in units. A car two lengths from the camera moves by less
/// than a pixel when its position is rounded to this.
pub const POSITION_STEP: f32 = 1.0 / 64.0;
/// Positions outside `-POSITION_RANGE..POSITION_RANGE` are clamped. The room is 480 units wide.
pub const POSITION_RANGE: f32 = 512.0;
/// Speeds are sent in steps of 1/16 unit per second.
pub const VELOCITY_STEP: f32 = 1.0 / 16.0;
/// Spin is sent in steps of 1/256 radian per second.
pub const SPIN_STEP: f32 = 1.0 / 256.0;

/// What a reader says when the bytes end early or make no sense.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireError;

impl std::fmt::Display for WireError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("malformed network bytes")
    }
}

impl std::error::Error for WireError {}

/// Appends fixed-size values to a byte vector.
pub struct Put<'a>(pub &'a mut Vec<u8>);

impl Put<'_> {
    pub fn u8(&mut self, v: u8) -> &mut Self {
        self.0.push(v);
        self
    }

    pub fn u16(&mut self, v: u16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn i16(&mut self, v: i16) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    pub fn f32(&mut self, v: f32) -> &mut Self {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }

    /// A number that is usually small, in one to three bytes.
    pub fn varint(&mut self, mut v: u32) -> &mut Self {
        while v >= 0x80 {
            self.0.push((v & 0x7f) as u8 | 0x80);
            v >>= 7;
        }
        self.0.push(v as u8);
        self
    }

    /// A world coordinate in 16 bits.
    pub fn position(&mut self, v: f32) -> &mut Self {
        self.u16(pack_position(v))
    }

    pub fn position3(&mut self, v: Vec3) -> &mut Self {
        self.position(v.x).position(v.y).position(v.z)
    }

    /// A fraction between 0 and 1 in 8 bits.
    pub fn unit(&mut self, v: f32) -> &mut Self {
        self.u8(pack_unit(v))
    }

    /// A number between -1 and 1 in 8 bits.
    pub fn signed_unit(&mut self, v: f32) -> &mut Self {
        self.u8(pack_signed_unit(v) as u8)
    }

    pub fn direction(&mut self, v: Vec3) -> &mut Self {
        let [a, b] = pack_direction(v);
        self.u8(a).u8(b)
    }

    /// Any velocity in three bytes: where to, and how fast.
    pub fn velocity(&mut self, v: Vec3) -> &mut Self {
        self.direction(v).u8(pack_speed(v.length()))
    }

    pub fn rotation(&mut self, q: Quat) -> &mut Self {
        self.0.extend_from_slice(&pack_rotation(q));
        self
    }

    /// A vector rounded to a grid, two bytes per axis.
    pub fn scaled3(&mut self, v: Vec3, step: f32) -> &mut Self {
        self.i16(pack_scaled(v.x, step))
            .i16(pack_scaled(v.y, step))
            .i16(pack_scaled(v.z, step))
    }
}

/// Reads fixed-size values from a byte slice, failing instead of panicking.
pub struct Take<'a>(pub &'a [u8]);

impl Take<'_> {
    pub fn left(&self) -> usize {
        self.0.len()
    }

    fn bytes<const N: usize>(&mut self) -> Result<[u8; N], WireError> {
        let (head, tail) = self.0.split_first_chunk::<N>().ok_or(WireError)?;
        let head = *head;
        self.0 = tail;
        Ok(head)
    }

    pub fn u8(&mut self) -> Result<u8, WireError> {
        Ok(self.bytes::<1>()?[0])
    }

    pub fn u16(&mut self) -> Result<u16, WireError> {
        Ok(u16::from_le_bytes(self.bytes()?))
    }

    pub fn i16(&mut self) -> Result<i16, WireError> {
        Ok(i16::from_le_bytes(self.bytes()?))
    }

    pub fn u32(&mut self) -> Result<u32, WireError> {
        Ok(u32::from_le_bytes(self.bytes()?))
    }

    pub fn f32(&mut self) -> Result<f32, WireError> {
        let v = f32::from_le_bytes(self.bytes()?);
        v.is_finite().then_some(v).ok_or(WireError)
    }

    pub fn varint(&mut self) -> Result<u32, WireError> {
        let mut value = 0u32;
        for shift in (0..35).step_by(7) {
            let byte = self.u8()?;
            value |= u32::from(byte & 0x7f) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(WireError)
    }

    pub fn position(&mut self) -> Result<f32, WireError> {
        Ok(unpack_position(self.u16()?))
    }

    pub fn position3(&mut self) -> Result<Vec3, WireError> {
        Ok(Vec3::new(
            self.position()?,
            self.position()?,
            self.position()?,
        ))
    }

    pub fn unit(&mut self) -> Result<f32, WireError> {
        Ok(unpack_unit(self.u8()?))
    }

    pub fn signed_unit(&mut self) -> Result<f32, WireError> {
        Ok(unpack_signed_unit(self.u8()? as i8))
    }

    pub fn direction(&mut self) -> Result<Vec3, WireError> {
        Ok(unpack_direction([self.u8()?, self.u8()?]))
    }

    pub fn velocity(&mut self) -> Result<Vec3, WireError> {
        let direction = self.direction()?;
        Ok(direction * unpack_speed(self.u8()?))
    }

    pub fn rotation(&mut self) -> Result<Quat, WireError> {
        Ok(unpack_rotation(self.bytes()?))
    }

    pub fn rotation_fine(&mut self) -> Result<Quat, WireError> {
        Ok(unpack_rotation_fine(self.bytes()?))
    }

    pub fn scaled3(&mut self, step: f32) -> Result<Vec3, WireError> {
        Ok(Vec3::new(
            unpack_scaled(self.i16()?, step),
            unpack_scaled(self.i16()?, step),
            unpack_scaled(self.i16()?, step),
        ))
    }
}

pub fn pack_position(v: f32) -> u16 {
    let v = if v.is_finite() { v } else { 0.0 };
    ((v.clamp(-POSITION_RANGE, POSITION_RANGE - POSITION_STEP) + POSITION_RANGE) / POSITION_STEP)
        .round() as u16
}

pub fn unpack_position(v: u16) -> f32 {
    f32::from(v) * POSITION_STEP - POSITION_RANGE
}

pub fn pack_unit(v: f32) -> u8 {
    (if v.is_finite() { v } else { 0.0 }.clamp(0.0, 1.0) * 255.0).round() as u8
}

pub fn unpack_unit(v: u8) -> f32 {
    f32::from(v) / 255.0
}

pub fn pack_signed_unit(v: f32) -> i8 {
    (if v.is_finite() { v } else { 0.0 }.clamp(-1.0, 1.0) * 127.0).round() as i8
}

pub fn unpack_signed_unit(v: i8) -> f32 {
    f32::from(v.max(-127)) / 127.0
}

/// Rounds to a grid and clamps into the range of an `i16`.
pub fn pack_scaled(v: f32, step: f32) -> i16 {
    let v = if v.is_finite() { v } else { 0.0 };
    (v / step).round().clamp(-32767.0, 32767.0) as i16
}

pub fn unpack_scaled(v: i16, step: f32) -> f32 {
    f32::from(v.max(-32767)) * step
}

/// A time in seconds as one byte, in steps of `step`. Values past the end are clamped.
pub fn pack_seconds(v: f32, step: f32) -> u8 {
    (if v.is_finite() { v } else { 0.0 }.max(0.0) / step)
        .round()
        .min(255.0) as u8
}

pub fn unpack_seconds(v: u8, step: f32) -> f32 {
    f32::from(v) * step
}

/// An angle in radians as 16 bits, wrapped into one turn.
pub fn pack_angle(v: f32) -> u16 {
    let turns = if v.is_finite() { v } else { 0.0 } / std::f32::consts::TAU;
    (turns.rem_euclid(1.0) * 65536.0).round() as u32 as u16
}

pub fn unpack_angle(v: u16) -> f32 {
    let a = f32::from(v) / 65536.0 * std::f32::consts::TAU;
    if a > std::f32::consts::PI {
        a - std::f32::consts::TAU
    } else {
        a
    }
}

/// A unit vector in two bytes (octahedral mapping), good to about half a degree.
pub fn pack_direction(v: Vec3) -> [u8; 2] {
    let v = if v.is_finite() { v } else { Vec3::NEG_Z };
    let v = v / (v.x.abs() + v.y.abs() + v.z.abs()).max(1e-9);
    let mut p = Vec2::new(v.x, v.y);
    if v.z < 0.0 {
        p = Vec2::new(
            (1.0 - v.y.abs()) * v.x.signum_or_one(),
            (1.0 - v.x.abs()) * v.y.signum_or_one(),
        );
    }
    [pack_signed_unit(p.x) as u8, pack_signed_unit(p.y) as u8]
}

pub fn unpack_direction(b: [u8; 2]) -> Vec3 {
    let (x, y) = (
        unpack_signed_unit(b[0] as i8),
        unpack_signed_unit(b[1] as i8),
    );
    let z = 1.0 - x.abs() - y.abs();
    let (x, y) = if z < 0.0 {
        (
            (1.0 - y.abs()) * x.signum_or_one(),
            (1.0 - x.abs()) * y.signum_or_one(),
        )
    } else {
        (x, y)
    };
    Vec3::new(x, y, z).normalize_or(Vec3::NEG_Z)
}

trait SignumOrOne {
    fn signum_or_one(self) -> f32;
}

impl SignumOrOne for f32 {
    fn signum_or_one(self) -> f32 {
        if self < 0.0 { -1.0 } else { 1.0 }
    }
}

/// The three smallest parts of a quaternion at `BITS` bits each, and which part was left out in the
/// lowest two bits.
fn pack_rotation_bits<const BITS: u32>(q: Quat) -> u64 {
    let q = if q.is_finite() && q.length_squared() > 1e-6 {
        q.normalize()
    } else {
        Quat::IDENTITY
    };
    // An even number of steps, so that "not turned at all" is one of them.
    let most = ((1u32 << BITS) - 2) as f32;
    let parts = q.to_array();
    let mut largest = 0;
    for i in 1..4 {
        if parts[i].abs() > parts[largest].abs() {
            largest = i;
        }
    }
    // q and -q are the same rotation: keep the biggest part positive.
    let sign = if parts[largest] < 0.0 { -1.0 } else { 1.0 };
    let mut bits = largest as u64;
    let mut shift = 2;
    for (i, part) in parts.iter().enumerate() {
        if i == largest {
            continue;
        }
        // The other three are at most 1/sqrt(2) in size.
        let scaled = (part * sign / std::f32::consts::FRAC_1_SQRT_2).clamp(-1.0, 1.0);
        let packed = ((scaled * 0.5 + 0.5) * most).round() as u64;
        bits |= packed << shift;
        shift += BITS;
    }
    bits
}

fn unpack_rotation_bits<const BITS: u32>(bits: u64) -> Quat {
    let mask = (1u64 << BITS) - 1;
    let most = (mask - 1) as f32;
    let largest = (bits & 3) as usize;
    let mut parts = [0.0f32; 4];
    let mut shift = 2;
    let mut sum = 0.0;
    for (i, part) in parts.iter_mut().enumerate() {
        if i == largest {
            continue;
        }
        let packed = ((bits >> shift) & mask) as f32;
        shift += BITS;
        *part = ((packed / most).min(1.0) * 2.0 - 1.0) * std::f32::consts::FRAC_1_SQRT_2;
        sum += *part * *part;
    }
    parts[largest] = (1.0 - sum).max(0.0).sqrt();
    Quat::from_array(parts).normalize()
}

/// A rotation in four bytes, good to a fifth of a degree. For loose props.
pub fn pack_rotation(q: Quat) -> [u8; 4] {
    (pack_rotation_bits::<10>(q) as u32).to_le_bytes()
}

pub fn unpack_rotation(b: [u8; 4]) -> Quat {
    unpack_rotation_bits::<10>(u64::from(u32::from_le_bytes(b)))
}

/// A rotation in five bytes, good to a twentieth of a degree. For cars, whose noses are far enough
/// from their middles to show the difference.
pub fn pack_rotation_fine(q: Quat) -> [u8; 5] {
    let b = pack_rotation_bits::<12>(q).to_le_bytes();
    [b[0], b[1], b[2], b[3], b[4]]
}

pub fn unpack_rotation_fine(b: [u8; 5]) -> Quat {
    unpack_rotation_bits::<12>(u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], 0, 0, 0]))
}

/// A speed in one byte: fine steps when slow, coarse ones when fast, up to 400 units per second.
pub fn pack_speed(v: f32) -> u8 {
    let v = if v.is_finite() { v.max(0.0) } else { 0.0 };
    ((v / FASTEST).sqrt() * 255.0).round().min(255.0) as u8
}

pub fn unpack_speed(v: u8) -> f32 {
    let share = f32::from(v) / 255.0;
    share * share * FASTEST
}

const FASTEST: f32 = 400.0;

#[cfg(test)]
mod tests {
    use super::*;

    /// The angle between two nearly equal rotations. `angle_between` goes through an arc cosine,
    /// which has no precision left down here.
    fn turn(a: Quat, b: Quat) -> f32 {
        let d = a.inverse() * b;
        2.0 * d.xyz().length()
    }

    #[test]
    fn speeds_are_fine_when_slow() {
        for v in [0.0, 0.5, 3.0, 40.0, 180.0] {
            let back = unpack_speed(pack_speed(v));
            assert!((back - v).abs() <= 0.03 + v * 0.03, "{v} -> {back}");
        }
        assert_eq!(pack_speed(f32::NAN), 0);
        assert_eq!(unpack_speed(pack_speed(1.0e9)), FASTEST);
    }

    #[test]
    fn positions_round_trip_within_a_step() {
        for v in [-300.0, -0.01, 0.0, 17.3, 255.99, 500.0] {
            let back = unpack_position(pack_position(v));
            assert!(
                (back - v).abs() <= POSITION_STEP / 2.0 + 1e-4,
                "{v} -> {back}"
            );
        }
        assert_eq!(unpack_position(pack_position(f32::NAN)), 0.0);
        assert!(unpack_position(pack_position(1.0e9)) < POSITION_RANGE);
    }

    #[test]
    fn rotations_round_trip_closely() {
        let (mut worst, mut worst_fine) = (0.0f32, 0.0f32);
        for i in 0..2000 {
            let t = i as f32 * 0.37;
            let q = Quat::from_euler(EulerRot::YXZ, t, t * 0.7, t * 1.3);
            worst = worst.max(turn(q, unpack_rotation(pack_rotation(q))));
            worst_fine = worst_fine.max(turn(q, unpack_rotation_fine(pack_rotation_fine(q))));
        }
        assert!(worst < 0.004, "worst error {worst} rad");
        assert!(worst_fine < 0.001, "worst fine error {worst_fine} rad");
        let q = Quat::from_xyzw(0.0, 0.0, 0.0, -1.0);
        assert!(unpack_rotation(pack_rotation(q)).angle_between(Quat::IDENTITY) < 1e-3);
        assert_eq!(unpack_rotation(pack_rotation(Quat::NAN)), Quat::IDENTITY);
    }

    #[test]
    fn directions_round_trip_within_two_degrees() {
        for i in 0..500 {
            let t = i as f32;
            let d =
                Vec3::new((t * 0.31).sin(), (t * 0.17).cos() * 0.5, (t * 0.53).cos()).normalize();
            let back = unpack_direction(pack_direction(d));
            assert!(d.angle_between(back) < 0.035, "{d} -> {back}");
        }
    }

    #[test]
    fn angles_and_scaled_numbers() {
        for a in [-3.1, -1.0, 0.0, 0.5, 3.1] {
            let back = unpack_angle(pack_angle(a));
            let d = (back - a).rem_euclid(std::f32::consts::TAU);
            assert!(d.min(std::f32::consts::TAU - d) < 2e-4, "{a} -> {back}");
        }
        assert_eq!(pack_scaled(1.0e9, VELOCITY_STEP), 32767);
        assert_eq!(
            unpack_scaled(pack_scaled(-12.5, VELOCITY_STEP), VELOCITY_STEP),
            -12.5
        );
        assert_eq!(pack_seconds(f32::NAN, 0.05), 0);
        assert_eq!(pack_seconds(99.0, 0.05), 255);
    }

    #[test]
    fn readers_fail_instead_of_panicking() {
        let mut take = Take(&[1, 2, 3]);
        assert!(take.u32().is_err());
        let mut take = Take(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x80]);
        assert!(take.varint().is_err());
        let mut bytes = Vec::new();
        Put(&mut bytes).varint(300).varint(5).u16(7);
        let mut take = Take(&bytes);
        assert_eq!(take.varint(), Ok(300));
        assert_eq!(take.varint(), Ok(5));
        assert_eq!(take.u16(), Ok(7));
        assert_eq!(take.u8(), Err(WireError));
        let nan = f32::NAN.to_le_bytes();
        assert!(Take(&nan).f32().is_err());
    }
}
