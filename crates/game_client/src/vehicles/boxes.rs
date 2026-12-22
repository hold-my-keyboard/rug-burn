//! The box version of every model: what is shown while a Blender file is missing or broken, so the
//! game always runs. Built from the shell table, with the same node names as the real files, so
//! damage, lights and animation work on it unchanged.

use asset_gen::mesh::{MeshData, lathe, rounded_box};
use asset_gen::model::{ModelData, ModelNode, ModelPrimitive};
use asset_gen::surface::{Surface, SurfaceKind};
use bevy::prelude::*;
use core_sim::loadout::{PrimaryWeapon, SecondaryWeapon};
use core_sim::shells::{HullBox, Shell, VehicleClass};
use std::f32::consts::FRAC_PI_2;

/// How far the fork carriage of a loader climbs at full lift, in units.
const FORK_TRAVEL: f32 = 1.6;

pub(super) struct Builder(pub(super) ModelData);

impl Builder {
    pub(super) fn node(&mut self, name: &str, parent: Option<usize>, at: Vec3) -> usize {
        self.0.nodes.push(ModelNode {
            name: name.into(),
            parent,
            transform: Transform::from_translation(at),
            lods: vec![Vec::new()],
        });
        self.0.nodes.len() - 1
    }

    pub(super) fn add(&mut self, node: usize, mesh: MeshData, kind: SurfaceKind) {
        self.0.nodes[node].lods[0].push(ModelPrimitive {
            mesh,
            surface: Surface::new(kind),
        });
    }

    /// A rounded box of `half` size around `center`, in the space of `node`.
    pub(super) fn block(&mut self, node: usize, center: Vec3, half: Vec3, kind: SurfaceKind) {
        let radius = half.min_element() * 0.4;
        let mesh = rounded_box(half, radius, 3).transformed(Transform::from_translation(center));
        self.add(node, mesh, kind);
    }

    /// A round bar along `Z`.
    pub(super) fn rod(
        &mut self,
        node: usize,
        center: Vec3,
        radius: f32,
        length: f32,
        kind: SurfaceKind,
    ) {
        let half = length / 2.0;
        let profile = [
            Vec2::new(0.02, -half),
            Vec2::new(radius, -half),
            Vec2::new(radius, half),
            Vec2::new(0.02, half),
        ];
        let turn = Quat::from_rotation_x(FRAC_PI_2);
        let mesh = lathe(&profile, 16)
            .transformed(Transform::from_translation(center).with_rotation(turn));
        self.add(node, mesh, kind);
    }
}

/// The body style of a shell as plain blocks.
pub fn box_vehicle(shell: Shell) -> ModelData {
    let spec = shell.spec();
    let mut b = Builder(ModelData::default());
    let body = b.node("Body", None, Vec3::ZERO);
    let tank = spec.class == VehicleClass::Tank;
    let loader = shell == Shell::Forkful;
    let skip_for_turret = usize::from(tank);
    let main: Vec<&HullBox> = spec
        .hull
        .iter()
        .take(spec.hull.len() - skip_for_turret)
        .collect();
    for hull in &main {
        b.block(body, hull.center, hull.half, SurfaceKind::BodyPaint);
    }
    // The cab: a dark band of glass around the topmost box.
    let height = |h: &HullBox| h.center.y + h.half.y;
    let cab = main
        .iter()
        .filter(|_| !tank)
        .max_by(|a, c| height(a).total_cmp(&height(c)));
    if let Some(cab) = cab {
        let glass = Vec3::new(cab.half.x + 0.02, cab.half.y * 0.38, cab.half.z * 0.72);
        let at = cab.center + Vec3::Y * cab.half.y * 0.2;
        b.block(body, at, glass, SurfaceKind::WindowTint);
    }
    let lens = Vec3::new(0.2, 0.13, 0.05);
    for at in spec.headlights {
        b.block(body, at, lens, SurfaceKind::HeadlightLens);
    }
    for at in spec.taillights {
        b.block(body, at, lens, SurfaceKind::TaillightLens);
    }
    for at in spec.exhausts {
        b.rod(body, *at, 0.14, 0.5, SurfaceKind::Gunmetal);
    }
    // The ring the weapon stands on.
    let ring = lathe(
        &[
            Vec2::new(0.02, 0.0),
            Vec2::new(0.5 * spec.mount_scale, 0.0),
            Vec2::new(0.5 * spec.mount_scale, 0.12),
            Vec2::new(0.02, 0.12),
        ],
        20,
    );
    if !tank {
        b.add(
            body,
            ring.transformed(Transform::from_translation(
                spec.primary_mount - Vec3::Y * 0.04,
            )),
            SurfaceKind::Gunmetal,
        );
    }

    add_parts(&mut b, shell);
    if tank {
        add_turret(&mut b, shell);
    }
    if loader {
        add_fork(&mut b, shell);
    }
    b.0
}

fn add_parts(b: &mut Builder, shell: Shell) {
    let spec = shell.spec();
    let low = spec.hull[0];
    let width = (low.half.x * 2.0).min(spec.size.x * 0.8);

    let bumper = b.node("Part_FrontBumper", None, spec.front_mount);
    b.block(
        bumper,
        Vec3::ZERO,
        Vec3::new(width * 0.5, 0.2, 0.2),
        SurfaceKind::BlackPlastic,
    );
    let bumper = b.node("Part_RearBumper", None, spec.rear_mount);
    b.block(
        bumper,
        Vec3::ZERO,
        Vec3::new(width * 0.5, 0.2, 0.2),
        SurfaceKind::BlackPlastic,
    );

    let top = low.center.y + low.half.y;
    let hood_at = Vec3::new(0.0, top + 0.03, low.center.z - low.half.z * 0.45);
    let hood = b.node("Part_Hood", None, hood_at);
    b.block(
        hood,
        Vec3::ZERO,
        Vec3::new(low.half.x * 0.7, 0.05, low.half.z * 0.42),
        SurfaceKind::TrimPaint,
    );

    let roof_y = spec
        .hull
        .iter()
        .map(|h| h.center.y + h.half.y)
        .fold(0.0, f32::max);
    let wing_at = Vec3::new(0.0, roof_y + 0.35, low.center.z + low.half.z * 0.75);
    let wing = b.node("Part_Topside", None, wing_at);
    b.block(
        wing,
        Vec3::ZERO,
        Vec3::new(low.half.x * 0.85, 0.05, 0.3),
        SurfaceKind::TrimPaint,
    );
    for side in [-1.0, 1.0] {
        b.block(
            wing,
            Vec3::new(side * low.half.x * 0.55, -0.2, 0.0),
            Vec3::new(0.05, 0.2, 0.08),
            SurfaceKind::BlackPlastic,
        );
    }

    for (name, side) in [("Part_SideLeft", -1.0), ("Part_SideRight", 1.0)] {
        let at = Vec3::new(
            side * (low.half.x + 0.03),
            low.center.y - 0.05,
            low.center.z,
        );
        let skirt = b.node(name, None, at);
        b.block(
            skirt,
            Vec3::ZERO,
            Vec3::new(0.04, low.half.y * 0.5, low.half.z * 0.5),
            SurfaceKind::TrimPaint,
        );
    }
}

/// Ring, two cheeks and a bustle round a slot for the gun, as the model contract asks.
fn add_turret(b: &mut Builder, shell: Shell) {
    let spec = shell.spec();
    let s = spec.mount_scale;
    let turret = b.node("Turret", None, spec.primary_mount);
    let slot = 1.1 * s;
    let hull = spec.hull[spec.hull.len() - 1];
    let wide = hull.half.x;
    let cheek = (wide - slot / 2.0) / 2.0;
    let height = 0.32 * s;
    for side in [-1.0, 1.0] {
        let x = side * (slot / 2.0 + cheek);
        b.block(
            turret,
            Vec3::new(x, height * 0.5, 0.0),
            Vec3::new(cheek, height * 0.5 + 0.1, hull.half.z * 0.7),
            SurfaceKind::BodyPaint,
        );
    }
    b.block(
        turret,
        Vec3::new(0.0, height * 0.4, hull.half.z * 0.7 - 0.2),
        Vec3::new(wide * 0.9, height * 0.5 + 0.05, hull.half.z * 0.3),
        SurfaceKind::BodyPaint,
    );
    let ring = lathe(
        &[
            Vec2::new(0.02, -0.15),
            Vec2::new(0.65 * s, -0.15),
            Vec2::new(0.65 * s, 0.05),
            Vec2::new(0.02, 0.05),
        ],
        20,
    );
    b.add(turret, ring, SurfaceKind::Gunmetal);
}

fn add_fork(b: &mut Builder, shell: Shell) {
    let spec = shell.spec();
    let mast = spec.hull[spec.hull.len() - 1];
    let low = Vec3::new(0.0, 0.55, mast.center.z - mast.half.z - 0.18);
    let carriage = b.node("Lift", None, low);
    b.node("Lift_Open", None, low + Vec3::Y * FORK_TRAVEL);
    b.block(
        carriage,
        Vec3::ZERO,
        Vec3::new(1.0, 0.3, 0.1),
        SurfaceKind::ZincAlloy,
    );
    let forks = b.node("Forks", Some(carriage), Vec3::new(0.0, -0.25, -0.85));
    for side in [-0.55, 0.55] {
        b.block(
            forks,
            Vec3::X * side,
            Vec3::new(0.12, 0.05, 0.9),
            SurfaceKind::ZincAlloy,
        );
    }
}

/// A weapon as plain blocks, with the nodes of the weapon contract: `Base` on the mount, `Yaw`,
/// `Pitch`, `Recoil` and one `Muzzle_0`. Racks get `Ammo_n` blocks.
pub fn box_primary(weapon: PrimaryWeapon) -> ModelData {
    let mut b = Builder(ModelData::default());
    let base = b.node("Base", None, Vec3::ZERO);
    let ring = lathe(
        &[
            Vec2::new(0.02, 0.0),
            Vec2::new(0.5, 0.0),
            Vec2::new(0.5, 0.1),
            Vec2::new(0.02, 0.1),
        ],
        20,
    );
    b.add(base, ring, SurfaceKind::Gunmetal);
    let yaw = b.node("Yaw", Some(base), Vec3::new(0.0, 0.1, 0.0));
    b.block(
        yaw,
        Vec3::new(0.0, 0.22, 0.0),
        Vec3::new(0.38, 0.2, 0.45),
        SurfaceKind::Gunmetal,
    );
    let pitch = b.node("Pitch", Some(yaw), Vec3::new(0.0, 0.4, 0.0));
    let recoil = b.node("Recoil", Some(pitch), Vec3::ZERO);
    let (radius, length, kind) = match weapon {
        PrimaryWeapon::NailGatling => (0.16, 1.5, SurfaceKind::BrushedSteel),
        PrimaryWeapon::Mortar => (0.26, 1.4, SurfaceKind::Gunmetal),
        PrimaryWeapon::RailZapper => (0.1, 1.9, SurfaceKind::Copper),
        PrimaryWeapon::Torch => (0.12, 1.0, SurfaceKind::HotMetal),
        PrimaryWeapon::SawLauncher => (0.2, 1.1, SurfaceKind::ZincAlloy),
    };
    b.rod(
        recoil,
        Vec3::new(0.0, 0.0, -length / 2.0),
        radius,
        length,
        kind,
    );
    b.node("Muzzle_0", Some(pitch), Vec3::new(0.0, 0.0, -length - 0.05));
    b.0
}

/// The tactical item as a block, facing out of the car.
pub fn box_secondary(weapon: SecondaryWeapon) -> ModelData {
    let mut b = Builder(ModelData::default());
    let base = b.node("Base", None, Vec3::ZERO);
    let (half, kind) = match weapon {
        SecondaryWeapon::HomingMissiles => (Vec3::new(0.5, 0.2, 0.6), SurfaceKind::Gunmetal),
        SecondaryWeapon::CapMines => (Vec3::new(0.35, 0.18, 0.3), SurfaceKind::BlackPlastic),
        SecondaryWeapon::GlueDispenser => (Vec3::new(0.3, 0.3, 0.3), SurfaceKind::ColorPlastic),
        SecondaryWeapon::OilDispenser => (Vec3::new(0.3, 0.3, 0.3), SurfaceKind::BrushedSteel),
        SecondaryWeapon::EmpShock => (Vec3::new(0.25, 0.45, 0.25), SurfaceKind::Copper),
        SecondaryWeapon::RamPlow => (Vec3::new(1.2, 0.3, 0.12), SurfaceKind::ZincAlloy),
        SecondaryWeapon::SentryTrailer => (Vec3::new(0.7, 0.35, 1.0), SurfaceKind::Gunmetal),
    };
    b.block(base, Vec3::new(0.0, half.y, 0.0), half, kind);
    if weapon == SecondaryWeapon::HomingMissiles {
        for n in 0..4u8 {
            let node = b.node(&format!("Ammo_{n}"), Some(base), Vec3::ZERO);
            let x = (f32::from(n) - 1.5) * 0.24;
            b.rod(
                node,
                Vec3::new(x, 0.52, 0.0),
                0.08,
                0.9,
                SurfaceKind::ColorPlastic,
            );
        }
    }
    b.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use core_sim::combat::PartId;

    #[test]
    fn every_box_car_has_the_nodes_the_contract_asks_for() {
        for shell in Shell::ALL {
            let model = box_vehicle(shell);
            let names: Vec<_> = model.nodes.iter().map(|n| n.name.as_str()).collect();
            assert!(names.contains(&"Body"), "{shell:?}");
            for part in PartId::ALL {
                if let Some(name) = part.node_name() {
                    assert!(names.contains(&name), "{shell:?} lacks {name}");
                }
            }
            assert_eq!(
                names.contains(&"Turret"),
                shell.class() == VehicleClass::Tank
            );
            assert_eq!(names.contains(&"Lift"), shell == Shell::Forkful);
        }
    }

    #[test]
    fn box_cars_fit_their_size_box() {
        for shell in Shell::ALL {
            let spec = shell.spec();
            let model = box_vehicle(shell);
            let (lo, hi) = model.bounds().unwrap();
            let slack = 0.6;
            assert!(hi.x - lo.x <= spec.size.x + slack, "{shell:?} too wide");
            assert!(hi.z - lo.z <= spec.size.z + slack, "{shell:?} too long");
            assert!(hi.y <= spec.size.y + slack, "{shell:?} too tall: {}", hi.y);
            assert!(lo.y >= -0.05, "{shell:?} below ground: {}", lo.y);
        }
    }

    #[test]
    fn box_weapons_have_a_muzzle_and_a_pitch_pivot() {
        for weapon in PrimaryWeapon::ALL {
            let model = box_primary(weapon);
            for name in ["Base", "Yaw", "Pitch", "Recoil", "Muzzle_0"] {
                assert!(model.find(name).is_some(), "{weapon:?} lacks {name}");
            }
        }
        assert!(
            box_secondary(SecondaryWeapon::HomingMissiles)
                .find("Ammo_3")
                .is_some()
        );
    }
}
