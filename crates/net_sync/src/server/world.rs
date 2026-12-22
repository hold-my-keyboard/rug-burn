//! Tells the clients about loose things: where the props are that somebody pushed, and which pickup
//! pads are empty.
//!
//! While a prop moves, its place is sent often and may get lost. The place where it comes to rest is
//! sent once and must arrive, so all rooms end up the same.

use super::handshake::Accepted;
use super::{Publish, serving};
use crate::protocol::messages::*;
use crate::protocol::props::*;
use crate::traffic::Traffic;
use avian3d::prelude::*;
use bevy::prelude::*;
use core_sim::arena::PropHome;
use core_sim::prelude::*;
use lightyear::prelude::*;

/// Moving props go out every this many ticks: 15 times a second.
const PROP_TICKS: u32 = 4;
/// Most moving props in one message. The ones that are furthest from where the clients think they
/// are go first, the others wait for the next one.
const MOVING_PROPS: usize = 28;
/// A prop has moved when it is this far from the last place that was sent.
const MOVED: f32 = 0.12;
const TURNED: f32 = 0.04;
/// Slower than this is lying still.
const REST_SPEED: f32 = 0.4;
const REST_SPIN: f32 = 0.12;
/// A pickup that somebody took a moment longer or shorter ago is no news.
const PAD_SLACK: f32 = 1.5;

/// What the clients know about a prop.
#[derive(Component, Clone, Copy, Debug)]
struct ToldProp {
    news: PropNews,
    /// It has left the place where every copy of the game puts it.
    touched: bool,
}

/// What the clients know about a pad.
#[derive(Component, Clone, Copy, Debug)]
struct ToldPad {
    empty: bool,
    cooldown: f32,
}

/// Messages for the next packet.
#[derive(Resource, Default)]
struct Outbox {
    moving: Option<WorldDelta>,
    settled: Vec<WorldDelta>,
}

type Prop<'a> = (
    Entity,
    &'a PropId,
    &'a Position,
    &'a Rotation,
    Option<&'a LinearVelocity>,
    Option<&'a AngularVelocity>,
    Option<&'a PropHome>,
    Option<&'a mut ToldProp>,
);

fn news_of(
    position: &Position,
    rotation: &Rotation,
    velocity: Option<&LinearVelocity>,
    spin: Option<&AngularVelocity>,
    home: Option<&PropHome>,
) -> PropNews {
    if home.is_some_and(|h| h.returns_in > 0.0) {
        return PropNews::Gone;
    }
    let velocity = velocity.map_or(Vec3::ZERO, |v| v.0);
    let spin = spin.map_or(Vec3::ZERO, |s| s.0);
    let pose = PropPose {
        position: position.0,
        rotation: rotation.0,
        velocity,
    };
    if velocity.length() < REST_SPEED && spin.length() < REST_SPIN {
        PropNews::Resting(PropPose {
            velocity: Vec3::ZERO,
            ..pose
        })
    } else {
        PropNews::Moving(pose)
    }
}

/// How far two poses are apart, turning included. Below 1 nobody has to know.
fn distance(a: &PropPose, b: &PropPose) -> f32 {
    a.position.distance(b.position) / MOVED + a.rotation.angle_between(b.rotation) / TURNED
}

fn props(
    mut commands: Commands,
    tick: Res<LocalTimeline>,
    mut props: Query<Prop>,
    mut outbox: ResMut<Outbox>,
) {
    let tick = tick.tick().0;
    let send_moving = tick.is_multiple_of(PROP_TICKS);
    let mut settled = Vec::new();
    let mut moving = Vec::new();
    for (entity, id, position, rotation, velocity, spin, home, told) in &mut props {
        let now = news_of(position, rotation, velocity, spin, home);
        let Some(mut told) = told else {
            // The clients begin with everything whole and in its place. What is not, like a marble
            // that waits for its turn, is news in the next tick.
            let tidy = home.map_or(now, |home| {
                PropNews::Resting(PropPose {
                    position: home.position,
                    rotation: home.rotation,
                    velocity: Vec3::ZERO,
                })
            });
            commands.entity(entity).insert(ToldProp {
                news: tidy,
                touched: false,
            });
            continue;
        };
        match (&told.news, &now) {
            (PropNews::Gone, PropNews::Gone) => {}
            // Dozing off and waking up in the same place is not worth a word.
            (PropNews::Resting(a), PropNews::Resting(b) | PropNews::Moving(b))
                if distance(a, b) < 1.0 => {}
            (_, PropNews::Gone | PropNews::Resting(_)) => {
                settled.push((*id, now));
                told.news = now;
                told.touched = true;
            }
            (PropNews::Gone, PropNews::Moving(_)) => moving.push((f32::MAX, entity, *id, now)),
            (PropNews::Resting(a) | PropNews::Moving(a), PropNews::Moving(b)) => {
                let off = distance(a, b);
                if send_moving && off > 1.0 {
                    moving.push((off, entity, *id, now));
                }
            }
        }
    }
    for chunk in settled.chunks(MAX_PROPS) {
        outbox
            .settled
            .push(message(tick, chunk.to_vec(), Vec::new()));
    }
    if send_moving && !moving.is_empty() {
        moving.sort_by(|a, b| b.0.total_cmp(&a.0));
        moving.truncate(MOVING_PROPS);
        for (_, entity, _, now) in &moving {
            if let Ok((.., Some(mut told))) = props.get_mut(*entity) {
                told.news = *now;
                told.touched = true;
            }
        }
        let list = moving.into_iter().map(|(_, _, id, now)| (id, now));
        outbox.moving = Some(message(tick, list.collect(), Vec::new()));
    }
}

fn message(tick: u32, props: Vec<(PropId, PropNews)>, pads: Vec<PadState>) -> WorldDelta {
    WorldDelta {
        bytes: encode(&Delta { tick, props, pads }),
    }
}

fn pads(
    mut commands: Commands,
    tick: Res<LocalTimeline>,
    mut pads: Query<(Entity, &Pickup, Option<&mut ToldPad>)>,
    mut outbox: ResMut<Outbox>,
) {
    let mut changed = Vec::new();
    for (entity, pickup, told) in &mut pads {
        let Some(mut told) = told else {
            commands.entity(entity).insert(ToldPad {
                empty: pickup.cooldown > 0.0,
                cooldown: pickup.cooldown,
            });
            continue;
        };
        told.cooldown = (told.cooldown - TICK).max(0.0);
        // The clients never bring a pickup back by themselves, so that is always news.
        let empty = pickup.cooldown > 0.0;
        if told.empty != empty || (told.cooldown - pickup.cooldown).abs() > PAD_SLACK {
            *told = ToldPad {
                empty,
                cooldown: pickup.cooldown,
            };
            changed.push(PadState {
                pad: pickup.pad,
                cooldown: pickup.cooldown,
            });
        }
    }
    if !changed.is_empty() {
        outbox
            .settled
            .push(message(tick.tick().0, Vec::new(), changed));
    }
}

/// Somebody who comes later finds the room as it is and not as it was.
fn catch_up(
    tick: Res<LocalTimeline>,
    mut newcomers: Query<&mut MessageSender<WorldDelta>, Added<Accepted>>,
    props: Query<(&PropId, &ToldProp)>,
    pads: Query<&Pickup>,
) {
    for mut link in &mut newcomers {
        let touched: Vec<_> = props
            .iter()
            .filter(|(_, told)| told.touched)
            .map(|(id, told)| (*id, told.news))
            .collect();
        for chunk in touched.chunks(MAX_PROPS) {
            let delta = message(tick.tick().0, chunk.to_vec(), Vec::new());
            link.send::<LobbyChannel>(delta);
        }
        let empty: Vec<_> = pads
            .iter()
            .filter(|pad| pad.cooldown > 0.0)
            .map(|pad| PadState {
                pad: pad.pad,
                cooldown: pad.cooldown,
            })
            .collect();
        if !empty.is_empty() {
            link.send::<LobbyChannel>(message(tick.tick().0, Vec::new(), empty));
        }
    }
}

fn send(
    mut outbox: ResMut<Outbox>,
    mut links: Query<(&Traffic, &mut MessageSender<WorldDelta>), With<Accepted>>,
) {
    let Outbox { moving, settled } = std::mem::take(&mut *outbox);
    for (traffic, mut link) in &mut links {
        for delta in &settled {
            link.send::<LobbyChannel>(delta.clone());
        }
        // Without it a toy flies on by its speed until the next one gets through.
        if let Some(delta) = &moving
            && traffic.has_room_for(delta.bytes.len())
        {
            link.send::<FastChannel>(delta.clone());
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Outbox>()
        .add_systems(FixedPostUpdate, (props, pads).in_set(Publish::State))
        .add_systems(
            PostUpdate,
            (send, catch_up)
                .chain()
                .before(MessageSystems::Send)
                .run_if(serving),
        );
}
