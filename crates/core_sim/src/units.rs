//! World scale. One world unit is one centimetre of the real bedroom.
//!
//! Toy cars are about 7 units long, the room is about 480 x 420 units. Gravity sits between a real
//! toy (981 units/s², everything falls instantly) and a full-size car shrunk 64 times (15 units/s²,
//! everything floats), so jumps hang for about a second.

/// Simulation ticks per second. Physics, weapons, bots and netcode all share this step.
pub const TICK_HZ: f64 = 60.0;
/// Length of one tick in seconds.
pub const TICK: f32 = 1.0 / 60.0;
/// Downward acceleration in units/s².
pub const GRAVITY: f32 = 55.0;
/// The typical object size handed to the physics engine for its tolerances.
pub const LENGTH_UNIT: f32 = 5.0;
/// The toy scale: 1:64.
pub const SCALE: f32 = 64.0;

/// Converts a world speed (cm/s) to the "scale" km/h shown on the speedometer.
pub fn scale_kmh(speed: f32) -> f32 {
    speed * SCALE * 0.036
}
