//! Health, parts, weapons and everything that hurts.
//!
//! All damage goes through [`DealDamage`]. Nothing else may lower [`Health`].
//!
//! One tick on the authority:
//!
//! 1. [`SimSet::Status`]: effects and magazines tick.
//! 2. [`SimSet::Weapons`]: main weapons and tactical items fire. This also runs on a network client
//!    for the player's own car, but there it causes cues, heat and recoil only.
//! 3. [`SimSet::Projectiles`]: things in flight look ahead and hit, then [`Blast`]s go off and
//!    [`Afflict`]ions land. The physics step moves the projectiles.
//! 4. [`SimSet::Hazards`]: [`Knock`]s turn into speed.
//! 5. After the physics step, collisions become [`DealDamage`] too, and all of it is applied.

pub mod aim;
mod blast;
mod damage;
mod effects;
mod field;
mod flat;
mod impacts;
mod parts;
mod primary;
mod projectiles;
pub mod rewind;
mod roster;
mod secondary;
mod status;
mod tuning;
mod types;

pub use blast::{Blast, Knock, kick, mark_flung};
pub use damage::armor_factor;
pub use effects::{Afflict, Affliction};
pub use field::{Field, Machine, Strike, Struck};
pub(crate) use impacts::Approach;
pub use impacts::{ram_damage, rolls_over};
pub use parts::{part_at, primary_condition, repair_parts, secondary_works};
pub use primary::{Pull, muzzle, pull_trigger};
pub use rewind::{ShotHit, ShotSpace, ViewDelay};
pub use roster::Roster;
pub use secondary::sentry::{gun_position, sentry_collider};
pub use tuning::*;
pub use types::*;

use crate::fx::FxCue;
use crate::schedule::{SimPostSet, SimSet, is_authority};
use avian3d::prelude::PhysicsSystems;
use bevy::prelude::*;

pub(crate) fn plugin(app: &mut App) {
    app.register_type::<Health>()
        .register_type::<Parts>()
        .register_type::<Status>()
        .register_type::<PrimaryState>()
        .register_type::<SecondaryState>()
        .register_type::<Projectile>()
        .register_type::<GroundPatch>()
        .register_type::<Sentry>()
        .register_type::<Flung>()
        .register_type::<ViewDelay>()
        .init_resource::<impacts::Approach>()
        .init_resource::<impacts::Crashes>()
        .add_message::<DealDamage>()
        .add_message::<Blast>()
        .add_message::<Knock>()
        .add_message::<Afflict>()
        .add_message::<FxCue>()
        .add_systems(
            FixedUpdate,
            (
                (
                    status::tick_status,
                    secondary::tick_reload,
                    secondary::track_locks,
                    blast::tick_flung,
                )
                    .chain()
                    .in_set(SimSet::Status)
                    .run_if(is_authority),
                (primary::fire_primaries, secondary::use_items)
                    .chain()
                    .in_set(SimSet::Weapons),
                (
                    projectiles::age_projectiles,
                    projectiles::fly_shells,
                    projectiles::ride_saws,
                    secondary::missiles::guide,
                    secondary::mines::tend,
                    secondary::patches::fly_globs,
                    secondary::patches::tend_patches,
                    secondary::sentry::watch,
                    secondary::plow::shove,
                    blast::explode,
                    status::apply_afflictions,
                    projectiles::cap_projectiles,
                )
                    .chain()
                    .in_set(SimSet::Projectiles)
                    .run_if(is_authority),
                blast::apply_knocks.in_set(SimSet::Hazards),
            ),
        )
        .add_systems(
            FixedPostUpdate,
            // On every computer: what a crash does to a car depends on it.
            impacts::remember_speeds.before(PhysicsSystems::First),
        )
        .add_systems(
            FixedPostUpdate,
            (
                rewind::record_trails
                    .before(SimPostSet::Impacts)
                    .after(PhysicsSystems::Last),
                (impacts::collide, flat::hold_flat)
                    .chain()
                    .in_set(SimPostSet::Impacts),
                damage::apply_damage.in_set(SimPostSet::Damage),
            )
                .run_if(is_authority),
        );
}
