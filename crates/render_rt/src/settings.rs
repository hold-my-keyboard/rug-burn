//! Quality tiers and every switch the renderer reads.

use crate::capabilities::RenderCapabilities;
use crate::cards::{UNKNOWN_SPEED, is_apple, speed_of};
use crate::upscale::jitter;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// From this speed on (see [`speed_of`]) a card starts with the textures, models and particles of the
/// recommended tier, and of the extreme one.
const RECOMMENDED_FROM: f32 = 0.55;
const EXTREME_FROM: f32 = 1.5;
/// The game starts with all rays if a picture then takes no longer than this, in milliseconds.
const ALL_RAYS_WITHIN: f32 = 18.0;
/// And with every pixel of the screen if that takes no longer than this: 30 pictures a second. Only a card
/// that cannot do even that starts with a lower resolution.
const EVERY_PIXEL_WITHIN: f32 = 33.4;
/// Pictures have one of these numbers of lines if they have fewer than the screen.
const LINES: [u32; 12] = [
    4320, 2880, 2160, 1800, 1620, 1440, 1200, 1080, 900, 720, 540, 480,
];
/// The lowest resolution there is, in lines, and the lowest that the game picks by itself.
const LEAST_LINES: u32 = 360;
const LEAST_LINES_PICKED: u32 = 720;
/// How fast cards without anything built in for rays draw the picture without them, and the graphics
/// part of a processor. Rough guesses on the scale of [`speed_of`].
const OLD_CARD_SPEED: f32 = 0.25;
const PROCESSOR_SPEED: f32 = 0.07;
/// Pictures with at most this many pixels count as small: 1600x900 and below.
const SMALL_PICTURE: u32 = 1_500_000;
/// Shadow rays per pixel there, at least. A car is only some dozen pixels wide, so the denoiser finds
/// few neighbours to learn from and paints coloured blocks; a second ray per pixel costs next to
/// nothing with so few of them.
const SMALL_PICTURE_LIGHT_SAMPLES: u32 = 2;
/// The dynamic resolution of the ray-traced modes stops at this many lines, whatever the size of the
/// window: below that a car in the dark is made of a handful of rays.
const FEWEST_LINES: f32 = 720.0;

/// The hardware tiers of the design brief, plus a plain raster mode for machines without ray tracing.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize,
)]
pub enum QualityTier {
    /// No ray tracing at all: shadow maps and screen-space effects.
    Raster,
    /// For an RTX 2080 Ti at 1920x1080: baked room light with ray-traced shadows, reflections and near
    /// light at half resolution.
    Baseline,
    /// For an RTX 3090 at up to 2560x1440: every kind of light is ray traced.
    #[default]
    Recommended,
    /// For an RTX 4090: the same with the most particles and the finest models. For 7680x2160 the card has
    /// time for some of the rays only.
    Extreme,
}

impl QualityTier {
    pub const ALL: [Self; 4] = [
        Self::Raster,
        Self::Baseline,
        Self::Recommended,
        Self::Extreme,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Raster => "Raster",
            Self::Baseline => "Baseline",
            Self::Recommended => "Recommended",
            Self::Extreme => "Ultra-Wide Extreme",
        }
    }

    /// The tier to start with on a machine never seen before, from the graphics card's name and whether it
    /// can trace rays at all.
    pub fn detect(capabilities: &RenderCapabilities) -> Self {
        match ray_speed(capabilities) {
            None => Self::Raster,
            Some(speed) if speed >= EXTREME_FROM => Self::Extreme,
            Some(speed) if speed >= RECOMMENDED_FROM => Self::Recommended,
            Some(_) => Self::Baseline,
        }
    }
}

/// How fast this computer traces rays, see [`speed_of`]. `None` if it should not.
fn ray_speed(capabilities: &RenderCapabilities) -> Option<f32> {
    // The graphics part of a processor may know rays, but it has little to trace them with. Apple's gets
    // them all the same: the picture without rays makes an M4 fail, see `TODO.md`.
    let too_weak = capabilities.integrated && !is_apple(&capabilities.adapter);
    if !capabilities.ray_queries || too_weak {
        return None;
    }
    let speed = speed_of(&capabilities.adapter).unwrap_or(UNKNOWN_SPEED);
    (speed > 0.0).then_some(speed)
}

/// How fast it draws a picture without rays.
fn raster_speed(capabilities: &RenderCapabilities) -> f32 {
    if capabilities.integrated {
        return PROCESSOR_SPEED;
    }
    speed_of(&capabilities.adapter)
        .unwrap_or(UNKNOWN_SPEED)
        .max(OLD_CARD_SPEED)
}

/// How light is computed. In order: each mode traces more rays than the one before.
#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    Hash,
    PartialOrd,
    Ord,
    Reflect,
    Serialize,
    Deserialize,
)]
pub enum RtMode {
    /// Shadow maps, screen-space ambient occlusion and reflections.
    Off,
    /// Raster direct light with ray-traced shadows, reflections and ambient occlusion.
    Hybrid,
    /// Bevy Solari: all light, direct and bounced, is ray traced and denoised.
    #[default]
    Full,
    /// Slow, exact path tracer to compare the others against.
    Reference,
}

impl RtMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Hybrid => "Hybrid RT",
            Self::Full => "Solari RTGI",
            Self::Reference => "Reference path tracer",
        }
    }

    /// Milliseconds an RTX 3090 Ti takes for a picture, and for every million pixels of it that are really
    /// drawn. Measured in a match with six cars, see `docs/RENDERING.md`.
    fn cost(self) -> [f32; 2] {
        match self {
            Self::Off => [1.7, 2.15],
            Self::Hybrid => [1.7, 1.8],
            Self::Full => [3.1, 4.0],
            // Never meant to be fast.
            Self::Reference => [f32::INFINITY, 0.0],
        }
    }

    /// Milliseconds a card of this speed takes for a picture of this size.
    fn takes(self, speed: f32, picture: UVec2) -> f32 {
        let [always, megapixel] = self.cost();
        (always + megapixel * picture.as_vec2().element_product() / 1.0e6) / speed
    }

    /// The most rays with which a card that has something built in for them still draws the picture in time.
    /// Never none at all: shadow maps and what stands in for reflections take such a card longer than the
    /// rays of the hybrid mode.
    fn fitting(speed: f32, picture: UVec2) -> Self {
        if Self::Full.takes(speed, picture) <= ALL_RAYS_WITHIN {
            Self::Full
        } else {
            Self::Hybrid
        }
    }

    /// Whether the mode shoots rays and so needs a graphics card with ray queries.
    pub fn needs_ray_queries(self) -> bool {
        self != Self::Off
    }

    /// Whether this mode lights the picture with the game's own deferred lighting pass (as
    /// opposed to Solari or the path tracer, which do it themselves).
    pub fn uses_room_lighting(self) -> bool {
        matches!(self, Self::Off | Self::Hybrid)
    }
}

/// Everything the renderer can be told. Change it at any time; the renderer follows.
#[derive(Resource, Clone, Debug, PartialEq, Reflect, Serialize, Deserialize)]
#[reflect(Resource)]
#[serde(default)]
pub struct RenderSettings {
    pub tier: QualityTier,
    pub rt: RtMode,
    /// Lines of the picture, 0 = as many as the screen has. A smaller picture is stretched over the screen;
    /// menus and instruments stay as sharp as they are.
    pub resolution: u32,
    /// Share of the picture's pixels that are really drawn, per axis. The upscaler works out the rest from
    /// the frames before. 1 = no upscaling.
    pub render_scale: f32,
    /// Lowers `render_scale` on its own, down to `min_render_scale`, to hold this frame rate.
    pub dynamic_fps: Option<f32>,
    /// Small windows stop earlier, see [`Self::least_scale`].
    pub min_render_scale: f32,
    /// Run the spatio-temporal denoiser. Off shows the raw rays.
    pub denoise: bool,
    /// Light bounces in full ray tracing.
    pub bounces: u32,
    /// Shadow rays per pixel towards lamps, windows and glowing things in full ray tracing. Small
    /// pictures get more, see [`Self::light_samples_on`].
    pub light_samples: u32,
    /// Tilt-shift depth of field: the look of a photographed miniature.
    pub lens_blur: bool,
    /// The same while the player drives. Whoever wants to see where they are going has it off.
    pub lens_blur_driving: bool,
    /// The grain of a film.
    pub film_grain: bool,
    /// Sunbeams and dust in the air.
    pub volumetrics: bool,
    pub motion_blur: bool,
    pub bloom: bool,
    /// Edge length of generated textures.
    pub texture_size: u32,
    /// Moves the distances at which meshes get simpler. 2 = twice as far.
    pub lod_bias: f32,
    /// Particle count multiplier.
    pub particles: f32,
    /// Shadow map size in raster mode.
    pub shadow_map_size: u32,
    /// Cascades of the sun's shadow map in raster mode: finer shadows near the camera.
    pub shadow_cascades: u32,
    /// How many point and spot lights may have a shadow map at the same time in raster mode. The
    /// renderer gives them to the lights that matter most for the picture, but only two of them to
    /// point lights, which need six pictures each.
    pub shadowed_lights: u32,
    /// Screen-space ambient occlusion in raster mode.
    pub ssao: bool,
    /// Short screen-space shadows that close the gap under things in raster mode.
    pub contact_shadows: bool,
    /// Screen-space reflections in raster mode.
    pub ssr: bool,
    /// Resolution of the rays of the hybrid mode, as a share of the internal one per axis: 0.5
    /// sends rays out from one pixel in four, 1.0 from every one.
    pub rt_resolution: f32,
}

impl RenderSettings {
    /// Every tier draws every pixel of the screen. To draw fewer is up to the player.
    pub fn preset(tier: QualityTier) -> Self {
        let base = Self {
            tier,
            rt: RtMode::Full,
            resolution: 0,
            render_scale: 1.0,
            dynamic_fps: None,
            min_render_scale: 0.5,
            denoise: true,
            bounces: 2,
            light_samples: 1,
            lens_blur: true,
            lens_blur_driving: false,
            film_grain: false,
            volumetrics: true,
            motion_blur: false,
            bloom: true,
            texture_size: 1024,
            lod_bias: 1.0,
            particles: 1.0,
            shadow_map_size: 2048,
            // Only raster mode looks at these, but somebody can switch to it from any tier.
            shadow_cascades: 4,
            shadowed_lights: 6,
            ssao: true,
            contact_shadows: true,
            ssr: true,
            rt_resolution: 0.5,
        };
        match tier {
            QualityTier::Raster => Self {
                rt: RtMode::Off,
                // Every cascade and lamp less is a picture of the room less, for both processors.
                shadow_cascades: 3,
                shadowed_lights: 4,
                texture_size: 512,
                particles: 0.6,
                lod_bias: 0.8,
                ..base
            },
            QualityTier::Baseline => Self {
                rt: RtMode::Hybrid,
                texture_size: 512,
                particles: 0.7,
                ..base
            },
            QualityTier::Recommended => Self {
                particles: 1.5,
                lod_bias: 1.5,
                ..base
            },
            QualityTier::Extreme => Self {
                particles: 2.0,
                lod_bias: 2.0,
                ..base
            },
        }
    }

    /// The tier as this computer can show it: every pixel of the screen is really drawn, with as many of
    /// the tier's rays as the card can trace in time. A card that is too slow for that gets a lower
    /// resolution.
    pub fn for_computer(
        tier: QualityTier,
        capabilities: &RenderCapabilities,
        screen: UVec2,
    ) -> Self {
        let preset = Self::preset(tier);
        let (rt, speed) = match ray_speed(capabilities) {
            Some(speed) if preset.rt.needs_ray_queries() => {
                (preset.rt.min(RtMode::fitting(speed, screen)), speed)
            }
            _ => (RtMode::Off, raster_speed(capabilities)),
        };
        let in_time = |size: UVec2| rt.takes(speed, size) <= EVERY_PIXEL_WITHIN;
        let resolution = if in_time(screen) {
            0
        } else {
            let lower = Self::resolutions(screen)
                .into_iter()
                .skip(1)
                .filter(|size| size.y >= LEAST_LINES_PICKED);
            let mut lines = 0;
            for size in lower {
                lines = size.y;
                if in_time(size) {
                    break;
                }
            }
            lines
        };
        Self {
            rt,
            resolution,
            ..preset
        }
    }

    /// The resolutions to choose from on a screen of this size: its own, then lower ones of the same
    /// shape.
    pub fn resolutions(screen: UVec2) -> Vec<UVec2> {
        let lower = LINES.into_iter().filter(|lines| *lines < screen.y);
        std::iter::once(screen)
            .chain(lower.map(|lines| jitter::picture_size(screen, lines)))
            .collect()
    }

    /// Size of the picture on a screen of this size, before it is stretched over it.
    pub fn picture_size(&self, screen: UVec2) -> UVec2 {
        jitter::picture_size(screen, self.resolution)
    }

    /// The lowest render scale the dynamic resolution may go to on a picture with this many lines.
    /// `mode` is the one that really runs.
    pub fn least_scale(&self, mode: RtMode, lines: u32) -> f32 {
        let floor = if mode.needs_ray_queries() {
            FEWEST_LINES / lines.max(1) as f32
        } else {
            0.0
        };
        self.min_render_scale.max(floor).min(self.render_scale)
    }

    /// Shadow rays per pixel for a picture of this size, `None` while nobody knows it.
    pub fn light_samples_on(&self, picture: Option<UVec2>) -> u32 {
        match picture {
            Some(size) if size.x.saturating_mul(size.y) <= SMALL_PICTURE => {
                self.light_samples.max(SMALL_PICTURE_LIGHT_SAMPLES)
            }
            _ => self.light_samples,
        }
    }

    /// The same settings with every number brought into the range the renderer can work with, so
    /// a hand-edited or old settings file can never break the picture.
    pub fn sanitized(mut self) -> Self {
        let finite = |value: f32, fallback: f32| if value.is_finite() { value } else { fallback };
        if self.resolution != 0 {
            self.resolution = self.resolution.max(LEAST_LINES);
        }
        self.render_scale = finite(self.render_scale, 1.0).clamp(0.25, 1.0);
        self.min_render_scale = finite(self.min_render_scale, 0.5).clamp(0.25, self.render_scale);
        self.dynamic_fps = self
            .dynamic_fps
            .filter(|fps| fps.is_finite())
            .map(|fps| fps.clamp(20.0, 480.0));
        self.bounces = self.bounces.clamp(1, 8);
        self.light_samples = self.light_samples.clamp(1, 4);
        self.texture_size = self.texture_size.clamp(128, 4096).next_power_of_two();
        self.lod_bias = finite(self.lod_bias, 1.0).clamp(0.25, 8.0);
        self.particles = finite(self.particles, 1.0).clamp(0.0, 4.0);
        self.shadow_map_size = self.shadow_map_size.clamp(256, 8192).next_power_of_two();
        self.shadow_cascades = self.shadow_cascades.clamp(1, 4);
        self.shadowed_lights = self.shadowed_lights.min(16);
        self.rt_resolution = finite(self.rt_resolution, 0.5).clamp(0.5, 1.0);
        self
    }

    /// The mode that really runs on this machine: ray-traced modes fall back to raster when the
    /// graphics card cannot trace rays.
    pub fn effective_rt(&self, capabilities: &RenderCapabilities) -> RtMode {
        match self.rt {
            mode if mode.needs_ray_queries() && !capabilities.ray_queries => RtMode::Off,
            mode => mode,
        }
    }
}

impl Default for RenderSettings {
    fn default() -> Self {
        Self::preset(QualityTier::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caps(adapter: &str, ray_queries: bool) -> RenderCapabilities {
        RenderCapabilities {
            adapter: adapter.into(),
            ray_queries,
            ..default()
        }
    }

    const FULL_HD: UVec2 = UVec2::new(1920, 1080);

    #[test]
    fn the_first_start_picks_a_tier_by_the_card() {
        let tier = |name: &str| QualityTier::detect(&caps(name, true));
        for (name, wanted) in [
            ("NVIDIA GeForce RTX 2080 Ti", QualityTier::Baseline),
            ("NVIDIA GeForce RTX 3060", QualityTier::Baseline),
            ("NVIDIA GeForce RTX 3090 Ti", QualityTier::Recommended),
            ("NVIDIA GeForce RTX 4070", QualityTier::Recommended),
            ("NVIDIA GeForce RTX 4090", QualityTier::Extreme),
            ("NVIDIA GeForce RTX 5090", QualityTier::Extreme),
            ("AMD Radeon RX 7900 XTX", QualityTier::Recommended),
            ("AMD Radeon RX 6700 XT", QualityTier::Baseline),
            ("Some Future Card", QualityTier::Baseline),
            // Rays that ordinary shaders have to work out are far too slow.
            ("NVIDIA GeForce GTX 1080 Ti", QualityTier::Raster),
            ("NVIDIA GeForce RTX 3070 Laptop GPU", QualityTier::Baseline),
            (
                "NVIDIA GeForce RTX 4090 Laptop GPU",
                QualityTier::Recommended,
            ),
        ] {
            assert_eq!(tier(name), wanted, "{name}");
        }
    }

    /// What the game starts with on a screen of this size.
    fn first(capabilities: &RenderCapabilities, x: u32, y: u32) -> RenderSettings {
        let tier = QualityTier::detect(capabilities);
        RenderSettings::for_computer(tier, capabilities, UVec2::new(x, y))
    }

    #[test]
    fn the_first_start_draws_every_pixel_with_as_many_rays_as_fit() {
        let fitted = |name: &str, x, y| first(&caps(name, true), x, y);
        for (name, x, y, rt) in [
            ("NVIDIA GeForce RTX 3090 Ti", 1920, 1080, RtMode::Full),
            ("NVIDIA GeForce RTX 3090 Ti", 3840, 2160, RtMode::Hybrid),
            ("NVIDIA GeForce RTX 3090 Ti", 7680, 2160, RtMode::Hybrid),
            ("NVIDIA GeForce RTX 4090", 2560, 1440, RtMode::Full),
            ("NVIDIA GeForce RTX 4090", 7680, 2160, RtMode::Hybrid),
            ("NVIDIA GeForce RTX 2080 Ti", 1920, 1080, RtMode::Hybrid),
            ("NVIDIA GeForce RTX 3060", 2560, 1440, RtMode::Hybrid),
            ("NVIDIA GeForce GTX 1080 Ti", 1920, 1080, RtMode::Off),
        ] {
            let settings = fitted(name, x, y);
            assert_eq!(settings.rt, rt, "{name} at {x} x {y}");
            // Upscaling is for those who ask for it.
            assert_eq!((settings.resolution, settings.render_scale), (0, 1.0));
            assert_eq!(settings.dynamic_fps, None);
        }
        // Fewer rays do not make the models coarser.
        let wide = fitted("NVIDIA GeForce RTX 4090", 7680, 2160);
        let extreme = RenderSettings::preset(QualityTier::Extreme);
        assert_eq!(wide.tier, QualityTier::Extreme);
        assert_eq!(
            (wide.lod_bias, wide.texture_size),
            (extreme.lod_bias, extreme.texture_size)
        );
        // A tier never gets more rays than it is meant to have.
        let card = caps("NVIDIA GeForce RTX 4090", true);
        let baseline = RenderSettings::for_computer(QualityTier::Baseline, &card, FULL_HD);
        assert_eq!(baseline, RenderSettings::preset(QualityTier::Baseline));
    }

    #[test]
    fn a_card_that_is_too_slow_starts_with_a_lower_resolution() {
        let slow = first(&caps("NVIDIA GeForce RTX 3060", true), 7680, 2160);
        assert_eq!(slow.rt, RtMode::Hybrid);
        assert!(
            (720..2160).contains(&slow.resolution),
            "{}",
            slow.resolution
        );
        // Real pixels, only fewer of them.
        assert_eq!((slow.render_scale, slow.dynamic_fps), (1.0, None));
        let processor = RenderCapabilities {
            integrated: true,
            ..caps("AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)", true)
        };
        assert_eq!(first(&processor, 3840, 2160).resolution, 720);
        assert_eq!(first(&processor, 1280, 720).resolution, 0);
    }

    #[test]
    fn lower_resolutions_keep_the_shape_of_the_screen() {
        let screen = UVec2::new(7680, 2160);
        let sizes = RenderSettings::resolutions(screen);
        assert_eq!(sizes[0], screen);
        assert!(sizes.contains(&UVec2::new(5120, 1440)));
        assert!(sizes.contains(&UVec2::new(3840, 1080)));
        assert!(sizes.windows(2).all(|pair| pair[1].y < pair[0].y));
        // Choosing one of them gives exactly that picture.
        for size in sizes {
            let settings = RenderSettings {
                resolution: size.y,
                ..default()
            };
            assert_eq!(settings.picture_size(screen), size);
        }
    }

    #[test]
    fn graphics_that_are_part_of_the_processor_start_without_rays() {
        let small = RenderCapabilities {
            integrated: true,
            ..caps("AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)", true)
        };
        assert_eq!(QualityTier::detect(&small), QualityTier::Raster);
        let chosen = RenderSettings::for_computer(QualityTier::Extreme, &small, FULL_HD);
        assert_eq!(chosen.rt, RtMode::Off, "whatever tier the player asks for");
    }

    #[test]
    fn a_mac_keeps_its_rays_whatever_the_player_picks() {
        let mac = |ray_queries| RenderCapabilities {
            integrated: true,
            ..caps("Apple M4", ray_queries)
        };
        let m4 = mac(true);
        assert_eq!(QualityTier::detect(&m4), QualityTier::Baseline);
        for tier in [
            QualityTier::Baseline,
            QualityTier::Recommended,
            QualityTier::Extreme,
        ] {
            for screen in [FULL_HD, UVec2::new(2560, 1440), UVec2::new(5120, 2880)] {
                let chosen = RenderSettings::for_computer(tier, &m4, screen);
                assert_eq!(chosen.rt, RtMode::Hybrid, "{tier:?} at {screen}");
                assert_eq!(chosen.resolution, 720, "{tier:?} at {screen}");
            }
        }
        // Raster stays there for whoever asks for it, and for a Mac that knows no rays.
        let raster = RenderSettings::for_computer(QualityTier::Raster, &m4, FULL_HD);
        assert_eq!(raster.rt, RtMode::Off);
        assert_eq!(QualityTier::detect(&mac(false)), QualityTier::Raster);
    }

    #[test]
    fn ray_tracing_keeps_enough_pixels_in_small_windows() {
        let full = RenderSettings {
            min_render_scale: 0.67,
            ..RenderSettings::preset(QualityTier::Recommended)
        };
        let least = |lines| full.least_scale(RtMode::Full, lines);
        assert_eq!(least(720), 1.0);
        assert!((least(900) - 0.8).abs() < 1e-6);
        // From full HD on the player's own limit holds.
        assert_eq!(least(1080), full.min_render_scale);
        assert_eq!(least(2160), full.min_render_scale);
        // Shadow maps have no noise.
        assert_eq!(full.least_scale(RtMode::Off, 720), full.min_render_scale);
        // Never above what the player lets the renderer draw, and no size known yet does no harm.
        let half = RenderSettings {
            render_scale: 0.5,
            min_render_scale: 0.4,
            ..full
        };
        assert_eq!(half.least_scale(RtMode::Hybrid, 720), 0.5);
        assert_eq!(half.least_scale(RtMode::Hybrid, 0), 0.5);
    }

    #[test]
    fn small_pictures_get_more_rays_per_pixel() {
        let full = RenderSettings::preset(QualityTier::Recommended);
        let samples = |x, y| full.light_samples_on(Some(UVec2::new(x, y)));
        assert_eq!((samples(1280, 720), samples(1600, 900)), (2, 2));
        assert_eq!((samples(1920, 1080), samples(7680, 2160)), (1, 1));
        assert_eq!(full.light_samples_on(None), 1);
    }

    #[test]
    fn no_ray_queries_always_means_raster() {
        for name in ["NVIDIA GeForce RTX 4090", "Intel UHD Graphics", "llvmpipe"] {
            let fitted = first(&caps(name, false), 1920, 1080);
            assert_eq!((fitted.tier, fitted.rt), (QualityTier::Raster, RtMode::Off));
        }
        let settings = RenderSettings::preset(QualityTier::Extreme);
        assert_eq!(settings.effective_rt(&caps("x", false)), RtMode::Off);
        assert_eq!(settings.effective_rt(&caps("x", true)), RtMode::Full);
        let raster = RenderSettings::preset(QualityTier::Raster);
        assert_eq!(raster.effective_rt(&caps("x", false)), RtMode::Off);
    }

    #[test]
    fn presets_are_sane_and_draw_every_pixel() {
        for tier in QualityTier::ALL {
            let preset = RenderSettings::preset(tier);
            assert_eq!(preset.tier, tier);
            assert_eq!(preset.picture_size(FULL_HD), FULL_HD);
            assert_eq!((preset.render_scale, preset.dynamic_fps), (1.0, None));
            assert_eq!(
                preset.clone().sanitized(),
                preset,
                "{tier:?} is out of range"
            );
        }
        let raster = RenderSettings::preset(QualityTier::Raster);
        assert_eq!(raster.rt, RtMode::Off);
        assert!(raster.ssao && raster.shadowed_lights > 0);
        assert_eq!(
            RenderSettings::preset(QualityTier::Baseline).rt,
            RtMode::Hybrid
        );
        assert_eq!(
            RenderSettings::preset(QualityTier::Recommended).rt,
            RtMode::Full
        );
        let detail = QualityTier::ALL.map(|tier| RenderSettings::preset(tier).lod_bias);
        assert!(detail.is_sorted(), "{detail:?}");
    }

    #[test]
    fn nonsense_settings_are_brought_back_into_range() {
        let wild = RenderSettings {
            resolution: 1,
            render_scale: f32::NAN,
            min_render_scale: 7.0,
            dynamic_fps: Some(f32::INFINITY),
            bounces: 0,
            light_samples: 1000,
            texture_size: 3,
            lod_bias: -4.0,
            particles: 1.0e9,
            shadow_map_size: 100_000,
            shadow_cascades: 0,
            shadowed_lights: 4000,
            rt_resolution: 0.0,
            ..default()
        }
        .sanitized();
        assert_eq!(wild.resolution, LEAST_LINES);
        assert_eq!(wild.render_scale, 1.0);
        assert!(wild.min_render_scale <= wild.render_scale);
        assert_eq!(wild.dynamic_fps, None);
        assert_eq!(wild.bounces, 1);
        assert_eq!(wild.light_samples, 4);
        assert_eq!(wild.texture_size, 128);
        assert_eq!(wild.lod_bias, 0.25);
        assert_eq!(wild.particles, 4.0);
        assert_eq!(wild.shadow_map_size, 8192);
        assert_eq!(wild.shadow_cascades, 1);
        assert_eq!(wild.shadowed_lights, 16);
        assert_eq!(wild.rt_resolution, 0.5);
    }

    #[test]
    fn an_old_settings_file_without_the_new_fields_still_loads() {
        let old = r#"{"tier":"Baseline","rt":"Hybrid","render_scale":0.8}"#;
        let settings: RenderSettings = serde_json::from_str(old).unwrap();
        assert_eq!(settings.rt, RtMode::Hybrid);
        assert_eq!((settings.resolution, settings.render_scale), (0, 0.8));
        assert_eq!(
            settings.shadow_cascades,
            RenderSettings::default().shadow_cascades
        );
    }
}
