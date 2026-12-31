//! Parts of a screen fly in one after the other when it opens.
//!
//! `(ui::SlideIn::from_left(0.05), children![...])` on a container. Not on a widget with a
//! [`Skin`](super::skin::Skin), which moves its own transform.

use bevy::prelude::*;

/// Seconds one part takes.
const LENGTH: f32 = 0.42;

/// Holds all entrances back while nobody can see them, behind the closed curtain.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntrancesHeld(pub bool);

/// Starts away from its place and flies there, with a little overshoot.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(UiTransform)]
pub struct SlideIn {
    /// Where it starts, in design pixels from its place.
    pub from: Vec2,
    /// Seconds until it starts moving.
    pub delay: f32,
    age: f32,
}

impl SlideIn {
    pub fn new(from: Vec2, delay: f32) -> Self {
        Self {
            from,
            delay,
            age: 0.0,
        }
    }

    pub fn from_left(delay: f32) -> Self {
        Self::new(Vec2::new(-760.0, 0.0), delay)
    }

    pub fn from_right(delay: f32) -> Self {
        Self::new(Vec2::new(900.0, 0.0), delay)
    }

    pub fn from_above(delay: f32) -> Self {
        Self::new(Vec2::new(0.0, -520.0), delay)
    }

    pub fn from_below(delay: f32) -> Self {
        Self::new(Vec2::new(0.0, 420.0), delay)
    }
}

fn fly(
    mut commands: Commands,
    time: Res<Time<Real>>,
    held: Res<EntrancesHeld>,
    mut parts: Query<(Entity, &mut SlideIn, &mut UiTransform)>,
) {
    // One long frame, the one that built the screen, must not skip the whole movement.
    let dt = time.delta_secs().min(1.0 / 30.0);
    for (entity, mut slide, mut transform) in &mut parts {
        if !held.0 {
            slide.age += dt;
        }
        let t = ((slide.age - slide.delay) / LENGTH).clamp(0.0, 1.0);
        let left = slide.from * (1.0 - EaseFunction::BackOut.sample_clamped(t));
        transform.translation = Val2::px(left.x, left.y);
        if t >= 1.0 {
            transform.translation = Val2::ZERO;
            commands.entity(entity).remove::<SlideIn>();
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<EntrancesHeld>()
        .add_systems(PostUpdate, fly.before(bevy::ui::UiSystems::Layout));
}
