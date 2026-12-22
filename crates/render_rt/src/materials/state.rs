//! What changes on a single instance while the game runs: damage, soot, and lamps that switch.
//!
//! It all fits into the 32 bits of Bevy's [`MeshTag`], so no instance needs a material of its own and
//! a thousand blinking lamps still draw in one batch.
//!
//! | Bits | Paint and other solid things | Glowing things |
//! | --- | --- | --- |
//! | 0..7 | number that varies copies of one object | same |
//! | 7..27 | front, rear, left, right, top: 4 bits each | 16 bits glow, 0 = never set = normal |
//! | 27..32 | soot | soot |

use crate::surfaces::{SurfaceLibrary, SurfaceOf};
use asset_gen::prelude::*;
use bevy::light::NotShadowCaster;
use bevy::mesh::MeshTag;
use bevy::prelude::*;
use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d};

/// How battered a vehicle is: 0 is new, 1 is wrecked. Put the same value on every visible part, body
/// space decides what is hit. Soot blackens glass, plastic and chrome as well.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(Component)]
pub struct PaintDamage {
    pub front: f32,
    pub rear: f32,
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub soot: f32,
}

/// Switch and dimmer of a glowing surface: 0 is off, 1 is normal, [`Glow::MAX`] is the brightest. For
/// hot metal it is the temperature: 0 cold, 0.3 dull red, 1 yellow-white. Without it a lamp is on and
/// metal is cold.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct Glow(pub f32);

impl Glow {
    pub const OFF: Self = Self(0.0);
    pub const MAX: f32 = 4.0;
}

impl Default for Glow {
    fn default() -> Self {
        Self(1.0)
    }
}

/// Steps of glow the ray-traced scene knows. Rays see lamps as whole materials, so there is one for
/// each step; the camera sees every value in between.
pub const GLOW_STEPS: [f32; 6] = [0.0, 0.08, 0.25, 0.55, 1.0, 2.2];
/// The step of a lamp that nobody dims.
pub const NORMAL_STEP: usize = 4;

/// The step closest to a glow, on a scale where half as bright is always equally far.
pub fn glow_step(glow: f32) -> usize {
    let scale = |g: f32| (g.max(0.0) + 0.02).ln();
    let wanted = scale(if glow.is_finite() { glow } else { 0.0 });
    (0..GLOW_STEPS.len())
        .min_by(|a, b| {
            let away = |i: usize| (scale(GLOW_STEPS[i]) - wanted).abs();
            away(*a).total_cmp(&away(*b))
        })
        .unwrap_or(NORMAL_STEP)
}

const SEED_BITS: u32 = 7;

fn quantized(value: f32, steps: u32) -> u32 {
    // `as` turns NaN into 0 and clamps the rest, so bad data cannot reach the other bits.
    ((value.clamp(0.0, 1.0) * steps as f32).round() as u32).min(steps)
}

/// Packs the state of one instance.
pub fn pack(seed: u32, damage: Option<&PaintDamage>, glow: Option<&Glow>) -> u32 {
    let mut tag = seed & ((1 << SEED_BITS) - 1);
    if let Some(d) = damage {
        tag |= quantized(d.soot, 31) << 27;
    }
    match (glow, damage) {
        (Some(glow), _) => tag |= (1 + quantized(glow.0 / Glow::MAX, 65_534)) << SEED_BITS,
        (None, Some(d)) => {
            for (i, side) in [d.front, d.rear, d.left, d.right, d.top].iter().enumerate() {
                tag |= quantized(*side, 15) << (SEED_BITS + 4 * i as u32);
            }
        }
        (None, None) => {}
    }
    tag
}

/// A number that differs between neighbours and stays the same for the life of the entity.
fn seed_of(entity: Entity) -> u32 {
    entity.index_u32().wrapping_mul(0x9e37_79b9) >> 25
}

type Instance<'a> = (
    Entity,
    &'a SurfaceOf,
    Option<&'a PaintDamage>,
    Option<&'a Glow>,
    &'a mut MeshTag,
    Option<&'a mut RaytracingMaterial3d>,
);
type Touched = Or<(
    Added<SurfaceOf>,
    Changed<SurfaceOf>,
    Changed<PaintDamage>,
    Changed<Glow>,
)>;

/// Writes the state of changed instances into their tag and picks the lamp that rays see.
fn show_state(
    mut library: ResMut<SurfaceLibrary>,
    mut rays: ResMut<Assets<StandardMaterial>>,
    mut touched: Query<Instance, Touched>,
) {
    for (entity, surface, damage, glow, mut tag, ray) in &mut touched {
        let glows = surface.0.kind.is_emissive();
        let cold = (surface.0.kind == SurfaceKind::HotMetal).then_some(&Glow::OFF);
        // A part that does not glow keeps its damage bits even if somebody gave it a switch.
        let glow = glow.or(cold).filter(|_| glows);
        let damage = damage.map(|d| match glows {
            true => PaintDamage {
                soot: d.soot,
                ..default()
            },
            false => *d,
        });
        tag.set_if_neq(MeshTag::new(pack(seed_of(entity), damage.as_ref(), glow)));
        if let (Some(glow), Some(mut ray)) = (glow, ray) {
            let twin = library.lamp(surface.0, glow_step(glow.0), &mut rays);
            if ray.0 != twin {
                ray.0 = twin;
            }
        }
    }
}

/// Window panes let every ray through and throw no shadow.
fn open_windows(on: On<Add<SurfaceOf>>, surfaces: Query<&SurfaceOf>, mut commands: Commands) {
    if surfaces
        .get(on.entity)
        .is_ok_and(|s| s.0.kind == SurfaceKind::WindowGlass)
    {
        commands
            .entity(on.entity)
            .remove::<(RaytracingMesh3d, RaytracingMaterial3d)>()
            .insert(NotShadowCaster);
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<PaintDamage>()
        .register_type::<Glow>()
        .add_observer(open_windows)
        .add_systems(PostUpdate, show_state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_part_only_has_its_number() {
        assert_eq!(pack(77, None, None), 77);
        assert_eq!(pack(77, Some(&PaintDamage::default()), None), 77);
        assert_eq!(
            pack(1000, None, None) >> SEED_BITS,
            0,
            "the number stays in its bits"
        );
    }

    #[test]
    fn every_side_has_bits_of_its_own() {
        let one = |d: PaintDamage| pack(0, Some(&d), None);
        let sides = [
            one(PaintDamage {
                front: 1.0,
                ..default()
            }),
            one(PaintDamage {
                rear: 1.0,
                ..default()
            }),
            one(PaintDamage {
                left: 1.0,
                ..default()
            }),
            one(PaintDamage {
                right: 1.0,
                ..default()
            }),
            one(PaintDamage {
                top: 1.0,
                ..default()
            }),
            one(PaintDamage {
                soot: 1.0,
                ..default()
            }),
        ];
        let all = sides.iter().fold(0, |all, s| {
            assert_ne!(*s, 0);
            assert_eq!(all & s, 0, "bits overlap");
            all | s
        });
        assert_eq!(all, !127, "every bit is used");
    }

    #[test]
    fn a_switched_off_lamp_differs_from_one_without_a_switch() {
        assert_eq!(pack(0, None, None), 0);
        assert_eq!(pack(0, None, Some(&Glow::OFF)) >> SEED_BITS, 1);
        let full = pack(0, None, Some(&Glow(Glow::MAX)));
        assert_eq!(full >> SEED_BITS, 65_535);
        assert_eq!(pack(0, None, Some(&Glow(99.0))), full);
    }

    #[test]
    fn bad_numbers_do_no_harm() {
        for bad in [f32::NAN, f32::INFINITY, -3.0, f32::NEG_INFINITY] {
            let d = PaintDamage {
                front: bad,
                soot: bad,
                ..default()
            };
            let tag = pack(5, Some(&d), None);
            assert_eq!(tag & 127, 5, "{bad}");
            assert_eq!((tag >> 11) & 0xffff, 0, "{bad} spilled into other sides");
            assert!(glow_step(bad) < GLOW_STEPS.len());
        }
    }

    #[test]
    fn steps_are_found_from_both_sides() {
        for (i, step) in GLOW_STEPS.iter().enumerate() {
            assert_eq!(glow_step(*step), i);
        }
        assert_eq!(GLOW_STEPS[NORMAL_STEP], 1.0);
        assert_eq!(glow_step(0.9), NORMAL_STEP);
        assert_eq!(glow_step(50.0), GLOW_STEPS.len() - 1);
    }
}
