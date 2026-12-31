//! The entities of a vehicle.
//!
//! ```text
//! entity with VehicleModel          moved by the simulation (or the garage)
//! └ VehicleVisual (root)            squashed when something heavy runs over it
//!   ├ chassis                       leans in corners
//!   │ ├ Body, Part_*, Turret ...    nodes of the body model
//!   │ ├ primary weapon              at its mount, scaled
//!   │ └ secondary weapon
//!   ├ Wheel_0 ...                   on the ground, do not lean with the body
//!   └ Belt_L, Belt_R
//! ```
//! Every node is an entity, and every material of a node is a child of it with the mesh.

use super::assets::{VehicleAssets, keys};
use super::damage::Wear;
use super::gear::link_pitch;
use super::lamps::{Lamps, spawn_lamps};
use super::model::{MeshGroup, ModelAsset, Role, is_paint};
use super::pose::{Motion, Ticks};
use super::shield::Shield;
use super::suspension::{headroom, inverse};
use super::wreck::Wreck;
use super::{VehicleModel, VehicleVisual};
use asset_gen::prelude::*;
use asset_gen::weapons::WeaponPose;
use bevy::prelude::*;
use client_base::cli::Args;
use core_sim::prelude::*;
use render_rt::prelude::*;
use std::sync::Arc;

/// Moves whole groups of a display model on top of their pose, for parts that drop in while somebody builds
/// a car. Put it next to the [`VehicleModel`].
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct PartOffsets {
    /// The body with the weapons on it, around the origin of the car.
    pub body: Transform,
    /// Every wheel around its own centre.
    pub wheels: Transform,
    /// Each weapon around its mount.
    pub primary: Transform,
    pub secondary: Transform,
}

/// On every entity a rig is made of. Only this module's systems write their transforms.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct RigPart;

/// All meshes of one vehicle.
#[derive(Component, Debug)]
pub struct Rig {
    pub loadout: Loadout,
    pub root: Entity,
    pub chassis: Entity,
    pub body: Instance,
    pub gear: Instance,
    pub primary: Instance,
    pub secondary: Instance,
    /// The damage it shows.
    pub wear: Wear,
    /// Entity where smoke comes out, once there was some.
    pub smoke: Option<Entity>,
    pub lamps: Lamps,
    pub shield: Shield,
    /// What the weapons are doing in this frame.
    pub gun_pose: WeaponPose,
    pub item_pose: WeaponPose,
}

impl Rig {
    pub fn instances(&self) -> [&Instance; 4] {
        [&self.body, &self.gear, &self.primary, &self.secondary]
    }

    /// Shows or hides the claw at the tip of a boom. While its line is out, the claw is at the far end of
    /// that, and whoever draws the line draws the claw there. Behind an item at the bow it stays hidden.
    pub fn show_claw(&mut self, commands: &mut Commands, shown: bool) {
        let shown = shown && !at_the_bow(&self.loadout);
        for index in 0..self.body.nodes.len() {
            if self.body.model.nodes[index].role == Role::Claw {
                self.body.show(commands, index, shown);
            }
        }
    }
}

/// One model in a rig.
#[derive(Debug)]
pub struct Instance {
    pub model: Arc<ModelAsset>,
    /// Where its origin is, relative to what it hangs on: the chassis, the turret of a tank for its
    /// gun, or the root for wheels.
    pub base: Transform,
    /// In the order of `model.nodes`.
    pub nodes: Vec<RigNode>,
    /// Shot off as a whole.
    pub gone: bool,
}

#[derive(Debug)]
pub struct RigNode {
    /// `None` for markers, which nobody can see.
    pub entity: Option<Entity>,
    pub visuals: Vec<RigVisual>,
    pub shown: bool,
    /// Which of the shapes of its groups it has.
    pub shape: usize,
}

/// One material of one node.
#[derive(Clone, Copy, Debug)]
pub struct RigVisual {
    pub entity: Entity,
    /// Index into the groups of the node.
    pub group: usize,
}

impl Instance {
    /// Every entity with a mesh.
    pub fn visuals(&self) -> impl Iterator<Item = Entity> + '_ {
        self.nodes.iter().flat_map(|n| &n.visuals).map(|v| v.entity)
    }

    /// Shows or hides node `index` with everything below it.
    pub fn show(&mut self, commands: &mut Commands, index: usize, shown: bool) {
        for i in index..self.nodes.len() {
            if !self.model.is_under(i, index) {
                continue;
            }
            let node = &mut self.nodes[i];
            if node.shown == shown {
                continue;
            }
            node.shown = shown;
            for visual in &node.visuals {
                commands.entity(visual.entity).queue(set_shown(shown));
            }
        }
    }

    /// Gives node `index` another of its shapes: crumpled, or a belt moved on.
    pub fn reshape(
        &mut self,
        index: usize,
        shape: usize,
        lods: &mut Query<&mut Lods, With<RigPart>>,
    ) {
        let node = &mut self.nodes[index];
        if node.shape == shape {
            return;
        }
        node.shape = shape;
        for visual in &node.visuals {
            let group = &self.model.nodes[index].groups[visual.group];
            // What does not have this shape keeps the one it has.
            let Some(meshes) = group.shapes.get(shape) else {
                continue;
            };
            if let Ok(mut lods) = lods.get_mut(visual.entity) {
                // The renderer swaps the mesh of the camera and of the rays together from here.
                lods.meshes.clone_from(meshes);
            }
        }
    }

    pub fn show_all(&mut self, commands: &mut Commands, shown: bool) {
        for index in 0..self.nodes.len() {
            if self.model.nodes[index].parent.is_none() {
                self.show(commands, index, shown);
            }
        }
    }
}

/// Picks the material for each surface of a vehicle. `None` hides the surface altogether.
pub type Skin<'a> = &'a mut dyn FnMut(Surface) -> Option<SurfaceHandle>;

/// The materials of a vehicle in its paint job.
pub fn painted<'a>(
    surfaces: &'a mut Surfaces,
    loadout: &'a Loadout,
) -> impl FnMut(Surface) -> Option<SurfaceHandle> + 'a {
    let size = loadout.shell.spec().size;
    move |surface| {
        Some(if is_paint(surface.kind) {
            surfaces.paint(surface, &loadout.paint, size)
        } else {
            surfaces.get(surface)
        })
    }
}

fn spawn_visual(
    commands: &mut Commands,
    parent: Entity,
    group: &MeshGroup,
    skin: Skin,
) -> Option<Entity> {
    let surface = skin(group.surface)?;
    let meshes = group.shapes.first().filter(|levels| !levels.is_empty())?;
    Some(
        commands
            .spawn((
                RigPart,
                ChildOf(parent),
                visual_lods(meshes.clone(), group.radius, &surface),
                group.local,
                PaintDamage::default(),
            ))
            .id(),
    )
}

fn spawn_instance(
    commands: &mut Commands,
    parent: Entity,
    model: &Arc<ModelAsset>,
    base: Transform,
    skin: Skin,
) -> Instance {
    let mut nodes: Vec<RigNode> = Vec::with_capacity(model.nodes.len());
    for (index, node) in model.nodes.iter().enumerate() {
        let empty = !(index..model.nodes.len())
            .any(|i| !model.nodes[i].groups.is_empty() && model.is_under(i, index));
        if empty {
            nodes.push(RigNode {
                entity: None,
                visuals: Vec::new(),
                shown: false,
                shape: 0,
            });
            continue;
        }
        let hangs_on = node.parent.and_then(|p| nodes[p].entity).unwrap_or(parent);
        let at = if node.parent.is_none() {
            base * node.rest
        } else {
            node.rest
        };
        let entity = commands
            .spawn((
                Name::new(node.name.clone()),
                RigPart,
                ChildOf(hangs_on),
                at,
                Visibility::default(),
            ))
            .id();
        let visuals = node
            .groups
            .iter()
            .enumerate()
            .filter_map(|(group, g)| {
                let entity = spawn_visual(commands, entity, g, skin)?;
                Some(RigVisual { entity, group })
            })
            .collect();
        nodes.push(RigNode {
            entity: Some(entity),
            visuals,
            shown: true,
            shape: 0,
        });
    }
    Instance {
        model: model.clone(),
        base,
        nodes,
        gone: false,
    }
}

/// Whether an item is bolted to the bow. It takes the place of forks and claws, which are there otherwise.
fn at_the_bow(loadout: &Loadout) -> bool {
    let shell = loadout.shell;
    loadout.secondary.mount(shell) == shell.spec().front_mount
}

/// Spawns everything a loadout shows under `owner`. All its models must be loaded.
pub fn spawn_rig(
    commands: &mut Commands,
    owner: Entity,
    loadout: &Loadout,
    assets: &VehicleAssets,
    skin: Skin,
) -> Option<Rig> {
    let spec = loadout.shell.spec();
    let [body, gear, primary, secondary] = keys(loadout).map(|key| assets.get(key));
    let (body, gear, primary, secondary) = (body?, gear?, primary?, secondary?);
    let root = commands
        .spawn((
            VehicleVisual,
            RigPart,
            ChildOf(owner),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    let chassis = commands
        .spawn((
            Name::new("Chassis"),
            RigPart,
            ChildOf(root),
            Transform::default(),
            Visibility::default(),
        ))
        .id();
    let on_mount =
        |at: Vec3| Transform::from_translation(at).with_scale(Vec3::splat(spec.mount_scale));
    let body = spawn_instance(commands, chassis, body, Transform::IDENTITY, skin);
    let gear = spawn_instance(commands, root, gear, Transform::IDENTITY, skin);
    // The turret of a tank carries its gun round.
    let turret = body
        .model
        .with_role(Role::Turret)
        .and_then(|i| Some((body.nodes[i].entity?, body.model.nodes[i].rest_global)));
    let gun = on_mount(spec.primary_mount);
    let primary = match turret {
        Some((carrier, at)) => {
            let base = Transform::from_translation(-at.translation) * gun;
            spawn_instance(commands, carrier, primary, base, skin)
        }
        None => spawn_instance(commands, chassis, primary, gun, skin),
    };
    let extra = on_mount(loadout.secondary.mount(loadout.shell));
    // An item in the place of the forks of a loader hangs on their carriage, so that it can be raised.
    let forks = body
        .model
        .with_role(Role::Forks)
        .filter(|_| at_the_bow(loadout));
    let carriage = forks.and_then(|i| {
        let carriage = body.model.nodes[i].parent?;
        let at = body.model.nodes[carriage].rest_global;
        Some((body.nodes[carriage].entity?, at))
    });
    let secondary = match carriage {
        Some((carrier, at)) => {
            spawn_instance(commands, carrier, secondary, inverse(&at) * extra, skin)
        }
        None => spawn_instance(commands, chassis, secondary, extra, skin),
    };
    let lamps = spawn_lamps(
        commands,
        loadout,
        chassis,
        &body,
        [&gear, &primary, &secondary],
    );
    let mut rig = Rig {
        loadout: loadout.clone(),
        root,
        chassis,
        body,
        gear,
        primary,
        secondary,
        wear: Wear::default(),
        smoke: None,
        lamps,
        shield: Shield::default(),
        gun_pose: WeaponPose::default(),
        item_pose: WeaponPose::default(),
    };
    if let Some(forks) = forks {
        rig.body.show(commands, forks, false);
    }
    rig.show_claw(commands, true);
    // Popped tyres wait in hiding.
    for index in 0..rig.gear.nodes.len() {
        if !rig.gear.model.gear_shows(index, false) {
            rig.gear.show(commands, index, false);
        }
    }
    Some(rig)
}

/// Gives every new or changed [`VehicleModel`] its rig. A change of paint only swaps materials, so
/// the paint shop is instant and the car keeps rolling.
pub fn build_rigs(
    mut commands: Commands,
    mut cars: Query<(
        Entity,
        &VehicleModel,
        Option<&mut Rig>,
        Has<Vehicle>,
        Has<Wreck>,
    )>,
    mut assets: ResMut<VehicleAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Surfaces,
    args: Option<Res<Args>>,
) {
    let scripted = args.is_some_and(|a| a.scripted());
    // No `Changed` filter: a build whose models are still loading must be looked at again.
    for (entity, model, rig, simulated, wrecked) in &mut cars {
        let wanted = &model.0;
        if scripted {
            assets.wait_for_loadout(wanted, &mut meshes);
        }
        if let Some(mut rig) = rig {
            if rig.loadout == *wanted {
                continue;
            }
            if keys(&rig.loadout) == keys(wanted) {
                repaint(&mut commands, &rig, wanted, &mut surfaces);
                rig.loadout = wanted.clone();
                continue;
            }
            if !assets.has_loadout(wanted) {
                // Keep showing the old build until the new one is there.
                assets.request_loadout(wanted);
                continue;
            }
            commands.entity(rig.root).despawn();
        } else if !assets.has_loadout(wanted) {
            assets.request_loadout(wanted);
            continue;
        }
        let mut paint = painted(&mut surfaces, wanted);
        // The blast has taken the panes out of a wreck.
        let mut skin = |surface: Surface| {
            let burst = wrecked && surface.kind == SurfaceKind::WindowGlass;
            if burst { None } else { paint(surface) }
        };
        if let Some(rig) = spawn_rig(&mut commands, entity, wanted, &assets, &mut skin) {
            let link = rig.gear.model.gear.as_ref().and_then(link_pitch);
            let headroom = Some(headroom(wanted.shell));
            let mut car = commands.entity(entity);
            car.insert(rig).insert_if_new(Motion::default()).queue(
                move |mut car: EntityWorldMut| {
                    if let Some(mut motion) = car.get_mut::<Motion>() {
                        (motion.link, motion.headroom) = (link, headroom);
                    }
                },
            );
            if simulated {
                car.insert_if_new(Ticks::default());
            }
        }
    }
}

fn repaint(commands: &mut Commands, rig: &Rig, wanted: &Loadout, surfaces: &mut Surfaces) {
    let mut skin = painted(surfaces, wanted);
    for instance in rig.instances() {
        for (node, asset) in instance.nodes.iter().zip(&instance.model.nodes) {
            for visual in &node.visuals {
                let surface = asset.groups[visual.group].surface;
                if let Some(handle) = skin(surface).filter(|_| is_paint(surface.kind)) {
                    commands.entity(visual.entity).insert(coat(&handle));
                }
            }
        }
    }
}
