//! Quality tiers and every switch the renderer reads.

use crate::capabilities::RenderCapabilities;
use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Screens with more pixels than this count as large: between 2560x1440 and 3840x2160.
const LARGE_SCREEN: f32 = 5.5e6;
/// The frame rate the dynamic resolution holds there, and how far it may go down for it. An RTX 3090 Ti
/// takes about 7 ms for a 4K picture and 4 ms more for every million pixels it really draws: 1080
/// lines are 15.5 ms, 1188 were 17.
const LARGE_SCREEN_FPS: f32 = 60.0;
const LARGE_SCREEN_LEAST_SCALE: f32 = 0.5;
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
    /// RTX 2080 Ti at 1920x1080, 60+ fps: deferred raster with ray-traced reflections and shadows
    /// at half resolution.
    Baseline,
    /// RTX 3090 / 3090 Ti at 2560x1440 to 3840x2160, 60-120 fps: full Solari lighting.
    #[default]
    Recommended,
    /// RTX 4090 at 7680x2160, 30+ fps native, 45-60 with upscaling.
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

    /// The tier to start with on a machine never seen before: from the graphics card's name, whether
    /// it can trace rays at all, and the size of the picture it has to draw.
    pub fn detect(capabilities: &RenderCapabilities, output: UVec2) -> Self {
        // The graphics part of a processor may know rays, but it has little to trace them with.
        if !capabilities.ray_queries || capabilities.integrated {
            return Self::Raster;
        }
        let megapixels = (output.x as f32 * output.y as f32) / 1.0e6;
        match GpuClass::of(&capabilities.adapter) {
            GpuClass::Old => Self::Raster,
            GpuClass::Entry => Self::Baseline,
            GpuClass::Mid if megapixels > 5.0 => Self::Baseline,
            GpuClass::Mid | GpuClass::High => Self::Recommended,
            // Even the fastest card is only worth the extreme tier on a very wide or very large picture.
            GpuClass::Top if megapixels >= 11.0 => Self::Extreme,
            GpuClass::Top => Self::Recommended,
            // A card of a kind we do not know that does ray queries: assume the middle.
            GpuClass::Unknown => Self::Baseline,
        }
    }
}

/// How fast a graphics card is, as far as its name tells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum GpuClass {
    /// A GTX. Its driver offers rays, but works them out in ordinary shaders.
    Old,
    /// Around an RTX 2060 to 2080 Ti, 3060 or 4060.
    Entry,
    /// Around an RTX 3070 to 3080 or 4070.
    Mid,
    /// Around an RTX 3090, 4080 or 5080.
    High,
    /// An RTX 4090 or 5090 class card.
    Top,
    Unknown,
}

impl GpuClass {
    /// Reads names like `NVIDIA GeForce RTX 3090 Ti` or `AMD Radeon RX 7900 XTX`.
    fn of(name: &str) -> Self {
        let name = name.to_ascii_uppercase();
        let class = Self::of_desktop_card(&name);
        // Under the same name a laptop gets a smaller chip with less power.
        if !name.contains("LAPTOP") && !name.contains("MAX-Q") {
            return class;
        }
        match class {
            Self::Top => Self::High,
            Self::High => Self::Mid,
            Self::Mid => Self::Entry,
            other => other,
        }
    }

    /// `name` in capital letters.
    fn of_desktop_card(name: &str) -> Self {
        let number = |after: &str| -> Option<u32> {
            let start = name.find(after)? + after.len();
            let digits: String = name[start..]
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            digits.parse().ok()
        };
        if let Some(model) = number("RTX") {
            // Four digit models: generation, then position in the range.
            let (generation, rank) = (model / 100, model % 100);
            return match (generation, rank) {
                (40 | 50, 90) => Self::Top,
                (30, 90) | (40 | 50, 80) => Self::High,
                (30, 70..=89) | (40 | 50, 70) => Self::Mid,
                (20..=50, _) => Self::Entry,
                _ => Self::Unknown,
            };
        }
        if let Some(model) = number("RX") {
            return match model {
                7900.. => Self::High,
                6800..=6999 | 7700..=7899 => Self::Mid,
                6000..=6799 | 7000..=7699 => Self::Entry,
                _ => Self::Unknown,
            };
        }
        if name.contains("GTX") {
            return Self::Old;
        }
        if name.contains("ARC") {
            return Self::Entry;
        }
        Self::Unknown
    }
}

/// How light is computed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Reflect, Serialize, Deserialize)]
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
    /// Internal resolution as a share of the output, per axis. The upscaler fills in the rest.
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
    /// Tilt-shift depth of field.
    pub lens_blur: bool,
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
    pub fn preset(tier: QualityTier) -> Self {
        let base = Self {
            tier,
            rt: RtMode::Full,
            render_scale: 1.0,
            dynamic_fps: None,
            min_render_scale: 0.5,
            denoise: true,
            bounces: 2,
            light_samples: 1,
            lens_blur: true,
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
                dynamic_fps: Some(60.0),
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
                dynamic_fps: Some(60.0),
                min_render_scale: 0.67,
                texture_size: 512,
                particles: 0.7,
                ..base
            },
            QualityTier::Recommended => Self {
                dynamic_fps: Some(90.0),
                min_render_scale: 0.67,
                particles: 1.5,
                lod_bias: 1.5,
                ..base
            },
            QualityTier::Extreme => Self {
                render_scale: 0.8,
                dynamic_fps: Some(60.0),
                min_render_scale: 0.5,
                particles: 2.0,
                lod_bias: 2.0,
                ..base
            },
        }
    }

    /// The preset for a picture of this size: on very large screens more pixels are worth more
    /// than more pictures a second.
    pub fn for_screen(tier: QualityTier, output: UVec2) -> Self {
        let mut settings = Self::preset(tier);
        if output.x as f32 * output.y as f32 > LARGE_SCREEN {
            settings.dynamic_fps = settings.dynamic_fps.map(|fps| fps.min(LARGE_SCREEN_FPS));
            settings.min_render_scale = settings.min_render_scale.min(LARGE_SCREEN_LEAST_SCALE);
        }
        settings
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
    pub fn light_samples_on(&self, output: Option<UVec2>) -> u32 {
        match output {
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
    fn the_first_start_picks_a_tier_by_card_and_picture_size() {
        let tier = |name: &str, size: UVec2| QualityTier::detect(&caps(name, true), size);
        assert_eq!(
            tier("NVIDIA GeForce RTX 2080 Ti", FULL_HD),
            QualityTier::Baseline
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 3060", FULL_HD),
            QualityTier::Baseline
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 3090 Ti", UVec2::new(3840, 2160)),
            QualityTier::Recommended
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 3090", UVec2::new(2560, 1440)),
            QualityTier::Recommended
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 4070", FULL_HD),
            QualityTier::Recommended
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 4070", UVec2::new(3840, 2160)),
            QualityTier::Baseline
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 4090", UVec2::new(3840, 2160)),
            QualityTier::Recommended
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 4090", UVec2::new(7680, 2160)),
            QualityTier::Extreme
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 5090", UVec2::new(7680, 2160)),
            QualityTier::Extreme
        );
        assert_eq!(
            tier("AMD Radeon RX 7900 XTX", UVec2::new(2560, 1440)),
            QualityTier::Recommended
        );
        assert_eq!(
            tier("AMD Radeon RX 6700 XT", FULL_HD),
            QualityTier::Baseline
        );
        assert_eq!(tier("Some Future Card", FULL_HD), QualityTier::Baseline);
        // Rays that ordinary shaders have to work out are far too slow.
        assert_eq!(
            tier("NVIDIA GeForce GTX 1080 Ti", FULL_HD),
            QualityTier::Raster
        );
        // About as fast as the desktop's 3060.
        assert_eq!(
            tier("NVIDIA GeForce RTX 3070 Laptop GPU", FULL_HD),
            QualityTier::Baseline
        );
        assert_eq!(
            tier("NVIDIA GeForce RTX 4090 Laptop GPU", FULL_HD),
            QualityTier::Recommended
        );
    }

    #[test]
    fn graphics_that_are_part_of_the_processor_start_without_rays() {
        let small = RenderCapabilities {
            integrated: true,
            ..caps("AMD Radeon Graphics (RADV RAPHAEL_MENDOCINO)", true)
        };
        assert_eq!(QualityTier::detect(&small, FULL_HD), QualityTier::Raster);
    }

    #[test]
    fn ray_tracing_keeps_enough_pixels_in_small_windows() {
        let full = RenderSettings::preset(QualityTier::Recommended);
        let least = |lines| full.least_scale(RtMode::Full, lines);
        assert_eq!(least(720), 1.0);
        assert!((least(900) - 0.8).abs() < 1e-6);
        // From full HD on the preset's own limit holds.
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
    fn a_large_screen_gets_sixty_pictures_a_second_with_fewer_real_pixels() {
        let on = |tier, x, y| RenderSettings::for_screen(tier, UVec2::new(x, y));
        // What the brief asks of a 3090 Ti at 4K needs less than two thirds of the lines.
        let large = on(QualityTier::Recommended, 3840, 2160);
        assert_eq!(large.dynamic_fps, Some(60.0));
        assert_eq!((large.min_render_scale * 2160.0) as u32, 1080);
        // Smaller screens keep the preset, and the widest one its own lower limit.
        for size in [(1920, 1080), (2560, 1440)] {
            assert_eq!(
                on(QualityTier::Recommended, size.0, size.1),
                RenderSettings::preset(QualityTier::Recommended)
            );
        }
        assert_eq!(on(QualityTier::Extreme, 7680, 2160).min_render_scale, 0.5);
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
            assert_eq!(
                QualityTier::detect(&caps(name, false), UVec2::new(7680, 2160)),
                QualityTier::Raster
            );
        }
        let settings = RenderSettings::preset(QualityTier::Extreme);
        assert_eq!(settings.effective_rt(&caps("x", false)), RtMode::Off);
        assert_eq!(settings.effective_rt(&caps("x", true)), RtMode::Full);
        let raster = RenderSettings::preset(QualityTier::Raster);
        assert_eq!(raster.effective_rt(&caps("x", false)), RtMode::Off);
    }

    #[test]
    fn presets_are_sane_and_get_cheaper_down_the_tiers() {
        for tier in QualityTier::ALL {
            let preset = RenderSettings::preset(tier);
            assert_eq!(preset.tier, tier);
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
        assert!(
            RenderSettings::preset(QualityTier::Extreme).render_scale
                < RenderSettings::preset(QualityTier::Recommended).render_scale
        );
    }

    #[test]
    fn nonsense_settings_are_brought_back_into_range() {
        let wild = RenderSettings {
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
        assert_eq!(settings.render_scale, 0.8);
        assert_eq!(
            settings.shadow_cascades,
            RenderSettings::default().shadow_cascades
        );
    }
}
