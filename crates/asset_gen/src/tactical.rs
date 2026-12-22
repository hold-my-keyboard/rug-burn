//! Fits the tactical items to the car that carries them.
//!
//! Racks, dispensers, the coil tower and the trailer are the same model on every shell, only scaled
//! by the shell's `mount_scale`. A ram plow has to cover the whole front and to end just above the
//! floor, so there are three of them, and the blade slides up or down on its rails by the last bit.
//!
//! [`mounted`] does it all. Whoever loads files on their own takes the name from [`slug`] and calls
//! [`fit`] on the loaded model.

use crate::assets_dir;
use crate::model::{ModelData, load_glb};
use crate::weapons::WeaponModel;
use core_sim::loadout::SecondaryWeapon;
use core_sim::shells::Shell;

/// One of the plows of `tools/blender/weapons/ram_plow.py`, built for this body width and height of
/// the front mount above the floor. Units at scale 1.
struct Plow {
    slug: &'static str,
    width: f32,
    mount: f32,
}

const PLOWS: [Plow; 3] = [
    Plow {
        slug: "ram_plow",
        width: 3.15,
        mount: 0.76,
    },
    Plow {
        slug: "ram_plow_wide",
        width: 4.25,
        mount: 1.15,
    },
    Plow {
        slug: "ram_plow_tall",
        width: 4.15,
        mount: 1.70,
    },
];

/// A wrong height shows more than a wrong width.
const HEIGHT_WEIGHT: f32 = 1.6;
/// How far the rails let the blade slide either way.
const RAIL_TRAVEL: f32 = 0.3;

/// The plow for a shell and how far its blade has to move up, at scale 1.
fn plow(shell: Shell) -> (&'static Plow, f32) {
    let spec = shell.spec();
    let width = spec.size.x / spec.mount_scale;
    let mount = spec.front_mount.y / spec.mount_scale;
    let misfit = |p: &Plow| (p.width - width).abs() + HEIGHT_WEIGHT * (p.mount - mount).abs();
    let best = PLOWS
        .iter()
        .min_by(|a, b| misfit(a).total_cmp(&misfit(b)))
        .unwrap_or(&PLOWS[0]);
    let lift = (best.mount - mount).clamp(-RAIL_TRAVEL, RAIL_TRAVEL);
    (best, lift)
}

/// File in `assets/models/weapons`, without the ending, that this shell carries.
pub fn slug(item: SecondaryWeapon, shell: Shell) -> &'static str {
    match item {
        SecondaryWeapon::RamPlow => plow(shell).0.slug,
        _ => item.slug(),
    }
}

/// The last adjustment of a model loaded from [`slug`]. Does nothing for most items.
pub fn fit(data: &mut ModelData, item: SecondaryWeapon, shell: Shell) {
    if item != SecondaryWeapon::RamPlow {
        return;
    }
    if let Some(blade) = data.find("Blade") {
        data.nodes[blade].transform.translation.y += plow(shell).1;
    }
}

/// An item ready to be bolted on: draw it at [`SecondaryWeapon::mount`], scaled by `mount_scale`.
pub fn mounted(item: SecondaryWeapon, shell: Shell) -> Result<WeaponModel, String> {
    let slug = slug(item, shell);
    let path = assets_dir()
        .join("models/weapons")
        .join(format!("{slug}.glb"));
    let mut data = load_glb(path)?;
    fit(&mut data, item, shell);
    Ok(WeaponModel::from_data(item.slug(), data))
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::prelude::*;
    use core_sim::loadout::SecondaryWeapon as Item;

    /// World positions of the vertices of `node` and everything below it, on the car.
    fn vertices(model: &WeaponModel, node: Option<&str>, mount: Transform) -> Vec<Vec3> {
        let data = &model.data;
        let root = node.map(|name| data.find(name).unwrap());
        let below = |mut index: usize| {
            loop {
                if Some(index) == root {
                    return true;
                }
                match data.nodes[index].parent {
                    Some(parent) => index = parent,
                    None => return root.is_none(),
                }
            }
        };
        (0..data.nodes.len())
            .filter(|i| below(*i))
            .flat_map(|i| {
                let at = mount * data.global(i);
                data.nodes[i]
                    .lods
                    .first()
                    .into_iter()
                    .flatten()
                    .flat_map(move |p| p.mesh.positions.iter().map(move |v| at.transform_point(*v)))
            })
            .collect()
    }

    fn on_car(item: Item, shell: Shell) -> (WeaponModel, Transform) {
        let model = mounted(item, shell).unwrap_or_else(|e| panic!("{item:?} on {shell:?}: {e}"));
        let mount = Transform::from_translation(item.mount(shell))
            .with_scale(Vec3::splat(shell.spec().mount_scale));
        (model, mount)
    }

    #[test]
    fn a_plow_covers_the_front_and_clears_the_floor() {
        for shell in Shell::ALL {
            let (model, mount) = on_car(Item::RamPlow, shell);
            let blade = vertices(&model, Some("Blade"), mount);
            let low = blade.iter().map(|v| v.y).fold(f32::INFINITY, f32::min);
            let wide = 2.0 * blade.iter().map(|v| v.x).fold(0.0, f32::max);
            assert!(
                (0.08..0.45).contains(&low),
                "{shell:?}: blade ends at {low}"
            );
            let share = wide / shell.spec().size.x;
            assert!((0.88..1.15).contains(&share), "{shell:?}: covers {share}");
        }
    }

    #[test]
    fn a_plow_stays_clear_of_the_steering_wheels() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let (model, mount) = on_car(Item::RamPlow, shell);
            let blade = vertices(&model, Some("Blade"), mount);
            for wheel in spec.wheels {
                // The front corner of a tyre swings forward by its half width at full lock.
                let lock = (spec.steer_degrees * wheel.steer.abs()).to_radians();
                let front = wheel.pos.z - wheel.radius - wheel.width / 2.0 * lock.min(1.0).sin();
                let near = |v: &&Vec3| {
                    (v.x.abs() - wheel.pos.x.abs()).abs() < wheel.width / 2.0
                        && v.y < wheel.pos.y + wheel.radius
                };
                let back = blade
                    .iter()
                    .filter(near)
                    .map(|v| v.z)
                    .fold(f32::MIN, f32::max);
                assert!(
                    back < front,
                    "{shell:?}: the blade reaches back to {back}, a tyre forward to {front}"
                );
            }
        }
    }

    #[test]
    fn nothing_scrapes_over_the_floor() {
        for item in Item::ALL {
            for shell in Shell::ALL.into_iter().filter(|s| item.fits(*s)) {
                let (model, mount) = on_car(item, shell);
                let low = vertices(&model, None, mount)
                    .iter()
                    .map(|v| v.y)
                    .fold(f32::INFINITY, f32::min);
                // The trailer stands on its own wheels.
                let limit = if item == Item::SentryTrailer {
                    -0.06
                } else {
                    0.05
                };
                assert!(low > limit, "{item:?} on {shell:?} ends at {low}");
            }
        }
    }

    #[test]
    fn items_keep_the_art_contract() {
        for item in Item::ALL {
            let shell = Shell::ALL.into_iter().find(|s| item.fits(*s)).unwrap();
            let (model, _) = on_car(item, shell);
            let data = &model.data;
            for name in ["Base", "Muzzle_0"] {
                assert!(data.find(name).is_some(), "{item:?} has no {name}");
            }
            for node in &data.nodes {
                let Some(moving) = node
                    .name
                    .strip_suffix("_Open")
                    .or(node.name.strip_suffix("_Low"))
                else {
                    continue;
                };
                let of = data.find(moving);
                assert!(
                    of.is_some_and(|i| data.nodes[i].parent == node.parent),
                    "{item:?}: {} belongs to nothing",
                    node.name
                );
            }
            let rounds = data
                .nodes
                .iter()
                .filter(|n| n.name.starts_with("Ammo_"))
                .count();
            if rounds > 0 {
                assert_eq!(rounds, usize::from(item.spec().ammo), "{item:?}");
            }
        }
    }
}
