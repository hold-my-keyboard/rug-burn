//! What is left of a sentry that was shot apart: gun, wheels, legs and the rest fly off as loose
//! parts. `vfx` draws them like the parts that cars lose.

use super::library::{ItemModel, ItemModels};
use super::sentry::{FILE, SCALE, SentryView, seat};
use crate::vehicles::LostPart;
use asset_gen::weapons::WeaponPose;
use bevy::prelude::*;
use core_sim::combat::{DamageSource, PartId, SENTRY_BLAST, SENTRY_HALF, Sentry};
use core_sim::fx::FxCue;
use core_sim::loadout::SecondaryWeapon;
use core_sim::vehicle::SlotId;
use render_rt::prelude::*;

/// Nodes that come off in one piece, together with what hangs on them and is not in this list, and
/// how fast they go outwards and upwards.
const PIECES: [(&str, f32, f32); 9] = [
    ("Ammo_0", 2.0, 17.0),
    ("Mast", 9.0, 26.0),
    ("Yaw", 12.0, 31.0),
    ("Pitch", 16.0, 36.0),
    ("Roll_L", 24.0, 15.0),
    ("Roll_R", 24.0, 15.0),
    ("Leg_FL", 21.0, 24.0),
    ("Leg_RR", 21.0, 24.0),
    ("Jack", 14.0, 22.0),
];
/// Turns everything a little out of the way it would fly by itself, so that it looks less tidy.
const ASKEW: f32 = 0.5;
/// How long a sentry is remembered when it is gone. The bang and its end come over the network
/// separately.
const REMEMBER: f32 = 0.5;

/// A sentry as it was in the last frame it was seen.
pub struct Standing {
    entity: Entity,
    owner: SlotId,
    at: Transform,
    pose: WeaponPose,
    gone_for: f32,
}

/// Throws the parts of sentries that blow up.
pub fn scatter(
    time: Res<Time>,
    mut cues: MessageReader<FxCue>,
    mut known: Local<Vec<Standing>>,
    sentries: Query<(Entity, &Sentry, &Transform, &SentryView)>,
    models: Res<ItemModels>,
    mut surfaces: Surfaces,
    mut lost: MessageWriter<LostPart>,
) {
    for cue in cues.read() {
        let FxCue::Explosion {
            source: DamageSource::Secondary(SecondaryWeapon::SentryTrailer),
            point,
            radius,
        } = cue
        else {
            continue;
        };
        // The small puff at the end of its time leaves nothing behind.
        if *radius < SENTRY_BLAST / 2.0 {
            continue;
        }
        let near = |s: &Standing| s.at.translation.distance(*point) < 2.0 * SENTRY_HALF.y;
        let (Some(n), Some(item)) = (known.iter().position(near), models.get(FILE)) else {
            continue;
        };
        let sentry = known.swap_remove(n);
        for piece in pieces(&item, &sentry.pose, &sentry.at) {
            let meshes = piece.parts.iter().filter_map(|(node, n, at)| {
                let part = &item.parts[*node][*n];
                Some((part.mesh()?, surfaces.get(part.surface), *at))
            });
            lost.write(LostPart {
                slot: sentry.owner,
                part: PartId::Secondary,
                meshes: meshes.collect(),
                transform: piece.transform,
                velocity: piece.velocity,
                spin: piece.velocity.cross(Vec3::Y) * 0.4 + Vec3::splat(3.0),
                half: piece.half,
                wheel: piece.wheel.then_some(piece.half.y),
            });
        }
    }
    let step = time.delta_secs();
    known.retain_mut(|s| {
        s.gone_for += step;
        s.gone_for < REMEMBER
    });
    for (entity, sentry, at, view) in &sentries {
        let now = Standing {
            entity,
            owner: sentry.owner,
            at: *at,
            pose: view.pose,
            gone_for: 0.0,
        };
        if let Some(n) = known.iter().position(|s| s.entity == entity) {
            known[n] = now;
        } else {
            known.push(now);
        }
    }
}

struct Piece {
    /// Node, number of the part in it, and its place relative to `transform`.
    parts: Vec<(usize, usize, Transform)>,
    /// The middle of the piece in the world, without scale.
    transform: Transform,
    half: Vec3,
    velocity: Vec3,
    wheel: bool,
}

/// Takes a sentry apart that stands at `at` in the pose `pose`.
fn pieces(item: &ItemModel, pose: &WeaponPose, at: &Transform) -> Vec<Piece> {
    let nodes = &item.model.data.nodes;
    let places: Vec<Transform> = (0..nodes.len())
        .map(|n| item.model.global(n, pose))
        .collect();
    // The piece each node belongs to. Parents come before their children.
    let mut roots: Vec<Option<usize>> = Vec::with_capacity(nodes.len());
    for (n, node) in nodes.iter().enumerate() {
        let own = PIECES.iter().any(|(name, ..)| *name == node.name);
        let inherited = node.parent.and_then(|p| roots[p]);
        roots.push(if own { Some(n) } else { inherited });
    }
    let model = *at * seat(item);
    let mut found = Vec::new();
    for (k, (name, out, up)) in PIECES.into_iter().enumerate() {
        let Some(root) = nodes.iter().position(|node| node.name == name) else {
            continue;
        };
        // Everything as it lies in the frame of the root.
        let to_root = places[root].to_matrix().inverse();
        let mut parts = Vec::new();
        let (mut lo, mut hi) = (Vec3::MAX, Vec3::MIN);
        for n in (root..nodes.len()).filter(|n| roots[*n] == Some(root)) {
            let place = Transform::from_matrix(to_root * places[n].to_matrix());
            for (p, part) in item.parts[n].iter().enumerate() {
                let (a, b) = part.bounds;
                for x in [a.x, b.x] {
                    for y in [a.y, b.y] {
                        for z in [a.z, b.z] {
                            let corner = place.transform_point(Vec3::new(x, y, z));
                            (lo, hi) = (lo.min(corner), hi.max(corner));
                        }
                    }
                }
                parts.push((n, p, place));
            }
        }
        if parts.is_empty() {
            continue;
        }
        let middle = (lo + hi) / 2.0;
        for (.., place) in &mut parts {
            place.translation = (place.translation - middle) * SCALE;
            place.scale *= SCALE;
        }
        let root = model * places[root];
        let transform = Transform {
            translation: root.transform_point(middle),
            rotation: root.rotation,
            scale: Vec3::ONE,
        };
        let away = (transform.translation - at.translation).with_y(0.0);
        // Those in the middle go wherever the golden angle sends them.
        let any = Quat::from_rotation_y(k as f32 * 2.4) * Vec3::X;
        let way = (away.normalize_or_zero() + any * ASKEW).normalize_or(any);
        found.push(Piece {
            parts,
            transform,
            half: (hi - lo) / 2.0 * SCALE,
            velocity: way * out + Vec3::Y * up,
            wheel: name.starts_with("Roll_"),
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::super::library::for_tests;
    use super::*;

    #[test]
    fn a_sentry_falls_apart_into_pieces_that_stay_where_they_were() {
        let item = for_tests(FILE);
        let at = Transform::from_xyz(40.0, 3.0, -20.0).with_rotation(Quat::from_rotation_y(0.7));
        let pose = WeaponPose {
            yaw: 0.8,
            pitch: 0.2,
            open: 1.0,
            ..default()
        };
        let pieces = pieces(&item, &pose, &at);
        assert_eq!(pieces.len(), PIECES.len());
        for piece in &pieces {
            let gap = piece.transform.translation - at.translation;
            // Everything is above the floor and near its old place.
            assert!(gap.y > 0.0 && gap.length() < 5.0, "{gap}");
            assert!(piece.half.min_element() > 0.02 && piece.half.max_element() < 3.0);
            assert!(piece.velocity.y > 10.0);
        }
        let wheels: Vec<_> = pieces.iter().filter(|p| p.wheel).collect();
        assert_eq!(wheels.len(), 2);
        for wheel in wheels {
            // Round, and standing on the ground.
            assert!((wheel.half.y - wheel.half.z).abs() < 0.03);
            let bottom = wheel.transform.translation.y - wheel.half.y - at.translation.y;
            assert!(bottom.abs() < 0.12, "{bottom}");
        }
    }

    #[test]
    fn nothing_of_the_trailer_is_lost_and_nothing_comes_twice() {
        let item = for_tests(FILE);
        let pieces = pieces(&item, &WeaponPose::default(), &Transform::IDENTITY);
        let mut seen: Vec<_> = pieces
            .iter()
            .flat_map(|p| p.parts.iter().map(|(node, part, _)| (*node, *part)))
            .collect();
        let count = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), count);
        let base = item.model.data.find("Base").unwrap();
        let all: usize = item.parts.iter().map(Vec::len).sum();
        assert_eq!(count + item.parts[base].len(), all);
    }
}
