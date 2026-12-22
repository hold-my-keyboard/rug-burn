//! Turns [`Surface`]s into materials.
//!
//! Everything visible is spawned as `(visual(mesh, &surfaces.get(surface)), Transform)`. Callers
//! never touch materials directly, so the shaders behind a surface can change freely. What single
//! instances add on top (damage, lamps that switch) are the components in [`crate::materials::state`].

use crate::materials::recipe::{
    self, coat_gloss, mean_glow, paint_gloss, paint_metallic, paint_roughness, paint_uniform,
};
use crate::materials::state::{GLOW_STEPS, NORMAL_STEP};
use crate::materials::textures::{
    SetKey, TextureShelf, dress_paint, dress_toy, dress_twin, set_of,
};
use crate::materials::toy::{Family, ToyMaterial};
use asset_gen::prelude::*;
use asset_gen::textures::required_surfaces;
use bevy::ecs::system::SystemParam;
use bevy::mesh::MeshTag;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use core_sim::loadout::PaintJob;
use room_solari::prelude::{RaytracingMaterial3d, RaytracingMesh3d};

/// Paint jobs kept although nothing wears them. The garage makes a new one with every slider move.
const SPARE_PAINT: usize = 32;

/// A ready material: the detailed one for the camera and a plain twin for ray hits.
#[derive(Clone, Debug)]
pub struct SurfaceHandle {
    pub toy: Handle<ToyMaterial>,
    pub twin: Handle<StandardMaterial>,
    pub surface: Surface,
}

impl SurfaceHandle {
    /// Whether an entity or somebody else still holds it, besides the library.
    fn in_use(&self) -> bool {
        match &self.toy {
            Handle::Strong(shared) => std::sync::Arc::strong_count(shared) > 1,
            Handle::Uuid(..) => true,
        }
    }
}

type PaintKey = (SurfaceKind, PaintJob, [u32; 3]);

/// Every material made so far. The same surface always gives the same handle.
#[derive(Resource, Default)]
pub struct SurfaceLibrary {
    surfaces: HashMap<Surface, SurfaceHandle>,
    paint: HashMap<PaintKey, SurfaceHandle>,
    lamps: HashMap<(Surface, usize), Handle<StandardMaterial>>,
    pub(crate) textures: TextureShelf,
}

impl SurfaceLibrary {
    /// Texture sets that are finished and all that were asked for, for a loading screen. Equal
    /// numbers mean everything asked for so far looks its best.
    pub fn progress(&self) -> (usize, usize) {
        self.textures.progress()
    }

    /// Texture sets still on their way.
    pub fn pending(&self) -> usize {
        let (done, all) = self.progress();
        all - done
    }

    /// Asks for every texture set there is and for the sticker sheet, so that nothing has to arrive
    /// during a match. For a loading screen: it may go when [`Self::pending`] is 0.
    pub fn request_all(&mut self) {
        for surface in required_surfaces() {
            self.textures.ask(surface);
        }
        self.textures.ask_stickers();
    }

    /// What rays see of a lamp at one of the [`GLOW_STEPS`].
    pub(crate) fn lamp(
        &mut self,
        surface: Surface,
        step: usize,
        twins: &mut Assets<StandardMaterial>,
    ) -> Handle<StandardMaterial> {
        if step == NORMAL_STEP
            && let Some(normal) = self.surfaces.get(&surface)
        {
            return normal.twin.clone();
        }
        self.lamps
            .entry((surface, step))
            .or_insert_with(|| twins.add(lamp_twin(surface, GLOW_STEPS[step])))
            .clone()
    }

    /// Gives a finished texture set to every material that waited for it.
    pub(crate) fn dress(
        &mut self,
        key: SetKey,
        toys: &mut Assets<ToyMaterial>,
        twins: &mut Assets<StandardMaterial>,
    ) {
        let Some(images) = self.textures.ready(key) else {
            return;
        };
        for handle in self.surfaces.values() {
            if set_of(handle.surface) != key {
                continue;
            }
            if let Some(mut toy) = toys.get_mut(&handle.toy) {
                dress_toy(&mut toy, handle.surface, images);
            }
            if let Some(mut twin) = twins.get_mut(&handle.twin) {
                dress_twin(&mut twin, handle.surface, images);
            }
        }
    }

    /// Tells every paint job the direction towards the sun.
    pub(crate) fn show_sun(&self, sun: Vec3, toys: &mut Assets<ToyMaterial>) {
        let sun = sun.extend(0.0);
        for handle in self.paint.values() {
            if toys.get(&handle.toy).is_some_and(|t| t.uniform.sun != sun)
                && let Some(mut toy) = toys.get_mut(&handle.toy)
            {
                toy.uniform.sun = sun;
            }
        }
    }

    /// Gives the finished sticker sheet to every paint job made without it.
    pub(crate) fn dress_paint(&self, sheet: &Handle<Image>, toys: &mut Assets<ToyMaterial>) {
        for handle in self.paint.values() {
            if let Some(mut toy) = toys.get_mut(&handle.toy) {
                dress_paint(&mut toy, sheet);
            }
        }
    }
}

/// The way for systems to get materials.
#[derive(SystemParam)]
pub struct Surfaces<'w> {
    library: ResMut<'w, SurfaceLibrary>,
    toys: ResMut<'w, Assets<ToyMaterial>>,
    twins: ResMut<'w, Assets<StandardMaterial>>,
}

impl Surfaces<'_> {
    pub fn get(&mut self, surface: impl Into<Surface>) -> SurfaceHandle {
        let surface = surface.into();
        if let Some(known) = self.library.surfaces.get(&surface) {
            return known.clone();
        }
        let (family, uniform) = recipe::uniform(surface);
        let mut toy = ToyMaterial::plain(family, uniform);
        let mut twin = standard_material(surface);
        if let Some(images) = self.library.textures.ask(surface) {
            dress_toy(&mut toy, surface, images);
            dress_twin(&mut twin, surface, images);
        }
        let handle = SurfaceHandle {
            toy: self.toys.add(toy),
            twin: self.twins.add(twin),
            surface,
        };
        self.library.surfaces.insert(surface, handle.clone());
        handle
    }

    /// Makes materials ahead of time, so their textures are ready when a match starts. See
    /// [`SurfaceLibrary::progress`].
    pub fn preload(&mut self, surfaces: impl IntoIterator<Item = impl Into<Surface>>) {
        for surface in surfaces {
            self.get(surface);
        }
    }

    /// The paint-shop material of one vehicle. `kind` is `BodyPaint` or `TrimPaint`; other kinds
    /// fall through to [`get`](Self::get). `size` is the body box the stripes and stickers are laid
    /// out on; the mesh must be in body space, with its origin on the ground under the middle and
    /// -Z forward.
    pub fn paint(&mut self, kind: Surface, job: &PaintJob, size: Vec3) -> SurfaceHandle {
        let color = match kind.kind {
            SurfaceKind::BodyPaint => job.base,
            SurfaceKind::TrimPaint => job.accent,
            _ => return self.get(kind),
        };
        let key = (kind.kind, *job, size.to_array().map(f32::to_bits));
        if let Some(known) = self.library.paint.get(&key) {
            return known.clone();
        }
        if self.library.paint.len() >= SPARE_PAINT {
            self.library.paint.retain(|_, handle| handle.in_use());
        }
        let surface = Surface::tinted(kind.kind, color);
        let mut toy = ToyMaterial::plain(Family::Paint, paint_uniform(kind.kind, job, size));
        if let Some(sheet) = self.library.textures.ask_stickers() {
            dress_paint(&mut toy, sheet);
        }
        let mut twin = standard_material(surface);
        twin.perceptual_roughness = paint_roughness(job);
        twin.metallic = paint_metallic(job);
        twin.clearcoat = f32::from(job.clearcoat) / 255.0;
        twin.clearcoat_perceptual_roughness = paint_gloss(job);
        let handle = SurfaceHandle {
            toy: self.toys.add(toy),
            twin: self.twins.add(twin),
            surface,
        };
        self.library.paint.insert(key, handle.clone());
        handle
    }
}

fn standard_material(surface: Surface) -> StandardMaterial {
    let look = look(surface);
    // One number for two things: glass lets rays pass straight, thin plastic and cloth scatter them.
    let (clear, milky) = match look.class {
        MaterialClass::Glass => (look.thickness, 0.0),
        _ => (0.0, look.thickness),
    };
    let color = match surface.kind {
        SurfaceKind::SodaLiquid => puddle(look.color),
        _ => look.color,
    };
    StandardMaterial {
        base_color: color.into(),
        perceptual_roughness: look.roughness,
        metallic: look.metallic,
        reflectance: look.reflectance,
        clearcoat: look.clearcoat,
        clearcoat_perceptual_roughness: coat_gloss(surface.kind),
        specular_transmission: clear,
        diffuse_transmission: milky,
        emissive: look.color * (look.emission * mean_glow(surface.kind)),
        ..default()
    }
}

/// What is left of the light from a wooden floor under the middle of a puddle: the same sum as
/// `liquid` in `clear.wesl`, for a look straight down.
fn puddle(tint: LinearRgba) -> LinearRgba {
    const FLOOR: Vec3 = Vec3::new(0.50, 0.36, 0.22);
    const SWALLOWED: Vec3 = Vec3::new(0.046, 0.022, 0.012);
    /// Down to the floor and back up, in centimetres.
    const WAY: f32 = 0.7;
    let tint = Vec3::new(tint.red, tint.green, tint.blue);
    let left = (-SWALLOWED / tint.max(Vec3::splat(0.0002)) * WAY).exp();
    let color = FLOOR * left + tint * 0.5;
    LinearRgba::rgb(color.x, color.y, color.z)
}

/// Brightness and colour of hot metal, the same curve as `heat_color` in `glow.wesl`.
fn heat(t: f32) -> LinearRgba {
    let rise = |lo: f32, hi: f32| {
        let x = ((t - lo) / (hi - lo)).clamp(0.0, 1.0);
        x * x * (3.0 - 2.0 * x)
    };
    let bright = 0.06 + 0.94 * t * t;
    LinearRgba::rgb(
        rise(0.02, 0.45) * bright,
        rise(0.25, 1.0) * 0.62 * bright,
        rise(0.65, 1.35) * 0.38 * bright,
    )
}

fn lamp_twin(surface: Surface, glow: f32) -> StandardMaterial {
    let nits = look(surface).emission;
    let mut twin = standard_material(surface);
    if surface.kind == SurfaceKind::HotMetal {
        twin.emissive = heat(glow) * nits;
        twin.base_color = Color::linear_rgb(0.27, 0.25, 0.23);
    } else {
        twin.emissive *= glow;
    }
    twin
}

/// Which surface an entity shows. Part of [`visual`]; it is how damage and glow find the right bits.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
#[require(MeshTag)]
pub struct SurfaceOf(pub Surface);

/// Components that show a mesh in the raster passes and in the ray-traced scene.
/// The mesh must come from [`MeshData::mesh`].
pub fn visual(mesh: Handle<Mesh>, surface: &SurfaceHandle) -> impl Bundle + use<> {
    (
        Mesh3d(mesh.clone()),
        RaytracingMesh3d(mesh),
        MeshMaterial3d(surface.toy.clone()),
        RaytracingMaterial3d(surface.twin.clone()),
        SurfaceOf(surface.surface),
    )
}

/// The material half of [`visual`]. Insert it on an entity that has a visual to change its material.
pub fn coat(surface: &SurfaceHandle) -> impl Bundle + use<> {
    (
        MeshMaterial3d(surface.toy.clone()),
        RaytracingMaterial3d(surface.twin.clone()),
        SurfaceOf(surface.surface),
    )
}

/// Shows or hides a visual for the camera and for rays:
/// `commands.entity(part).queue(set_shown(false))`. `Visibility` alone would leave the shadow and the
/// reflection of a hidden thing in the ray-traced picture.
pub fn set_shown(shown: bool) -> impl EntityCommand {
    move |mut entity: EntityWorldMut| {
        if !shown {
            entity.insert(Visibility::Hidden);
            entity.remove::<RaytracingMesh3d>();
            return;
        }
        entity.insert(Visibility::Inherited);
        let mesh = entity.get::<Mesh3d>().map(|m| m.0.clone());
        // Window panes have no material for rays, and rays have to go on passing through them.
        if let Some(mesh) = mesh.filter(|_| entity.contains::<RaytracingMaterial3d>()) {
            entity.insert(RaytracingMesh3d(mesh));
        }
    }
}

/// Simpler versions of an entity's mesh, finest first. The renderer picks one by size on screen and
/// swaps [`Mesh3d`] and [`RaytracingMesh3d`] together, so rays always hit what the camera sees.
#[derive(Component, Clone, Debug, Default)]
pub struct Lods {
    pub meshes: Vec<Handle<Mesh>>,
    /// Radius of a sphere around the mesh, in world units.
    pub radius: f32,
}

/// Like [`visual`], for a mesh with simpler versions. `meshes` must not be empty.
pub fn visual_lods(
    meshes: Vec<Handle<Mesh>>,
    radius: f32,
    surface: &SurfaceHandle,
) -> impl Bundle + use<> {
    let finest = meshes.first().cloned().unwrap_or_default();
    (visual(finest, surface), Lods { meshes, radius })
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<SurfaceLibrary>();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_thing_is_gone_for_rays_and_comes_back_with_the_mesh_the_camera_sees() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<Mesh>();
        let mut meshes = app.world_mut().resource_mut::<Assets<Mesh>>();
        let [near, far] = [0.5, 1.0].map(|r| meshes.add(Sphere::new(r)));
        let thing = app
            .world_mut()
            .spawn((
                Mesh3d(near.clone()),
                RaytracingMesh3d(near),
                RaytracingMaterial3d::default(),
            ))
            .id();
        let world = app.world_mut();
        world.commands().entity(thing).queue(set_shown(false));
        world.flush();
        assert_eq!(world.get::<Visibility>(thing), Some(&Visibility::Hidden));
        assert!(world.get::<RaytracingMesh3d>(thing).is_none());
        // Another level of detail was chosen in between.
        world.entity_mut(thing).insert(Mesh3d(far.clone()));
        world.commands().entity(thing).queue(set_shown(true));
        world.flush();
        assert_eq!(world.get::<Visibility>(thing), Some(&Visibility::Inherited));
        assert_eq!(world.get::<RaytracingMesh3d>(thing).unwrap().0, far);
    }

    use crate::materials::state::{self, Glow, PaintDamage};
    use bevy::ecs::system::RunSystemOnce;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default()))
            .init_asset::<StandardMaterial>()
            .init_asset::<ToyMaterial>()
            .init_asset::<Mesh>();
        plugin(&mut app);
        state::plugin(&mut app);
        app
    }

    #[test]
    fn the_same_surface_gives_the_same_material() {
        let mut app = app();
        app.world_mut()
            .run_system_once(|mut surfaces: Surfaces| {
                let a = surfaces.get(SurfaceKind::Chrome);
                let b = surfaces.get(SurfaceKind::Chrome);
                assert_eq!((a.toy, a.twin), (b.toy, b.twin));
                let size = Vec3::new(3.0, 2.0, 7.0);
                let paint = Surface::new(SurfaceKind::BodyPaint);
                let red = surfaces.paint(paint, &PaintJob::default(), size);
                let same = surfaces.paint(paint, &PaintJob::default(), size);
                assert_eq!(red.toy, same.toy);
                let other = surfaces.paint(paint, &PaintJob::default(), size * 2.0);
                assert_ne!(red.toy, other.toy, "stripes are laid out on another box");
            })
            .unwrap();
    }

    #[test]
    fn a_long_visit_to_the_paint_shop_does_not_pile_up_materials() {
        let mut app = app();
        app.world_mut()
            .run_system_once(|mut surfaces: Surfaces| {
                let size = Vec3::new(3.0, 2.0, 7.0);
                let worn =
                    surfaces.paint(SurfaceKind::BodyPaint.into(), &PaintJob::default(), size);
                for step in 0..2000u32 {
                    let job = PaintJob {
                        base: [step as u8, (step >> 8) as u8, 7],
                        ..default()
                    };
                    surfaces.paint(SurfaceKind::BodyPaint.into(), &job, size);
                }
                assert!(surfaces.library.paint.len() <= SPARE_PAINT + 1);
                let again =
                    surfaces.paint(SurfaceKind::BodyPaint.into(), &PaintJob::default(), size);
                assert_eq!(
                    worn.toy, again.toy,
                    "a paint job in use is never thrown away"
                );
            })
            .unwrap();
    }

    #[test]
    fn switching_a_lamp_changes_its_tag_and_what_rays_see() {
        let mut app = app();
        let lamp = app
            .world_mut()
            .run_system_once(|mut commands: Commands, mut surfaces: Surfaces| {
                let lens = surfaces.get(SurfaceKind::HeadlightLens);
                commands
                    .spawn((visual(Handle::default(), &lens), Glow::OFF))
                    .id()
            })
            .unwrap();
        let brightness = |app: &App| {
            let ray = app.world().get::<RaytracingMaterial3d>(lamp).unwrap();
            let twins = app.world().resource::<Assets<StandardMaterial>>();
            twins.get(&ray.0).unwrap().emissive.red
        };
        app.update();
        let off = app.world().get::<MeshTag>(lamp).unwrap().value;
        assert_eq!(brightness(&app), 0.0);
        app.world_mut().get_mut::<Glow>(lamp).unwrap().0 = 1.0;
        app.update();
        let on = app.world().get::<MeshTag>(lamp).unwrap().value;
        assert_ne!(on, off);
        // Rays see the mean of bulb, bowl and ribs, not the bulb alone.
        let kind = SurfaceKind::HeadlightLens;
        let mean = look(kind.into()).emission * mean_glow(kind);
        assert!((brightness(&app) - mean).abs() < 1.0);
    }

    #[test]
    fn damage_reaches_the_tag_and_windows_leave_the_ray_scene() {
        let mut app = app();
        let (body, pane) = app
            .world_mut()
            .run_system_once(|mut commands: Commands, mut surfaces: Surfaces| {
                let plastic = surfaces.get(SurfaceKind::ColorPlastic);
                let glass = surfaces.get(SurfaceKind::WindowGlass);
                (
                    commands
                        .spawn((visual(Handle::default(), &plastic), PaintDamage::default()))
                        .id(),
                    commands.spawn(visual(Handle::default(), &glass)).id(),
                )
            })
            .unwrap();
        app.update();
        let clean = app.world().get::<MeshTag>(body).unwrap().value;
        app.world_mut().get_mut::<PaintDamage>(body).unwrap().front = 1.0;
        app.update();
        let hit = app.world().get::<MeshTag>(body).unwrap().value;
        assert_eq!(hit ^ clean, 15 << 7);
        assert!(app.world().get::<RaytracingMesh3d>(body).is_some());
        assert!(app.world().get::<RaytracingMesh3d>(pane).is_none());
    }
}
