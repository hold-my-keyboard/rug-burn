//! Loads every model once and hands out shared handles.
//!
//! Twelve cars of the same shell use the same meshes. Reading and preparing a model happens on a
//! worker thread; only moving the finished meshes into the asset store happens on the main thread.
//! A file that is missing or broken is replaced by its box version, so the game always runs.

use super::bake::ModelKind;
use super::boxes::{box_primary, box_secondary, box_vehicle};
use super::gear;
use super::model::{LoadedModel, ModelAsset, SharedShapes};
use asset_gen::model::{ModelData, load_glb};
use asset_gen::tactical;
use asset_gen::wheels::{RimStyle, rim_style};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::tasks::futures_lite::future;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on};
use client_base::state::LoadPhase;
use core_sim::prelude::*;
use std::sync::Arc;

/// Something that is loaded once and shared by every vehicle that uses it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModelKey {
    /// The body style, from `assets/models/vehicles/<slug>.glb`.
    Shell(Shell),
    /// Wheels, tracks or hover pads that fit a shell with this drivetrain.
    Gear(Shell, Drivetrain, RimStyle),
    Primary(PrimaryWeapon),
    /// A tactical item, made to measure for a shell where that makes a difference.
    Secondary(SecondaryWeapon, Option<Shell>),
}

impl ModelKey {
    /// The key of an item on a shell. Only plows are made to measure, all others are shared.
    pub fn item(item: SecondaryWeapon, shell: Shell) -> Self {
        Self::Secondary(item, (item == SecondaryWeapon::RamPlow).then_some(shell))
    }

    /// Where the file lives, relative to `assets/models`. `None` for models made in code.
    pub fn file(self) -> Option<String> {
        match self {
            Self::Shell(shell) => Some(format!("vehicles/{}.glb", shell.slug())),
            Self::Primary(weapon) => Some(format!("weapons/{}.glb", weapon.slug())),
            Self::Secondary(item, shell) => {
                let slug = shell.map_or(item.slug(), |shell| tactical::slug(item, shell));
                Some(format!("weapons/{slug}.glb"))
            }
            Self::Gear(..) => None,
        }
    }

    fn label(self) -> String {
        match self {
            Self::Shell(shell) => format!("shell {}", shell.slug()),
            Self::Gear(shell, drivetrain, _) => format!("gear {} {drivetrain:?}", shell.slug()),
            Self::Primary(weapon) => format!("weapon {}", weapon.slug()),
            Self::Secondary(item, _) => format!("item {}", item.slug()),
        }
    }

    /// What kind of model it is, and the box version for a missing or broken file.
    fn boxes(self) -> Option<(ModelKind, ModelData)> {
        Some(match self {
            Self::Shell(shell) => (ModelKind::Body, box_vehicle(shell)),
            Self::Primary(weapon) => (ModelKind::Weapon(weapon.slug()), box_primary(weapon)),
            Self::Secondary(item, _) => (ModelKind::Weapon(item.slug()), box_secondary(item)),
            Self::Gear(..) => return None,
        })
    }
}

/// Everything one loadout shows.
pub fn keys(loadout: &Loadout) -> [ModelKey; 4] {
    let rims = rim_style(loadout.shell, &loadout.paint);
    [
        ModelKey::Shell(loadout.shell),
        ModelKey::Gear(loadout.shell, loadout.drivetrain, rims),
        ModelKey::Primary(loadout.primary),
        ModelKey::item(loadout.secondary, loadout.shell),
    ]
}

/// Levels of detail every mesh of a vehicle model has (`docs/ART.md`: LOD0 to LOD3).
const LEVELS: usize = 4;
/// Finished models handed to the graphics card per frame. Uploading everything at once would freeze the
/// picture for a moment.
const PER_FRAME: usize = 2;

enum Entry {
    Loading(Task<LoadedModel>),
    Ready(Arc<ModelAsset>),
}

/// How far loading has come, for the loading screen.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    pub ready: usize,
    pub total: usize,
}

impl Progress {
    /// Nothing that was asked for is still on its way.
    pub fn done(self) -> bool {
        self.ready >= self.total
    }
}

/// Every vehicle, weapon and wheel model the game has asked for.
#[derive(Resource, Default)]
pub struct VehicleAssets {
    entries: HashMap<ModelKey, Entry>,
    /// Tyres and rims that several cars have in common.
    shapes: SharedShapes,
}

impl VehicleAssets {
    /// Starts loading a model, if nobody has yet.
    pub fn request(&mut self, key: ModelKey) {
        if self.entries.contains_key(&key) {
            return;
        }
        let pool = AsyncComputeTaskPool::get_or_init(Default::default);
        self.entries
            .insert(key, Entry::Loading(pool.spawn(async move { load(key) })));
    }

    /// Everything one loadout shows.
    pub fn request_loadout(&mut self, loadout: &Loadout) {
        for key in keys(loadout) {
            self.request(key);
        }
    }

    /// Stops everything until the models of a loadout are there. For scripted runs, whose pictures must
    /// not depend on how fast this computer is.
    pub fn wait_for_loadout(&mut self, loadout: &Loadout, meshes: &mut Assets<Mesh>) {
        self.request_loadout(loadout);
        for key in keys(loadout) {
            if let Some(entry) = self.entries.get_mut(&key)
                && let Entry::Loading(task) = entry
            {
                let loaded = block_on(task);
                *entry = finished(key, loaded, meshes, &mut self.shapes);
            }
        }
    }

    /// What a match with bots needs: every body style, every weapon and the stock wheels of each shell.
    /// Call it from the loading screen and watch [`progress`](Self::progress).
    pub fn request_all(&mut self) {
        for shell in Shell::ALL {
            self.request_loadout(&Loadout::stock(shell));
        }
        for weapon in PrimaryWeapon::ALL {
            self.request(ModelKey::Primary(weapon));
        }
        for item in SecondaryWeapon::ALL {
            for shell in Shell::ALL.into_iter().filter(|s| item.fits(*s)) {
                self.request(ModelKey::item(item, shell));
            }
        }
    }

    pub fn get(&self, key: ModelKey) -> Option<&Arc<ModelAsset>> {
        match self.entries.get(&key)? {
            Entry::Ready(model) => Some(model),
            Entry::Loading(_) => None,
        }
    }

    /// Whether everything one loadout shows is loaded.
    pub fn has_loadout(&self, loadout: &Loadout) -> bool {
        keys(loadout).into_iter().all(|key| self.get(key).is_some())
    }

    pub fn progress(&self) -> Progress {
        Progress {
            ready: self
                .entries
                .values()
                .filter(|e| matches!(e, Entry::Ready(_)))
                .count(),
            total: self.entries.len(),
        }
    }
}

/// Reads a model, or builds its box version. Runs on a worker thread.
fn load(key: ModelKey) -> LoadedModel {
    if let ModelKey::Gear(shell, drivetrain, rims) = key {
        return gear::load(shell, drivetrain, rims);
    }
    let (Some(file), Some((kind, boxes))) = (key.file(), key.boxes()) else {
        return LoadedModel::default();
    };
    let boxes = || {
        let mut data = boxes;
        asset_gen::simplify::complete_model(&mut data, LEVELS);
        LoadedModel::from_data(data, true, kind)
    };
    let path = asset_gen::assets_dir().join("models").join(&file);
    if !path.exists() {
        info!("no model {file} yet, showing boxes for {}", key.label());
        return boxes();
    }
    match load_glb(&path) {
        Ok(mut data) if data.nodes.iter().any(|n| !n.lods.is_empty()) => {
            if let ModelKey::Secondary(item, Some(shell)) = key {
                tactical::fit(&mut data, item, shell);
            }
            // Files that bring fewer levels than the renderer wants get the rest made here.
            asset_gen::simplify::complete_model(&mut data, LEVELS);
            LoadedModel::from_data(data, false, kind)
        }
        Ok(_) => {
            error!("{}: the model has no meshes, showing boxes", path.display());
            boxes()
        }
        Err(error) => {
            error!("{error}: showing boxes for {}", key.label());
            boxes()
        }
    }
}

fn finished(
    key: ModelKey,
    loaded: LoadedModel,
    meshes: &mut Assets<Mesh>,
    shapes: &mut SharedShapes,
) -> Entry {
    let model = loaded.finish(meshes, shapes);
    debug!(
        "{}: {} triangles{}",
        key.label(),
        model.triangles,
        if model.fallback { ", boxes" } else { "" }
    );
    Entry::Ready(Arc::new(model))
}

fn collect_finished(mut assets: ResMut<VehicleAssets>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut room = PER_FRAME;
    let VehicleAssets { entries, shapes } = &mut *assets;
    for (key, entry) in entries {
        if room == 0 {
            break;
        }
        let Entry::Loading(task) = entry else {
            continue;
        };
        if let Some(loaded) = block_on(future::poll_once(task)) {
            *entry = finished(*key, loaded, &mut meshes, shapes);
            room -= 1;
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<VehicleAssets>()
        .add_systems(
            OnEnter(LoadPhase::Assets),
            |mut assets: ResMut<VehicleAssets>| {
                assets.request_all();
            },
        )
        .add_systems(First, collect_finished);
}
