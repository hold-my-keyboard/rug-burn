//! Musical choreography for the garage stage: vehicle-class camera profiles, section/cue shot
//! selection, beat-synced lighting/chassis motion, and immediate manual-control yield.

use super::Section;
use bevy::prelude::*;
use client_base::music::GaragePlayback;
use core_sim::prelude::*;
use sound_files::TimelineSnapshot;
use std::f32::consts::PI;

/// Seconds of zero manual input and settled turntable spin before choreography resumes.
pub(super) const IDLE_RESUME_SECS: f32 = 4.0;
/// Turntable coast speed (rad/s) above which choreography stays yielded.
pub(super) const SPIN_COAST_THRESHOLD: f32 = 0.05;
/// Safe multiplier bounds for `DeskLamp` intensity around `LAMP_LUMENS`.
pub(super) const LAMP_FACTOR_MIN: f32 = 0.85;
pub(super) const LAMP_FACTOR_MAX: f32 = 1.22;
/// Maximum vertical chassis micro-bounce in meters.
const MAX_CHASSIS_BOUNCE: f32 = 0.08;
/// Maximum chassis pitch/roll micro-rock in radians.
const MAX_CHASSIS_ANGLE: f32 = 0.03;
/// Valid camera tilt range (matching `stage::TILT`).
const TILT_MIN: f32 = 0.05;
const TILT_MAX: f32 = 1.15;
/// Front-3/4 base angle (matching `stage::pose_for`).
const FRONT_THREE_QUARTER: f32 = 0.72 * PI;

/// Ordering set for updating `ChoreographyState` before visual/light consumers read it.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ChoreographySet;

/// Shot archetypes driven by musical sections and timeline cue markers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) enum CameraShotKind {
    #[default]
    HeroThreeQuarter,
    LowWheelSweep,
    HighProfileReveal,
    DetailTight,
}

/// Relative framing parameters for one [`CameraShotKind`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ShotSpec {
    /// Turntable angle in radians (front-left 3/4 is `0.72 * PI`).
    pub(super) turn: f32,
    /// Camera elevation angle in radians.
    pub(super) tilt: f32,
    /// Multiplier on the vehicle's base `full` framing distance.
    pub(super) distance_scale: f32,
    /// Aim offset normalized to `ShellSpec.size` around the vehicle center.
    pub(super) aim_offset: Vec3,
    /// Gentle slow orbit drift amplitude across a section/phrase, in radians.
    pub(super) orbit_sweep: f32,
}

/// Evaluated world-rig framing target for a vehicle build at a moment in the timeline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ShotPose {
    pub(super) turn: f32,
    pub(super) tilt: f32,
    pub(super) distance: f32,
    pub(super) aim: Vec3,
}

/// Deterministic choreography personality profile for one [`VehicleClass`].
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ChoreographyProfile {
    pub(super) class: VehicleClass,
    /// Camera glide rate (1/s) into new shot targets.
    pub(super) glide_rate: f32,
    /// Beat-locked horizontal turntable breathing sway amplitude (radians).
    pub(super) turntable_sway_amp: f32,
    /// Beat-locked camera elevation sway amplitude (radians).
    pub(super) tilt_sway_amp: f32,
    /// Fractional desk-lamp pulse depth around `LAMP_LUMENS`.
    pub(super) lamp_pulse_amount: f32,
    /// Beat-locked vertical chassis bounce amplitude (meters).
    pub(super) chassis_bounce_amp: f32,
    /// Beat-locked chassis pitch micro-rock amplitude (radians).
    pub(super) chassis_pitch_amp: f32,
    /// Beat-locked chassis roll micro-rock amplitude (radians).
    pub(super) chassis_roll_amp: f32,
    pub(super) hero: ShotSpec,
    pub(super) low_wheel: ShotSpec,
    pub(super) high_profile: ShotSpec,
    pub(super) detail_tight: ShotSpec,
}

impl ChoreographyProfile {
    /// Returns the tuned choreography profile for `class`.
    pub(super) fn for_class(class: VehicleClass) -> Self {
        match class {
            VehicleClass::Buggy => Self {
                class,
                glide_rate: 4.5,
                turntable_sway_amp: 0.085,
                tilt_sway_amp: 0.020,
                lamp_pulse_amount: 0.15,
                chassis_bounce_amp: 0.040,
                chassis_pitch_amp: 0.012,
                chassis_roll_amp: 0.009,
                hero: ShotSpec {
                    turn: FRONT_THREE_QUARTER,
                    tilt: 0.24,
                    distance_scale: 0.96,
                    aim_offset: Vec3::new(0.0, 0.02, -0.02),
                    orbit_sweep: 0.14,
                },
                low_wheel: ShotSpec {
                    turn: 0.58 * PI,
                    tilt: 0.09,
                    distance_scale: 0.78,
                    aim_offset: Vec3::new(-0.14, -0.10, -0.12),
                    orbit_sweep: 0.18,
                },
                high_profile: ShotSpec {
                    turn: 0.88 * PI,
                    tilt: 0.62,
                    distance_scale: 1.04,
                    aim_offset: Vec3::new(0.0, 0.05, 0.0),
                    orbit_sweep: 0.22,
                },
                detail_tight: ShotSpec {
                    turn: 0.66 * PI,
                    tilt: 0.30,
                    distance_scale: 0.70,
                    aim_offset: Vec3::new(0.0, 0.12, -0.05),
                    orbit_sweep: 0.10,
                },
            },
            VehicleClass::Muscle => Self {
                class,
                glide_rate: 2.5,
                turntable_sway_amp: 0.070,
                tilt_sway_amp: 0.014,
                lamp_pulse_amount: 0.16,
                chassis_bounce_amp: 0.024,
                chassis_pitch_amp: 0.010,
                chassis_roll_amp: 0.007,
                hero: ShotSpec {
                    turn: 0.76 * PI,
                    tilt: 0.18,
                    distance_scale: 1.00,
                    aim_offset: Vec3::new(0.0, -0.02, -0.04),
                    orbit_sweep: 0.20,
                },
                low_wheel: ShotSpec {
                    turn: 0.55 * PI,
                    tilt: 0.07,
                    distance_scale: 0.82,
                    aim_offset: Vec3::new(-0.15, -0.12, -0.08),
                    orbit_sweep: 0.24,
                },
                high_profile: ShotSpec {
                    turn: 0.36 * PI,
                    tilt: 0.54,
                    distance_scale: 1.06,
                    aim_offset: Vec3::new(0.0, 0.02, 0.04),
                    orbit_sweep: 0.18,
                },
                detail_tight: ShotSpec {
                    turn: 0.84 * PI,
                    tilt: 0.22,
                    distance_scale: 0.74,
                    aim_offset: Vec3::new(0.0, 0.05, -0.14),
                    orbit_sweep: 0.12,
                },
            },
            VehicleClass::Crawler => Self {
                class,
                glide_rate: 2.1,
                turntable_sway_amp: 0.055,
                tilt_sway_amp: 0.016,
                lamp_pulse_amount: 0.14,
                chassis_bounce_amp: 0.045,
                chassis_pitch_amp: 0.013,
                chassis_roll_amp: 0.011,
                hero: ShotSpec {
                    turn: 0.68 * PI,
                    tilt: 0.21,
                    distance_scale: 1.02,
                    aim_offset: Vec3::new(0.0, 0.02, 0.0),
                    orbit_sweep: 0.14,
                },
                low_wheel: ShotSpec {
                    turn: 0.57 * PI,
                    tilt: 0.08,
                    distance_scale: 0.84,
                    aim_offset: Vec3::new(-0.18, -0.14, -0.10),
                    orbit_sweep: 0.16,
                },
                high_profile: ShotSpec {
                    turn: 0.42 * PI,
                    tilt: 0.60,
                    distance_scale: 1.08,
                    aim_offset: Vec3::new(0.0, 0.06, 0.0),
                    orbit_sweep: 0.15,
                },
                detail_tight: ShotSpec {
                    turn: 0.75 * PI,
                    tilt: 0.28,
                    distance_scale: 0.76,
                    aim_offset: Vec3::new(-0.06, 0.08, -0.06),
                    orbit_sweep: 0.09,
                },
            },
            VehicleClass::BigRig => Self {
                class,
                glide_rate: 1.85,
                turntable_sway_amp: 0.042,
                tilt_sway_amp: 0.010,
                lamp_pulse_amount: 0.13,
                chassis_bounce_amp: 0.020,
                chassis_pitch_amp: 0.006,
                chassis_roll_amp: 0.005,
                hero: ShotSpec {
                    turn: 0.74 * PI,
                    tilt: 0.17,
                    distance_scale: 1.06,
                    aim_offset: Vec3::new(0.0, 0.03, -0.04),
                    orbit_sweep: 0.12,
                },
                low_wheel: ShotSpec {
                    turn: 0.62 * PI,
                    tilt: 0.10,
                    distance_scale: 0.94,
                    aim_offset: Vec3::new(-0.12, -0.12, -0.14),
                    orbit_sweep: 0.15,
                },
                high_profile: ShotSpec {
                    turn: 0.34 * PI,
                    tilt: 0.56,
                    distance_scale: 1.12,
                    aim_offset: Vec3::new(0.0, 0.05, 0.02),
                    orbit_sweep: 0.14,
                },
                detail_tight: ShotSpec {
                    turn: 0.82 * PI,
                    tilt: 0.22,
                    distance_scale: 0.80,
                    aim_offset: Vec3::new(0.0, 0.10, -0.18),
                    orbit_sweep: 0.08,
                },
            },
            VehicleClass::Tank => Self {
                class,
                glide_rate: 3.4,
                turntable_sway_amp: 0.032,
                tilt_sway_amp: 0.009,
                lamp_pulse_amount: 0.16,
                chassis_bounce_amp: 0.016,
                chassis_pitch_amp: 0.007,
                chassis_roll_amp: 0.004,
                hero: ShotSpec {
                    turn: 0.70 * PI,
                    tilt: 0.25,
                    distance_scale: 1.02,
                    aim_offset: Vec3::new(0.0, 0.04, 0.0),
                    orbit_sweep: 0.08,
                },
                low_wheel: ShotSpec {
                    turn: 0.54 * PI,
                    tilt: 0.11,
                    distance_scale: 0.86,
                    aim_offset: Vec3::new(-0.16, -0.11, -0.05),
                    orbit_sweep: 0.10,
                },
                high_profile: ShotSpec {
                    turn: 0.38 * PI,
                    tilt: 0.68,
                    distance_scale: 1.08,
                    aim_offset: Vec3::new(0.0, 0.06, 0.02),
                    orbit_sweep: 0.10,
                },
                detail_tight: ShotSpec {
                    turn: 0.78 * PI,
                    tilt: 0.34,
                    distance_scale: 0.74,
                    aim_offset: Vec3::new(0.0, 0.14, 0.03),
                    orbit_sweep: 0.06,
                },
            },
            VehicleClass::Loader => Self {
                class,
                glide_rate: 3.1,
                turntable_sway_amp: 0.065,
                tilt_sway_amp: 0.022,
                lamp_pulse_amount: 0.15,
                chassis_bounce_amp: 0.032,
                chassis_pitch_amp: 0.010,
                chassis_roll_amp: 0.010,
                hero: ShotSpec {
                    turn: 0.71 * PI,
                    tilt: 0.23,
                    distance_scale: 0.98,
                    aim_offset: Vec3::new(0.0, 0.03, -0.02),
                    orbit_sweep: 0.16,
                },
                low_wheel: ShotSpec {
                    turn: 0.56 * PI,
                    tilt: 0.10,
                    distance_scale: 0.80,
                    aim_offset: Vec3::new(-0.14, -0.12, -0.08),
                    orbit_sweep: 0.18,
                },
                high_profile: ShotSpec {
                    turn: 0.39 * PI,
                    tilt: 0.64,
                    distance_scale: 1.05,
                    aim_offset: Vec3::new(0.0, 0.06, 0.0),
                    orbit_sweep: 0.18,
                },
                detail_tight: ShotSpec {
                    turn: 0.83 * PI,
                    tilt: 0.27,
                    distance_scale: 0.73,
                    aim_offset: Vec3::new(0.0, 0.08, -0.16),
                    orbit_sweep: 0.11,
                },
            },
        }
    }

    /// Looks up the [`ShotSpec`] for `shot`.
    pub(super) fn shot_spec(&self, shot: CameraShotKind) -> ShotSpec {
        match shot {
            CameraShotKind::HeroThreeQuarter => self.hero,
            CameraShotKind::LowWheelSweep => self.low_wheel,
            CameraShotKind::HighProfileReveal => self.high_profile,
            CameraShotKind::DetailTight => self.detail_tight,
        }
    }

    /// Computes a world-safe [`ShotPose`] scaled to `build`'s [`ShellSpec`].
    pub(super) fn shot_pose(
        &self,
        shot: CameraShotKind,
        section: Section,
        build: &Loadout,
        snapshot: &TimelineSnapshot,
        sway_turn: f32,
        sway_tilt: f32,
    ) -> ShotPose {
        let spec = build.shell.spec();
        let size = spec.size;
        let reach = size.z.max(size.x).max(size.y * 1.8);
        let full = 7.0 + reach * 3.7;
        let shot_spec = self.shot_spec(shot);

        let sec_prog = if snapshot.section_progress.is_finite() {
            snapshot.section_progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let sweep = (sec_prog - 0.5) * shot_spec.orbit_sweep;
        let mut turn = shot_spec.turn + sweep + sway_turn;
        let mut tilt = (shot_spec.tilt + sway_tilt).clamp(TILT_MIN, TILT_MAX);
        let mut distance = (full * shot_spec.distance_scale).max(8.0);
        let mut aim = Vec3::Y * size.y * 0.42 + shot_spec.aim_offset * size;

        // Tailor DetailTight / LowWheelSweep gently when browsing a specific vehicle slot.
        match (shot, section) {
            (CameraShotKind::LowWheelSweep, Section::Drivetrain) => {
                if let Some(wheel) = spec.wheels.first() {
                    aim = Vec3::new(wheel.pos.x * 0.55, wheel.pos.y.max(0.4), wheel.pos.z * 0.35);
                }
                distance = (full * 0.74).max(8.0);
            }
            (CameraShotKind::DetailTight, Section::Primary) => {
                aim = spec.primary_mount + Vec3::Y * 0.3;
                distance = (full * 0.64).max(8.0);
                tilt = (0.34 + sway_tilt).clamp(TILT_MIN, TILT_MAX);
            }
            (CameraShotKind::DetailTight, Section::Secondary) => {
                let mount = build.secondary.mount(build.shell);
                turn = (if mount.z > 0.0 { 0.22 * PI } else { 0.80 * PI }) + sweep + sway_turn;
                aim = Vec3::new(0.0, mount.y, mount.z * 0.7);
                distance = (full * 0.68).max(8.0);
            }
            _ => {}
        }

        ShotPose {
            turn,
            tilt,
            distance,
            aim,
        }
    }
}

fn has_tag(tags: &[String], needle: &str) -> bool {
    tags.iter().any(|t| t.eq_ignore_ascii_case(needle))
}

/// Maps musical section, cue tags, bar index, and vehicle class to a deterministic camera shot.
pub(super) fn select_shot(
    class: VehicleClass,
    snapshot: &TimelineSnapshot,
    section: Section,
) -> CameraShotKind {
    // Explicit cue marker framing tags take immediate precedence.
    if let Some(cue) = snapshot.active_cue.as_ref() {
        if has_tag(&cue.tags, "low_angle") {
            return CameraShotKind::LowWheelSweep;
        }
        if has_tag(&cue.tags, "overhead") {
            return CameraShotKind::HighProfileReveal;
        }
        if has_tag(&cue.tags, "detail") {
            return CameraShotKind::DetailTight;
        }
        if has_tag(&cue.tags, "hero") {
            return CameraShotKind::HeroThreeQuarter;
        }
        if has_tag(&cue.tags, "drop") {
            return match (section, class) {
                (Section::Primary | Section::Secondary, _) => CameraShotKind::DetailTight,
                (_, VehicleClass::Tank | VehicleClass::Loader) => CameraShotKind::DetailTight,
                _ => CameraShotKind::LowWheelSweep,
            };
        }
        if has_tag(&cue.tags, "accent") {
            return CameraShotKind::DetailTight;
        }
        if has_tag(&cue.tags, "turnaround") {
            return CameraShotKind::HighProfileReveal;
        }
    }

    // Section tags drive broader phrasing cuts modulated by bar index and active UI tab.
    let bar_pair = (snapshot.bar_index / 2) % 2;

    if has_tag(&snapshot.section_tags, "intro") {
        return match section {
            Section::Drivetrain if bar_pair == 1 => CameraShotKind::LowWheelSweep,
            Section::Primary | Section::Secondary if bar_pair == 1 => CameraShotKind::DetailTight,
            _ => CameraShotKind::HeroThreeQuarter,
        };
    }

    if has_tag(&snapshot.section_tags, "groove") {
        return match section {
            Section::Primary | Section::Secondary => {
                if bar_pair == 0 {
                    CameraShotKind::DetailTight
                } else {
                    CameraShotKind::HeroThreeQuarter
                }
            }
            _ => {
                if bar_pair == 0 {
                    CameraShotKind::LowWheelSweep
                } else {
                    CameraShotKind::HeroThreeQuarter
                }
            }
        };
    }

    if has_tag(&snapshot.section_tags, "hook") || has_tag(&snapshot.section_tags, "showcase") {
        return match class {
            VehicleClass::Tank => {
                if bar_pair == 0 {
                    CameraShotKind::DetailTight
                } else {
                    CameraShotKind::HighProfileReveal
                }
            }
            VehicleClass::BigRig | VehicleClass::Crawler => {
                if bar_pair == 0 {
                    CameraShotKind::HighProfileReveal
                } else {
                    CameraShotKind::LowWheelSweep
                }
            }
            VehicleClass::Buggy | VehicleClass::Muscle | VehicleClass::Loader => {
                if bar_pair == 0 {
                    CameraShotKind::HighProfileReveal
                } else {
                    CameraShotKind::DetailTight
                }
            }
        };
    }

    if has_tag(&snapshot.section_tags, "breakdown") {
        return if bar_pair == 0 {
            CameraShotKind::DetailTight
        } else {
            CameraShotKind::LowWheelSweep
        };
    }

    if has_tag(&snapshot.section_tags, "turnaround") {
        return if bar_pair == 0 {
            CameraShotKind::HighProfileReveal
        } else {
            CameraShotKind::HeroThreeQuarter
        };
    }

    // Untagged/synthetic fallback cycles cleanly through all four shots.
    match (snapshot.section_index + (snapshot.bar_index as usize / 4)) % 4 {
        0 => CameraShotKind::HeroThreeQuarter,
        1 => CameraShotKind::LowWheelSweep,
        2 => CameraShotKind::HighProfileReveal,
        _ => CameraShotKind::DetailTight,
    }
}

/// Smooth beat envelope in `[0.0, 1.0]` with a pop-free attack and quick decay.
pub(super) fn beat_envelope(beat_phase: f32) -> f32 {
    if !beat_phase.is_finite() {
        return 0.0;
    }
    let p = beat_phase.rem_euclid(1.0);
    let attack = (p / 0.06).min(1.0);
    let decay = (-p * 4.5).exp();
    (attack * decay).clamp(0.0, 1.0)
}

/// Downbeat envelope in `[0.0, 1.0]` peaking on bar start.
pub(super) fn downbeat_envelope(snapshot: &TimelineSnapshot) -> f32 {
    if !snapshot.bar_progress.is_finite() {
        return 0.0;
    }
    let p = snapshot.bar_progress.clamp(0.0, 1.0);
    let attack = (p / 0.03).min(1.0);
    let decay = (-p * 6.0).exp();
    (attack * decay).clamp(0.0, 1.0)
}

/// Musical energy scalar in `[0.45, 1.0]` from section/cue tags.
pub(super) fn section_energy(snapshot: &TimelineSnapshot) -> f32 {
    if snapshot
        .active_cue
        .as_ref()
        .is_some_and(|c| has_tag(&c.tags, "drop"))
        || has_tag(&snapshot.section_tags, "hook")
        || has_tag(&snapshot.section_tags, "showcase")
    {
        1.0
    } else if has_tag(&snapshot.section_tags, "groove") {
        0.78
    } else if has_tag(&snapshot.section_tags, "breakdown")
        || has_tag(&snapshot.section_tags, "turnaround")
    {
        0.58
    } else if has_tag(&snapshot.section_tags, "intro") {
        0.48
    } else {
        0.65
    }
}

/// Bounded desk-lamp intensity multiplier in `[0.85, 1.22]`.
pub(super) fn lamp_intensity_factor(
    profile: &ChoreographyProfile,
    snapshot: &TimelineSnapshot,
) -> f32 {
    if !snapshot.beat_phase.is_finite() || !snapshot.bar_progress.is_finite() {
        return 1.0;
    }
    let beat_env = beat_envelope(snapshot.beat_phase);
    let down_env = downbeat_envelope(snapshot);
    let energy = section_energy(snapshot);
    let backbeat_bias = if profile.class == VehicleClass::Muscle && snapshot.beat_in_bar.is_finite()
    {
        let beat_idx = snapshot.beat_in_bar.floor() as i32;
        if beat_idx == 1 || beat_idx == 3 {
            1.15
        } else {
            0.80
        }
    } else {
        1.0
    };
    let pulse = (0.65 * beat_env + 0.35 * down_env) * backbeat_bias - 0.25;
    let raw = 1.0 + profile.lamp_pulse_amount * energy * pulse;
    if raw.is_finite() {
        raw.clamp(LAMP_FACTOR_MIN, LAMP_FACTOR_MAX)
    } else {
        1.0
    }
}

/// Rest-pose-relative chassis micro-bounce offset and tilt rotation.
pub(super) fn chassis_motion(
    profile: &ChoreographyProfile,
    snapshot: &TimelineSnapshot,
    locked_framing: bool,
) -> (Vec3, Quat) {
    if !snapshot.beat.is_finite()
        || !snapshot.beat_phase.is_finite()
        || !snapshot.bar_progress.is_finite()
    {
        return (Vec3::ZERO, Quat::IDENTITY);
    }
    let scale = if locked_framing { 0.2 } else { 1.0 };
    let energy = section_energy(snapshot) * scale;
    let bounce = (beat_envelope(snapshot.beat_phase) * 0.55 + downbeat_envelope(snapshot) * 0.45)
        .clamp(0.0, 1.0);
    let dy = (profile.chassis_bounce_amp * energy * (bounce - 0.15))
        .clamp(-MAX_CHASSIS_BOUNCE, MAX_CHASSIS_BOUNCE);

    let pitch =
        ((snapshot.beat * std::f64::consts::PI).sin() as f32 * profile.chassis_pitch_amp * energy)
            .clamp(-MAX_CHASSIS_ANGLE, MAX_CHASSIS_ANGLE);
    let roll = ((snapshot.beat * std::f64::consts::PI * 0.5).cos() as f32
        * profile.chassis_roll_amp
        * energy)
        .clamp(-MAX_CHASSIS_ANGLE, MAX_CHASSIS_ANGLE);

    let rot = Quat::from_rotation_x(pitch) * Quat::from_rotation_z(roll);
    (Vec3::new(0.0, dy, 0.0), rot)
}

/// Beat-locked turntable and tilt breathing sway in radians.
pub(super) fn turntable_sway(
    profile: &ChoreographyProfile,
    snapshot: &TimelineSnapshot,
    locked_framing: bool,
) -> (f32, f32) {
    if !snapshot.beat.is_finite() {
        return (0.0, 0.0);
    }
    let scale = if locked_framing { 0.2 } else { 1.0 };
    let energy = section_energy(snapshot) * scale;
    let turn = (snapshot.beat * std::f64::consts::PI * 0.5).sin() as f32
        * profile.turntable_sway_amp
        * energy;
    let tilt = (snapshot.beat * std::f64::consts::PI).cos() as f32 * profile.tilt_sway_amp * energy;
    (
        if turn.is_finite() { turn } else { 0.0 },
        if tilt.is_finite() { tilt } else { 0.0 },
    )
}

/// Per-frame inputs for [`ChoreographyState::step`], decoupled from ECS UI resources.
pub(super) struct ChoreoStepInput<'a> {
    pub(super) dt: f32,
    pub(super) section: Section,
    pub(super) build: &'a Loadout,
    pub(super) locked_framing: bool,
    pub(super) fixed_camera: bool,
    pub(super) rig_spin: f32,
    pub(super) playback: Option<&'a GaragePlayback>,
}

/// Runtime state for garage camera choreography, manual override, and beat-synced motion.
#[derive(Resource, Clone, Debug)]
pub(super) struct ChoreographyState {
    pub(super) manual_override: bool,
    pub(super) idle_secs: f32,
    pub(super) active_shot: CameraShotKind,
    pub(super) beat_pulse: f32,
    pub(super) hook_energy: f32,
    pub(super) sway_turn: f32,
    pub(super) sway_tilt: f32,
    pub(super) lamp_factor: f32,
    pub(super) chassis_offset: Vec3,
    pub(super) chassis_rotation: Quat,
    pub(super) playback_active: bool,
    pub(super) driving_camera: bool,
    pub(super) glide_rate: f32,
    manual_active_this_frame: bool,
    last_shell: Option<Shell>,
    last_section: Option<Section>,
}

impl Default for ChoreographyState {
    fn default() -> Self {
        Self {
            manual_override: false,
            idle_secs: 0.0,
            active_shot: CameraShotKind::HeroThreeQuarter,
            beat_pulse: 0.0,
            hook_energy: 0.0,
            sway_turn: 0.0,
            sway_tilt: 0.0,
            lamp_factor: 1.0,
            chassis_offset: Vec3::ZERO,
            chassis_rotation: Quat::IDENTITY,
            playback_active: false,
            driving_camera: false,
            glide_rate: 4.0,
            manual_active_this_frame: false,
            last_shell: None,
            last_section: None,
        }
    }
}

impl ChoreographyState {
    /// Immediately yields camera control to manual player input and resets the idle timer.
    pub(super) fn note_manual_input(&mut self) {
        self.manual_override = true;
        self.idle_secs = 0.0;
        self.manual_active_this_frame = true;
        self.driving_camera = false;
    }

    /// Resets state cleanly when entering or leaving the garage.
    pub(super) fn reset(&mut self) {
        *self = Self::default();
    }

    /// Advances choreography state for one frame and returns a target [`ShotPose`] when active.
    pub(super) fn step(&mut self, input: ChoreoStepInput<'_>) -> Option<ShotPose> {
        let dt = if input.dt.is_finite() {
            input.dt.max(0.0)
        } else {
            0.0
        };
        let manual_active = std::mem::take(&mut self.manual_active_this_frame);

        let shell_changed = self.last_shell.is_some_and(|s| s != input.build.shell);
        let section_changed = self.last_section.is_some_and(|s| s != input.section);
        self.last_shell = Some(input.build.shell);
        self.last_section = Some(input.section);

        // Switching shell/class or section tab clears prior manual override so the new subject frames cleanly.
        if shell_changed || section_changed {
            self.manual_override = false;
            self.idle_secs = 0.0;
        }

        // Pin idle_secs at 0 while manual input is active or the turntable is still coasting.
        if manual_active || input.rig_spin.abs() > SPIN_COAST_THRESHOLD {
            self.idle_secs = 0.0;
        } else if self.manual_override {
            self.idle_secs += dt;
            if self.idle_secs >= IDLE_RESUME_SECS {
                self.manual_override = false;
                self.idle_secs = 0.0;
            }
        }

        let Some(playback) = input.playback.filter(|p| p.active) else {
            self.playback_active = false;
            self.driving_camera = false;
            self.beat_pulse = 0.0;
            self.hook_energy = 0.0;
            self.sway_turn = 0.0;
            self.sway_tilt = 0.0;
            self.lamp_factor = 1.0;
            self.chassis_offset = Vec3::ZERO;
            self.chassis_rotation = Quat::IDENTITY;
            self.glide_rate = 4.0;
            return None;
        };

        let class = playback.class.unwrap_or_else(|| input.build.shell.class());
        let profile = ChoreographyProfile::for_class(class);

        let evaluated_snapshot;
        let snapshot = match playback.snapshot.as_ref() {
            Some(snap) => snap,
            None => {
                evaluated_snapshot = playback
                    .timeline
                    .as_ref()
                    .map(|tl| tl.snapshot_at(playback.position_secs))
                    .unwrap_or_default();
                &evaluated_snapshot
            }
        };

        self.playback_active = true;
        self.beat_pulse = beat_envelope(snapshot.beat_phase);
        self.hook_energy = section_energy(snapshot);
        self.lamp_factor = lamp_intensity_factor(&profile, snapshot);

        let (dy, rot) = chassis_motion(&profile, snapshot, input.locked_framing);
        self.chassis_offset = dy;
        self.chassis_rotation = rot;
        self.glide_rate = profile.glide_rate;

        let can_drive_camera =
            !self.manual_override && !input.locked_framing && !input.fixed_camera;
        self.driving_camera = can_drive_camera;

        if !can_drive_camera {
            self.sway_turn = 0.0;
            self.sway_tilt = 0.0;
            return None;
        }

        let (sway_turn, sway_tilt) = turntable_sway(&profile, snapshot, false);
        self.sway_turn = sway_turn;
        self.sway_tilt = sway_tilt;
        self.active_shot = select_shot(class, snapshot, input.section);

        Some(profile.shot_pose(
            self.active_shot,
            input.section,
            input.build,
            snapshot,
            sway_turn,
            sway_tilt,
        ))
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<ChoreographyState>()
        .add_systems(OnEnter(client_base::state::AppState::Garage), reset_state)
        .add_systems(OnExit(client_base::state::AppState::Garage), reset_state);
}

fn reset_state(mut choreo: Option<ResMut<ChoreographyState>>) {
    if let Some(choreo) = choreo.as_deref_mut() {
        choreo.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sound_files::{Timeline, TimelineCue};

    fn make_playback(class: VehicleClass, timeline: &Timeline, t: f64) -> GaragePlayback {
        let snap = timeline.snapshot_at(t);
        GaragePlayback {
            active: true,
            class: Some(class),
            position_secs: snap.loop_secs,
            position_frames: snap.sample_frame,
            duration_secs: timeline.duration_secs,
            timeline: None,
            snapshot: Some(snap),
        }
    }

    #[test]
    fn all_six_vehicle_classes_have_distinct_finite_profiles() {
        let profiles: Vec<_> = VehicleClass::ALL
            .into_iter()
            .map(ChoreographyProfile::for_class)
            .collect();
        for (i, a) in profiles.iter().enumerate() {
            assert!(a.glide_rate.is_finite() && a.glide_rate > 0.0);
            assert!(a.lamp_pulse_amount.is_finite() && a.lamp_pulse_amount > 0.0);
            assert!(a.chassis_bounce_amp.is_finite() && a.chassis_bounce_amp > 0.0);
            for shot in [
                CameraShotKind::HeroThreeQuarter,
                CameraShotKind::LowWheelSweep,
                CameraShotKind::HighProfileReveal,
                CameraShotKind::DetailTight,
            ] {
                let s = a.shot_spec(shot);
                assert!(s.turn.is_finite());
                assert!((TILT_MIN..=TILT_MAX).contains(&s.tilt));
                assert!(s.distance_scale.is_finite() && s.distance_scale > 0.3);
            }
            for b in &profiles[i + 1..] {
                assert_ne!(a, b, "{:?} and {:?} must differ", a.class, b.class);
            }
        }
    }

    #[test]
    fn shot_selection_maps_sections_and_cues_across_all_classes() {
        let tl = Timeline::synthetic(16, 32.0);
        // Synthetic timeline has Intro (0..8), Groove (8..16), Hook (16..24), Turnaround (24..32).
        for class in VehicleClass::ALL {
            let s_intro = tl.snapshot_at(1.0);
            assert_eq!(
                select_shot(class, &s_intro, Section::Shell),
                CameraShotKind::HeroThreeQuarter
            );

            let s_groove = tl.snapshot_at(9.0);
            assert_eq!(
                select_shot(class, &s_groove, Section::Shell),
                CameraShotKind::LowWheelSweep
            );

            let mut s_cue = s_intro.clone();
            for (tag, expected) in [
                ("hero", CameraShotKind::HeroThreeQuarter),
                ("low_angle", CameraShotKind::LowWheelSweep),
                ("overhead", CameraShotKind::HighProfileReveal),
                ("detail", CameraShotKind::DetailTight),
            ] {
                s_cue.active_cue = Some(TimelineCue {
                    kind: "marker".to_string(),
                    id: format!("c-{tag}"),
                    name: tag.to_string(),
                    beat: 0.0,
                    bar: 1,
                    sample_frame: 0,
                    end_sample_frame: None,
                    secs: 0.0,
                    tags: vec!["cue".to_string(), tag.to_string()],
                });
                assert_eq!(select_shot(class, &s_cue, Section::Shell), expected);
            }
        }

        // Fallback when section_tags is empty cycles through all 4 shot kinds.
        let mut bare = TimelineSnapshot::default();
        let shots: Vec<_> = (0..4)
            .map(|idx| {
                bare.section_index = idx;
                select_shot(VehicleClass::Buggy, &bare, Section::Shell)
            })
            .collect();
        assert_eq!(
            shots,
            vec![
                CameraShotKind::HeroThreeQuarter,
                CameraShotKind::LowWheelSweep,
                CameraShotKind::HighProfileReveal,
                CameraShotKind::DetailTight,
            ]
        );
    }

    #[test]
    fn big_rig_and_all_shells_produce_bounded_finite_poses() {
        let tl = Timeline::synthetic(16, 32.0);
        for shell in Shell::ALL {
            let build = Loadout::stock(shell);
            let profile = ChoreographyProfile::for_class(shell.class());
            for t in [0.0, 4.5, 9.25, 17.5, 25.75, 31.9] {
                let snap = tl.snapshot_at(t);
                let (sway_turn, sway_tilt) = turntable_sway(&profile, &snap, false);
                for shot in [
                    CameraShotKind::HeroThreeQuarter,
                    CameraShotKind::LowWheelSweep,
                    CameraShotKind::HighProfileReveal,
                    CameraShotKind::DetailTight,
                ] {
                    let pose = profile.shot_pose(
                        shot,
                        Section::Shell,
                        &build,
                        &snap,
                        sway_turn,
                        sway_tilt,
                    );
                    assert!(pose.turn.is_finite());
                    assert!((TILT_MIN..=TILT_MAX).contains(&pose.tilt));
                    assert!(pose.distance.is_finite() && pose.distance > 10.0);
                    assert!(pose.aim.is_finite());
                }
            }
        }
    }

    #[test]
    fn lamp_pulse_and_chassis_motion_are_bounded_and_finite() {
        for class in VehicleClass::ALL {
            let profile = ChoreographyProfile::for_class(class);
            let tl = Timeline::synthetic(16, 32.0);
            for step in 0..160 {
                let snap = tl.snapshot_at(step as f64 * 0.2);
                let factor = lamp_intensity_factor(&profile, &snap);
                assert!(
                    factor.is_finite() && (LAMP_FACTOR_MIN..=LAMP_FACTOR_MAX).contains(&factor),
                    "{class:?}: {factor}"
                );
                let (offset, rot) = chassis_motion(&profile, &snap, false);
                assert!(offset.is_finite() && offset.y.abs() <= MAX_CHASSIS_BOUNCE);
                assert!(rot.is_finite() && rot.angle_between(Quat::IDENTITY) <= 0.05);
            }

            // Non-finite inputs never produce NaN.
            let bad = TimelineSnapshot {
                beat: f64::NAN,
                beat_phase: f32::INFINITY,
                bar_progress: f32::NEG_INFINITY,
                beat_in_bar: f32::NAN,
                ..TimelineSnapshot::default()
            };
            assert_eq!(lamp_intensity_factor(&profile, &bad), 1.0);
            assert_eq!(
                chassis_motion(&profile, &bad, false),
                (Vec3::ZERO, Quat::IDENTITY)
            );
            assert_eq!(turntable_sway(&profile, &bad, false), (0.0, 0.0));
        }
    }

    #[test]
    fn locked_framing_never_overrides_camera_and_keeps_accents_subtle() {
        let tl = Timeline::synthetic(16, 32.0);
        let build = Loadout::stock(Shell::Brickhouse);
        let playback = make_playback(VehicleClass::Muscle, &tl, 9.0);
        let mut state = ChoreographyState::default();

        let pose = state.step(ChoreoStepInput {
            dt: 1.0 / 60.0,
            section: Section::Core,
            build: &build,
            locked_framing: true,
            fixed_camera: false,
            rig_spin: 0.0,
            playback: Some(&playback),
        });
        assert!(pose.is_none());
        assert!(!state.driving_camera);
        assert!(state.playback_active);
        assert_eq!(state.sway_turn, 0.0);
        assert!(state.lamp_factor.is_finite());

        // Unlocking framing resumes camera driving immediately.
        let unlocked = state.step(ChoreoStepInput {
            dt: 1.0 / 60.0,
            section: Section::Shell,
            build: &build,
            locked_framing: false,
            fixed_camera: false,
            rig_spin: 0.0,
            playback: Some(&playback),
        });
        assert!(unlocked.is_some());
        assert!(state.driving_camera);
    }

    #[test]
    fn manual_override_yields_immediately_waits_for_spin_and_resumes_cleanly() {
        let tl = Timeline::synthetic(16, 32.0);
        let build = Loadout::stock(Shell::Dustmite);
        let playback = make_playback(VehicleClass::Buggy, &tl, 5.0);
        let mut state = ChoreographyState::default();

        // Active choreography initially drives camera.
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.016,
                    section: Section::Shell,
                    build: &build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.0,
                    playback: Some(&playback),
                })
                .is_some()
        );

        // Manual input (drag/scroll/keys) yields immediately.
        state.note_manual_input();
        assert!(state.manual_override);
        assert_eq!(state.idle_secs, 0.0);
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.5,
                    section: Section::Shell,
                    build: &build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.0,
                    playback: Some(&playback),
                })
                .is_none()
        );

        // Coasting turntable (rig_spin > 0.05) pins idle_secs at 0.0.
        for _ in 0..10 {
            assert!(
                state
                    .step(ChoreoStepInput {
                        dt: 1.0,
                        section: Section::Shell,
                        build: &build,
                        locked_framing: false,
                        fixed_camera: false,
                        rig_spin: 0.25,
                        playback: Some(&playback),
                    })
                    .is_none()
            );
            assert_eq!(state.idle_secs, 0.0);
            assert!(state.manual_override);
        }

        // Settling spin below threshold lets idle_secs accumulate; < 4.0s stays overridden.
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 3.5,
                    section: Section::Shell,
                    build: &build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.02,
                    playback: Some(&playback),
                })
                .is_none()
        );
        assert!(state.manual_override);
        assert!((state.idle_secs - 3.5).abs() < 1e-5);

        // Reaching >= 4.0s clears manual_override and resumes driving camera.
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.5,
                    section: Section::Shell,
                    build: &build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.0,
                    playback: Some(&playback),
                })
                .is_some()
        );
        assert!(!state.manual_override);

        // Switching Shell clears manual_override immediately.
        state.note_manual_input();
        let next_build = Loadout::stock(Shell::Longhaul);
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.016,
                    section: Section::Shell,
                    build: &next_build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.0,
                    playback: Some(&playback),
                })
                .is_some()
        );
        assert!(!state.manual_override);

        // Switching Section clears manual_override immediately.
        state.note_manual_input();
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.016,
                    section: Section::Drivetrain,
                    build: &next_build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.0,
                    playback: Some(&playback),
                })
                .is_some()
        );
        assert!(!state.manual_override);
    }

    #[test]
    fn inactive_playback_and_fixed_camera_yield_cleanly() {
        let tl = Timeline::synthetic(8, 16.0);
        let build = Loadout::stock(Shell::Thimble);
        let playback = make_playback(VehicleClass::Tank, &tl, 2.0);
        let mut state = ChoreographyState::default();

        // Inactive playback resets lamp_factor to 1.0 and chassis to zero.
        let inactive = GaragePlayback::default();
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.016,
                    section: Section::Shell,
                    build: &build,
                    locked_framing: false,
                    fixed_camera: false,
                    rig_spin: 0.0,
                    playback: Some(&inactive),
                })
                .is_none()
        );
        assert!(!state.playback_active);
        assert_eq!(state.lamp_factor, 1.0);
        assert_eq!(state.chassis_offset, Vec3::ZERO);

        // Fixed CLI --camera prevents camera driving even with active playback.
        assert!(
            state
                .step(ChoreoStepInput {
                    dt: 0.016,
                    section: Section::Shell,
                    build: &build,
                    locked_framing: false,
                    fixed_camera: true,
                    rig_spin: 0.0,
                    playback: Some(&playback),
                })
                .is_none()
        );
        assert!(!state.driving_camera);
    }
}
