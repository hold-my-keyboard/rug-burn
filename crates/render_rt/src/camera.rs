//! The one 3D camera of the game, and the switch between the ways of lighting it.
//!
//! Put [`GameCamera`] on the camera entity and nothing else render-related. [`apply_settings`]
//! adds and removes the ray tracing components to match [`RenderSettings`], and it removes exactly
//! what it added: switching from one mode to another at any time leaves nothing of the old one
//! behind. The raster and hybrid modes need no components: their passes follow [`LightingMode`].

use crate::capabilities::RenderCapabilities;
use crate::settings::{RenderSettings, RtMode};
use crate::upscale::Upscaler;
use bevy::camera::{CameraMainTextureUsages, Exposure, Hdr, ShadowLodOrigin};
use bevy::core_pipeline::prepass::{
    DeferredPrepass, DeferredPrepassDoubleBuffer, DepthPrepass, DepthPrepassDoubleBuffer,
    MotionVectorPrepass,
};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::prelude::*;
use bevy::render::camera::ExtractedCamera;
use bevy::render::extract_component::{ExtractComponent, ExtractComponentPlugin};
use bevy::render::render_resource::TextureUsages;
use bevy::render::view::ExtractedView;
use bevy::render::{Render, RenderApp, RenderSystems};
use room_solari::pathtracer::Pathtracer;
use room_solari::prelude::SolariLighting;

/// Put this on the camera entity and nothing else render-related: the renderer adds and removes the
/// ray tracing components to match [`RenderSettings`].
///
/// Every mode draws a G-buffer first (deferred, with depth and motion vectors), so the passes
/// after it (denoiser, upscaler, lens) find the same inputs whatever the lighting mode is.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(
    Camera3d,
    Hdr,
    Msaa::Off,
    CameraMainTextureUsages = CameraMainTextureUsages::default().with(TextureUsages::STORAGE_BINDING),
    DeferredPrepass,
    DepthPrepass,
    MotionVectorPrepass,
    LensFocus,
    ShadowLodOrigin,
    Tonemapping::AgX,
    Exposure = Exposure { ev100: 9.6 }
)]
pub struct GameCamera;

/// What the macro lens looks at. The camera rig updates this every frame.
#[derive(Component, Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(Component)]
pub struct LensFocus {
    /// World distance to the sharp plane.
    pub distance: f32,
    /// World distance in front of and behind that plane that stays sharp.
    pub range: f32,
    /// Blur strength: 0 is a pinhole, 1 is the full macro look.
    pub strength: f32,
    /// Tilt of the lens in radians, as on a real tilt-shift lens (0.1 to 0.35): it lays the sharp
    /// plane down along the floor, so the floor and what drives on it stay readable far ahead,
    /// while everything that stands up gets soft. 0 is a plain macro lens.
    pub tilt: f32,
}

impl Default for LensFocus {
    fn default() -> Self {
        Self {
            distance: 20.0,
            range: 8.0,
            strength: 0.6,
            tilt: 0.35,
        }
    }
}

/// How the camera is lit right now, after fallbacks: the mode that is really running. Set by the
/// renderer; read by the passes (it is copied to the render world).
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Reflect, ExtractComponent)]
#[reflect(Component)]
#[extract_app(bevy::render::RenderApp)]
pub struct LightingMode(pub RtMode);

/// What [`apply_settings`] did to a camera, so a change is applied once and undone completely.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Applied(Plan);

/// The components a mode wants on the camera.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Plan {
    mode: RtMode,
    bounces: u32,
    light_samples: u32,
}

impl Plan {
    fn new(
        settings: &RenderSettings,
        capabilities: &RenderCapabilities,
        screen: Option<UVec2>,
    ) -> Self {
        let picture = screen.map(|size| settings.picture_size(size));
        Self {
            mode: settings.effective_rt(capabilities),
            bounces: settings.bounces,
            light_samples: settings.light_samples_on(picture),
        }
    }
}

pub(crate) fn apply_settings(
    mut commands: Commands,
    settings: Res<RenderSettings>,
    capabilities: Res<RenderCapabilities>,
    cameras: Query<(Entity, &Camera, Option<&Applied>), With<GameCamera>>,
) {
    for (entity, camera, applied) in &cameras {
        let wanted = Plan::new(&settings, &capabilities, camera.physical_viewport_size());
        if applied.is_some_and(|a| a.0 == wanted) {
            continue;
        }
        let mut camera = commands.entity(entity);
        camera.insert((Applied(wanted.clone()), LightingMode(wanted.mode)));

        match wanted.mode {
            RtMode::Full => {
                camera.insert(SolariLighting {
                    max_bounces: wanted.bounces,
                    light_samples: wanted.light_samples,
                    // Solari's defaults are for metres; this world is in centimetres.
                    world_cache_max_gi_ray_distance: 600.0,
                    world_cache_position_base_cell_size: 1.2,
                    ..default()
                });
            }
            RtMode::Reference => {
                camera.insert(Pathtracer::default());
            }
            RtMode::Off | RtMode::Hybrid => {}
        }
        if wanted.mode != RtMode::Full {
            // Solari keeps the previous frame's G-buffer only while its lighting is on.
            camera.remove::<(
                SolariLighting,
                DeferredPrepassDoubleBuffer,
                DepthPrepassDoubleBuffer,
            )>();
        }
        if wanted.mode != RtMode::Reference {
            camera.remove::<Pathtracer>();
        }
    }
}

/// Shrinks what the renderer takes for the picture to the part that is really drawn.
///
/// At a reduced internal resolution Bevy fills only a corner of its textures, but sorts the lamps
/// into screen tiles and builds the depth pyramid of the occlusion culling for the whole. Lamps
/// would go missing on glass, and visible things would be taken for hidden. The full size stays in
/// `ExtractedCamera` for the upscaler and everything after it.
fn match_internal_size(mut views: Query<(&mut ExtractedView, &ExtractedCamera, &Upscaler)>) {
    for (mut view, camera, upscaler) in &mut views {
        if let Some(output) = camera.physical_viewport_size {
            let internal = upscaler.internal_size(output);
            view.viewport.z = internal.x;
            view.viewport.w = internal.y;
        }
    }
}

pub(crate) fn plugin(app: &mut App) {
    app.init_resource::<RenderSettings>()
        .init_resource::<RenderCapabilities>()
        .register_type::<LensFocus>()
        .register_type::<LightingMode>()
        .add_plugins(ExtractComponentPlugin::<LightingMode>::default())
        .add_systems(PostUpdate, apply_settings);
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        // Before the lights are sorted, which happens in the same set.
        render_app.add_systems(
            Render,
            match_internal_size
                .after(RenderSystems::PrepareMeshes)
                .before(RenderSystems::CreateViews),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::QualityTier;

    fn app() -> App {
        let mut app = App::new();
        app.add_plugins(MinimalPlugins);
        plugin(&mut app);
        app
    }

    fn capabilities(ray_queries: bool) -> RenderCapabilities {
        RenderCapabilities {
            adapter: "test".into(),
            ray_queries,
            ..default()
        }
    }

    /// Everything the renderer may put on a camera, as one comparable line.
    fn state(app: &App, camera: Entity) -> String {
        let e = app.world().entity(camera);
        let mut on = Vec::new();
        macro_rules! has {
            ($($t:ty),*) => { $( if e.contains::<$t>() { on.push(stringify!($t)); } )* };
        }
        has!(
            SolariLighting,
            Pathtracer,
            DeferredPrepassDoubleBuffer,
            DepthPrepassDoubleBuffer
        );
        on.join(" ")
    }

    fn switch(app: &mut App, tier: QualityTier, rt: RtMode) {
        *app.world_mut().resource_mut::<RenderSettings>() = RenderSettings {
            rt,
            ..RenderSettings::preset(tier)
        };
        app.update();
    }

    #[test]
    fn every_mode_has_its_own_components_and_leaves_nothing_behind() {
        let mut app = app();
        *app.world_mut().resource_mut::<RenderCapabilities>() = capabilities(true);
        let camera = app.world_mut().spawn(GameCamera).id();
        app.update();

        switch(&mut app, QualityTier::Recommended, RtMode::Full);
        assert_eq!(state(&app, camera), "SolariLighting");
        assert_eq!(
            app.world().get::<LightingMode>(camera),
            Some(&LightingMode(RtMode::Full))
        );

        switch(&mut app, QualityTier::Raster, RtMode::Off);
        assert_eq!(state(&app, camera), "");

        switch(&mut app, QualityTier::Baseline, RtMode::Hybrid);
        assert_eq!(state(&app, camera), "");

        switch(&mut app, QualityTier::Extreme, RtMode::Reference);
        assert_eq!(state(&app, camera), "Pathtracer");

        // Round trip: back to the start looks exactly like the start.
        switch(&mut app, QualityTier::Recommended, RtMode::Full);
        assert_eq!(state(&app, camera), "SolariLighting");
        let world = app.world();
        for always in [
            world.entity(camera).contains::<DeferredPrepass>(),
            world.entity(camera).contains::<DepthPrepass>(),
            world.entity(camera).contains::<MotionVectorPrepass>(),
        ] {
            assert!(always, "the G-buffer inputs stay in every mode");
        }
    }

    #[test]
    fn a_card_without_ray_queries_gets_raster_whatever_was_asked() {
        let mut app = app();
        *app.world_mut().resource_mut::<RenderCapabilities>() = capabilities(false);
        let camera = app.world_mut().spawn(GameCamera).id();
        for rt in [RtMode::Full, RtMode::Hybrid, RtMode::Reference] {
            switch(&mut app, QualityTier::Raster, rt);
            assert_eq!(
                app.world().get::<LightingMode>(camera),
                Some(&LightingMode(RtMode::Off)),
                "{rt:?}"
            );
            assert!(!state(&app, camera).contains("Solari"));
            assert!(!state(&app, camera).contains("Pathtracer"));
        }
    }

    #[test]
    fn unchanged_settings_touch_nothing() {
        let mut app = app();
        *app.world_mut().resource_mut::<RenderCapabilities>() = capabilities(true);
        let camera = app.world_mut().spawn(GameCamera).id();
        switch(&mut app, QualityTier::Recommended, RtMode::Full);
        app.world_mut()
            .entity_mut(camera)
            .get_mut::<SolariLighting>()
            .unwrap()
            .reset = false;
        app.update();
        app.update();
        let solari = app.world().get::<SolariLighting>(camera).unwrap();
        assert!(
            !solari.reset,
            "the component must not be rebuilt every frame"
        );
    }

    #[test]
    fn a_small_picture_gets_more_shadow_rays() {
        let mut app = app();
        *app.world_mut().resource_mut::<RenderCapabilities>() = capabilities(true);
        let picture = |width, height| Camera {
            viewport: Some(bevy::camera::Viewport {
                physical_size: UVec2::new(width, height),
                ..default()
            }),
            ..default()
        };
        let camera = app.world_mut().spawn((GameCamera, picture(1280, 720))).id();
        let samples = |app: &App| {
            let lighting = app.world().get::<SolariLighting>(camera);
            lighting.unwrap().light_samples
        };
        switch(&mut app, QualityTier::Recommended, RtMode::Full);
        assert_eq!(samples(&app), 2);
        // The window is made larger.
        app.world_mut()
            .entity_mut(camera)
            .insert(picture(2560, 1440));
        app.update();
        assert_eq!(samples(&app), 1);
    }

    #[test]
    fn more_bounces_reach_the_ray_tracer() {
        let mut app = app();
        *app.world_mut().resource_mut::<RenderCapabilities>() = capabilities(true);
        let camera = app.world_mut().spawn(GameCamera).id();
        switch(&mut app, QualityTier::Recommended, RtMode::Full);
        assert_eq!(
            app.world()
                .get::<SolariLighting>(camera)
                .unwrap()
                .max_bounces,
            2
        );
        app.world_mut().resource_mut::<RenderSettings>().bounces = 4;
        app.update();
        assert_eq!(
            app.world()
                .get::<SolariLighting>(camera)
                .unwrap()
                .max_bounces,
            4
        );
    }
}
