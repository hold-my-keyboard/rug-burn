//! What hits do to a vehicle: crumpled panels, parts that go missing, flat tyres, and the places
//! where smoke and flames come out.

use super::model::{ModelAsset, Role};
use super::pose::Motion;
use super::rig::{Instance, Rig, RigPart, Skin, painted};
use super::suspension::inverse;
use super::wreck::Wreck;
use bevy::prelude::*;
use core_sim::prelude::*;
use render_rt::prelude::*;

/// Panels in worse condition than this are crumpled.
const DENTED: f32 = 0.6;
/// The body itself crumples when the whole vehicle is this far gone.
const BODY_DENTED: f32 = 0.55;
/// Share of the hit points below which the motor smokes.
const SMOKES: f32 = 0.5;
/// Share below which flames come out of it.
const BURNS: f32 = 0.18;
/// Share below which soot settles on the car.
const SOOTY: f32 = 0.5;

/// A part has come off. Holds everything needed to throw it around; it is already gone from the car.
#[derive(Message, Clone, Debug)]
pub struct LostPart {
    pub slot: SlotId,
    pub part: PartId,
    /// Everything the part consists of, relative to `transform`.
    pub meshes: Vec<(Handle<Mesh>, SurfaceHandle, Transform)>,
    /// Where the middle of the part was in the world.
    pub transform: Transform,
    pub velocity: Vec3,
    /// Radians/s around the world axes.
    pub spin: Vec3,
    /// Half size of a box around the part, for physics.
    pub half: Vec3,
    /// Radius when it is a wheel that can roll away.
    pub wheel: Option<f32>,
}

/// A place on a vehicle or a wreck where smoke comes out. Follow its `GlobalTransform`.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct SmokeEmitter {
    /// 0 = nothing, 1 = thick and black.
    pub smoke: f32,
    /// Open flames, 0..1.
    pub fire: f32,
    /// Size of the opening, in units.
    pub radius: f32,
}

/// Which wheel of the gear a hub carries.
fn hub_wheels(spec: &ShellSpec, hub: PartId) -> impl Iterator<Item = usize> + '_ {
    spec.wheels
        .iter()
        .enumerate()
        .filter(move |(_, w)| PartId::hub_at(w.pos) == hub)
        .map(|(i, _)| i)
}

/// Node of the gear model that carries wheel `index`.
fn wheel_node(model: &ModelAsset, index: usize) -> Option<usize> {
    model.with_role(Role::Wheel(index as u8))
}

/// A tank keeps its belt when one of its many road wheels is shot off.
fn loses_wheels(spec: &ShellSpec) -> bool {
    matches!(spec.drive, DriveKind::Wheeled | DriveKind::Mecanum)
}

/// Swaps panels for their crumpled version, takes lost parts off, puts repaired ones back.
pub fn wear(
    mut commands: Commands,
    mut cars: Query<(
        &mut Rig,
        Option<&Parts>,
        Option<&Health>,
        Option<&Status>,
        Option<&SecondaryState>,
        Has<Wreck>,
    )>,
    mut lods: Query<&mut Lods, With<RigPart>>,
    mut paint: Query<&mut PaintDamage, With<RigPart>>,
) {
    let fresh = Parts::default();
    for (mut rig, parts, health, status, item, wrecked) in &mut cars {
        let parts = parts.unwrap_or(&fresh);
        let whole = health.map_or(1.0, Health::share);
        let popped = status.map_or(0, |s| s.popped);
        let wanted = Wear {
            parts: *parts,
            body_dented: wrecked || whole < BODY_DENTED,
            popped: if wrecked { u16::MAX } else { popped },
            // A trailer that was dropped stands on its own legs now.
            trailer_dropped: rig.loadout.secondary == SecondaryWeapon::SentryTrailer
                && item.is_some_and(|s| s.ammo == 0),
            paint: if wrecked {
                BURNT
            } else {
                battered(parts, whole)
            },
        };
        if rig.wear == wanted {
            continue;
        }
        let rig = &mut *rig;
        let repaint = rig.wear.paint != wanted.paint;
        rig.wear = wanted;
        if repaint {
            for visual in rig.instances().iter().flat_map(|i| i.visuals()) {
                if let Ok(mut now) = paint.get_mut(visual) {
                    *now = wanted.paint;
                }
            }
        }
        let spec = rig.loadout.shell.spec();

        let body = rig.body.model.clone();
        for (i, node) in body.nodes.iter().enumerate() {
            let dented = match node.role {
                Role::Part(part) => {
                    rig.body.show(&mut commands, i, !parts.is_lost(part));
                    wrecked || parts.get(part) < DENTED
                }
                Role::Body | Role::Turret => wanted.body_dented,
                _ => continue,
            };
            rig.body.reshape(i, usize::from(dented), &mut lods);
        }
        let no_item = parts.is_lost(PartId::Secondary) || wanted.trailer_dropped;
        for (gone, weapon) in [
            (parts.is_lost(PartId::Primary), &mut rig.primary),
            (no_item, &mut rig.secondary),
        ] {
            if weapon.gone != gone {
                weapon.gone = gone;
                weapon.show_all(&mut commands, !gone);
            }
        }
        if !loses_wheels(spec) {
            continue;
        }
        for hub in PartId::ALL.into_iter().filter(|p| p.is_hub()) {
            for wheel in hub_wheels(spec, hub) {
                let Some(root) = wheel_node(&rig.gear.model, wheel) else {
                    continue;
                };
                let gone = parts.is_lost(hub);
                let flat = popped & (1 << wheel) != 0;
                let model = rig.gear.model.clone();
                rig.gear.show(&mut commands, root, !gone);
                for i in (0..model.nodes.len()).filter(|i| *i != root) {
                    if model.is_under(i, root) {
                        let shown = model.gear_shows(i, flat) && !gone;
                        rig.gear.show(&mut commands, i, shown);
                    }
                }
            }
        }
    }
}

/// The damage a rig shows right now.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Wear {
    parts: Parts,
    pub body_dented: bool,
    popped: u16,
    trailer_dropped: bool,
    paint: PaintDamage,
}

impl Wear {
    /// A bit for every flat tyre.
    pub fn popped(&self) -> u16 {
        self.popped
    }
}

/// The paint of a wreck.
const BURNT: PaintDamage = PaintDamage {
    front: 1.0,
    rear: 1.0,
    left: 1.0,
    right: 1.0,
    top: 1.0,
    soot: 1.0,
};
/// Steps of damage the paint can show. Smaller changes are not worth touching every mesh of the car.
const PAINT_STEPS: f32 = 15.0;

/// How the paint looks: each side like the parts on it, with some of the state of the whole car.
fn battered(parts: &Parts, whole: f32) -> PaintDamage {
    let all = (1.0 - whole) * 0.55;
    let side = |ids: &[PartId]| {
        let hurt: f32 = ids.iter().map(|p| 1.0 - parts.get(*p)).sum();
        let hurt = hurt / ids.len() as f32;
        ((hurt.max(all) + all * 0.3).min(1.0) * PAINT_STEPS).round() / PAINT_STEPS
    };
    let soot = ((SOOTY - whole) / SOOTY).clamp(0.0, 1.0) * 0.5;
    PaintDamage {
        front: side(&[PartId::FrontBumper, PartId::Hood]),
        rear: side(&[PartId::RearBumper]),
        left: side(&[PartId::SideLeft]),
        right: side(&[PartId::SideRight]),
        top: side(&[PartId::Topside, PartId::Hood]),
        soot: (soot * PAINT_STEPS).round() / PAINT_STEPS,
    }
}

/// Turns the news that a part came off into something that can fly.
pub fn throw_parts(
    mut cues: MessageReader<FxCue>,
    cars: Query<(&Vehicle, &Rig, &Motion)>,
    places: Query<&GlobalTransform, With<RigPart>>,
    looks: Query<(&Mesh3d, &GlobalTransform), With<RigPart>>,
    mut surfaces: Surfaces,
    mut lost: MessageWriter<LostPart>,
) {
    for cue in cues.read() {
        let FxCue::PartLost {
            slot,
            part,
            velocity,
            ..
        } = cue
        else {
            continue;
        };
        let Some((_, rig, motion)) = cars.iter().find(|(v, ..)| v.slot == *slot) else {
            continue;
        };
        let mut skin = painted(&mut surfaces, &rig.loadout);
        for (instance, root) in pieces_of(rig, *part) {
            if let Some(piece) = piece(instance, root, &places, &looks, &mut skin) {
                lost.write(piece.thrown(*slot, *part, motion.velocity, *velocity));
            }
        }
    }
}

/// The nodes that make up a part of the vehicle.
fn pieces_of(rig: &Rig, part: PartId) -> Vec<(&Instance, usize)> {
    let roots = |instance: &'_ Instance| {
        (0..instance.model.nodes.len())
            .filter(|i| instance.model.nodes[*i].parent.is_none())
            .collect::<Vec<_>>()
    };
    match part {
        PartId::Primary => roots(&rig.primary)
            .into_iter()
            .map(|i| (&rig.primary, i))
            .collect(),
        PartId::Secondary => roots(&rig.secondary)
            .into_iter()
            .map(|i| (&rig.secondary, i))
            .collect(),
        hub if hub.is_hub() => {
            let spec = rig.loadout.shell.spec();
            if !loses_wheels(spec) {
                return Vec::new();
            }
            hub_wheels(spec, hub)
                .filter_map(|w| Some((&rig.gear, wheel_node(&rig.gear.model, w)?)))
                .collect()
        }
        _ => rig
            .body
            .model
            .with_role(Role::Part(part))
            .map(|i| (&rig.body, i))
            .into_iter()
            .collect(),
    }
}

/// Something that came off, seen from the middle of its own box.
struct Piece {
    meshes: Vec<(Handle<Mesh>, SurfaceHandle, Transform)>,
    transform: Transform,
    half: Vec3,
    /// It is a wheel.
    round: bool,
}

impl Piece {
    /// It flies the way it was ripped off, with the motion of the car on top.
    fn thrown(self, slot: SlotId, part: PartId, car: Vec3, velocity: Vec3) -> LostPart {
        LostPart {
            slot,
            part,
            meshes: self.meshes,
            transform: self.transform,
            velocity: car + velocity,
            spin: velocity.cross(Vec3::Y) * 0.25 + Vec3::splat(2.0),
            half: self.half,
            wheel: self.round.then_some(self.half.y),
        }
    }
}

/// A fresh wreck loses some of what was still on it. It has to have been on the screen for a frame,
/// so that everything on it has a place.
pub fn shed(
    mut wrecks: Query<(&mut Wreck, &mut Parts, &Rig, &Motion), Without<Vehicle>>,
    places: Query<&GlobalTransform, With<RigPart>>,
    looks: Query<(&Mesh3d, &GlobalTransform), With<RigPart>>,
    mut surfaces: Surfaces,
    mut lost: MessageWriter<LostPart>,
) {
    for (mut wreck, mut parts, rig, motion) in &mut wrecks {
        if wreck.sheds.is_empty() || motion.clock <= 0.0 {
            continue;
        }
        let mut skin = painted(&mut surfaces, &rig.loadout);
        for (part, velocity) in std::mem::take(&mut wreck.sheds) {
            for (instance, root) in pieces_of(rig, part) {
                if let Some(piece) = piece(instance, root, &places, &looks, &mut skin) {
                    lost.write(piece.thrown(wreck.slot, part, motion.velocity, velocity));
                }
            }
            parts.lose(part);
        }
    }
}

/// Collects what the camera sees of a node and everything below it.
fn piece(
    instance: &Instance,
    root: usize,
    places: &Query<&GlobalTransform, With<RigPart>>,
    looks: &Query<(&Mesh3d, &GlobalTransform), With<RigPart>>,
    skin: Skin,
) -> Option<Piece> {
    let model = &instance.model;
    let at = places.get(instance.nodes[root].entity?).ok()?;
    let shown = || {
        (root..instance.nodes.len())
            .filter(|i| instance.nodes[*i].shown && model.is_under(*i, root))
    };
    let to_root = inverse(&model.nodes[root].rest_global);
    let corners = shown()
        .filter(|i| !model.nodes[*i].groups.is_empty())
        .flat_map(|i| {
            let node = &model.nodes[i];
            let place = to_root * node.rest_global;
            let (lo, hi) = node.bounds;
            [
                Vec3::ZERO,
                Vec3::X,
                Vec3::Y,
                Vec3::Z,
                Vec3::new(1.0, 1.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 1.0, 1.0),
                Vec3::ONE,
            ]
            .map(|side| place.transform_point(lo + (hi - lo) * side))
        });
    let (lo, hi) = corners.fold((Vec3::MAX, Vec3::MIN), |(lo, hi), p| (lo.min(p), hi.max(p)));
    if lo.x > hi.x {
        return None;
    }
    let middle = at.compute_transform() * Transform::from_translation((lo + hi) / 2.0);
    let to_middle = middle.compute_affine().inverse();
    let mut meshes = Vec::new();
    for i in shown() {
        for visual in &instance.nodes[i].visuals {
            let surface = model.nodes[i].groups[visual.group].surface;
            let (Ok((mesh, place)), Some(handle)) = (looks.get(visual.entity), skin(surface))
            else {
                continue;
            };
            let local = Transform::from_matrix(Mat4::from(to_middle * place.affine()));
            meshes.push((mesh.0.clone(), handle, local));
        }
    }
    (!meshes.is_empty()).then(|| Piece {
        meshes,
        transform: middle,
        half: ((hi - lo) / 2.0 * at.scale()).max(Vec3::splat(0.08)),
        round: matches!(model.nodes[root].role, Role::Wheel(_)),
    })
}

/// Keeps a smoke emitter on the motor of every vehicle that is badly hurt or on fire.
pub fn smoke(
    mut commands: Commands,
    mut cars: Query<(&mut Rig, Option<&Health>, Option<&Status>, Option<&Wreck>)>,
    mut emitters: Query<&mut SmokeEmitter>,
) {
    for (mut rig, health, status, wreck) in &mut cars {
        let left = health.map_or(1.0, Health::share);
        let burning = status.map_or(0.0, |s| s.burning);
        let hurt = ((SMOKES - left) / SMOKES).clamp(0.0, 1.0);
        let fire = ((BURNS - left) / BURNS)
            .clamp(0.0, 1.0)
            .max((burning * 2.0).min(1.0));
        let fire = wreck.map_or(fire, Wreck::fire);
        let wanted = SmokeEmitter {
            smoke: hurt.max(fire * 0.7),
            fire,
            radius: rig.loadout.shell.spec().size.x * 0.18,
        };
        match rig.smoke {
            Some(emitter) => {
                if let Ok(mut now) = emitters.get_mut(emitter) {
                    now.set_if_neq(wanted);
                }
            }
            None if wanted.smoke > 0.0 => {
                let emitter = commands
                    .spawn((
                        RigPart,
                        wanted,
                        ChildOf(rig.chassis),
                        Transform::from_translation(motor(&rig.body.model, rig.loadout.shell)),
                    ))
                    .id();
                rig.smoke = Some(emitter);
            }
            None => {}
        }
    }
}

/// Where the motor is: under the hood, or the middle of the deck.
fn motor(model: &ModelAsset, shell: Shell) -> Vec3 {
    let hood = model.with_role(Role::Part(PartId::Hood));
    hood.map_or_else(
        || {
            let size = shell.spec().size;
            Vec3::new(0.0, size.y * 0.6, -size.z * 0.25)
        },
        |i| model.nodes[i].rest_global.translation,
    )
}
