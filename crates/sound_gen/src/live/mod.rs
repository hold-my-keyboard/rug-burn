//! Recordings that are played live on the audio thread: engines, tyres, tracks, flames, fans.
//!
//! Everything that lasts is played here, sample by sample, and bent to what the car does right now.

mod climb;
mod climbing;
mod engines;
mod floors;
mod ground;
mod records;
mod rolling;
mod tape;
mod textures;

pub use engines::EngineId;
pub use floors::{Floor, Tyre};
pub use ground::GroundControls;
pub use records::Records;
pub use textures::{TextureControls, TextureId};

/// How an engine is driven. Everything is 0..1 unless noted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EngineControls {
    /// 0 = idle, 1 = redline.
    pub rpm: f32,
    /// Throttle against resistance.
    pub load: f32,
    /// Nitro or overdrive.
    pub boost: f32,
    pub heat: f32,
    /// 0 = fresh, 1 = about to die: misfires, rattles, a leaking exhaust.
    pub damage: f32,
    /// 1 = running, 0 = electronics out: the engine dies away.
    pub spark: f32,
    /// Speed over the ground in units/s, for gear and axle noise.
    pub speed: f32,
    /// How fast the steering servo or turret moves.
    pub servo: f32,
}

impl Default for EngineControls {
    fn default() -> Self {
        Self {
            rpm: 0.0,
            load: 0.0,
            boost: 0.0,
            heat: 0.0,
            damage: 0.0,
            spark: 1.0,
            speed: 0.0,
            servo: 0.0,
        }
    }
}

/// New knob positions for a playing instrument.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Controls {
    Engine(EngineControls),
    Ground(GroundControls),
    Texture(TextureControls),
}

/// Something that makes sound until it is told to stop. Runs at [`SR`](super::dsp::SR); the mixer
/// bends that for Doppler and for the rate of the sound card.
pub trait Instrument: Send {
    /// Writes the next samples. `mid` is the sound, `side` is what the left ear gets more of than the
    /// right: it makes the player's own car wide and is dropped for distant ones.
    fn render(&mut self, mid: &mut [f32], side: &mut [f32]);

    /// Takes new knob positions; the instrument glides to them.
    fn control(&mut self, controls: &Controls);
}

/// Which instrument to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Patch {
    Engine(EngineId),
    Ground(Tyre),
    Texture(TextureId),
}

/// Loudness in dB of engines and tyres at their loudest. Good enough for deciding
/// what can be heard at all.
const AT_MOST: f32 = -19.0;

impl Patch {
    /// About how loud it gets, in dB, when it is close by.
    pub fn loudness(self) -> f32 {
        match self {
            Self::Engine(_) | Self::Ground(_) => AT_MOST,
            Self::Texture(id) => id.tape().level,
        }
    }

    /// Builds the instrument with its knobs already in place. What was not recorded is silent.
    /// Allocates: call it on the game thread.
    pub fn build(self, controls: &Controls, records: &Records, seed: u32) -> Box<dyn Instrument> {
        let mut instrument: Box<dyn Instrument> = match self {
            Self::Engine(id) => match climbing::ClimbingMotor::new(id, records, seed) {
                Some(motor) => Box::new(motor),
                None => Box::new(Silence),
            },
            Self::Ground(Tyre::Treads) => Box::new(rolling::RecordedTracks::new(records, seed)),
            Self::Ground(tyre) => Box::new(rolling::RecordedGround::new(tyre, records, seed)),
            Self::Texture(id) => {
                let spec = id.tape();
                match records.pick(spec.name, seed) {
                    Some(sample) => Box::new(tape::LoopTape::new(spec, sample.clone(), seed)),
                    None => Box::new(Silence),
                }
            }
        };
        instrument.control(controls);
        instrument
    }
}

/// Names of all recordings that instruments are built from.
pub fn recordings() -> impl Iterator<Item = String> {
    let textures = TextureId::ALL
        .into_iter()
        .map(|id| id.tape().name.to_owned());
    climbing::names().chain(rolling::names()).chain(textures)
}

/// Stands in for a recording that is missing or still being read.
struct Silence;

impl Instrument for Silence {
    fn render(&mut self, mid: &mut [f32], side: &mut [f32]) {
        mid.fill(0.0);
        side.fill(0.0);
    }

    fn control(&mut self, _: &Controls) {}
}

#[cfg(test)]
mod tests;
