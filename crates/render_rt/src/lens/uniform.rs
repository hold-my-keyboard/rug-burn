//! The numbers behind the look, and how they reach the shaders once per frame.

use super::focus::{KeepSharp, MAX_SPOTS, Optics, nearest_spots};
use super::fx::ScreenFx;
use super::studio::Studio;
use crate::camera::{GameCamera, LensFocus};
use crate::settings::RenderSettings;
use bevy::prelude::*;
use bevy::render::Extract;
use bevy::render::render_resource::ShaderType;
use bevy::render::sync_world::RenderEntity;

/// Automatic exposure, in stops around the camera's own exposure.
mod exposure {
    /// The sunny rug: closing the aperture further than this would make the sun look like a lamp.
    pub const LOWEST: f32 = -1.9;
    /// Under the bed: opening it further would turn the cavern into a grey room.
    pub const HIGHEST: f32 = 3.2;
    pub const BIAS: f32 = 0.0;
    /// Share of a change in brightness that is evened out.
    pub const ADAPTATION: f32 = 0.72;
    /// Speed of closing (into the light) and of opening (into the dark): 1 / seconds. Like an eye,
    /// done with the light after a second or so, and with the dark after two. A sudden glare does
    /// not wait for this, see the reflex in `shaders/exposure.wesl`.
    pub const CLOSING: f32 = 2.4;
    pub const OPENING: f32 = 1.3;
    /// The exposure of a studio is set, not found: nobody has to watch it change.
    pub const BY_HAND: f32 = 12.0;
}

/// Glow around very bright things.
mod bloom {
    /// Of the first level; with the wider ones (`CARRY` in `shaders/bloom_up.wesl`) it is 23 % of
    /// the light above the threshold. At twice as much, a lamp near the car made it look milky.
    pub const INTENSITY: f32 = 0.085;
    /// White paper in the sun ends up near 1.4 after exposure: only what is clearly brighter
    /// glows.
    pub const THRESHOLD: f32 = 2.0;
    pub const KNEE: f32 = 0.5;
}

/// The photographic finish.
mod look {
    pub const VIGNETTE: f32 = 0.24;
    pub const GRAIN: f32 = 0.020;
    pub const SATURATION: f32 = 1.15;
    pub const CONTRAST: f32 = 1.14;
    pub const SPLIT_TONE: f32 = 0.75;
}

const FLAG_DOF: u32 = 1;
const FLAG_BLOOM: u32 = 2;
const FLAG_MOTES: u32 = 4;
const FLAG_CUT: u32 = 8;

/// What the last frame is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum History {
    /// It shows the same thing from nearly the same place.
    Steady,
    /// There is none, or it had another size.
    Empty,
    /// It was taken by a camera somewhere else.
    Cut,
}

/// Mirrors `Lens` in `shaders/base.wesl`; the fields are explained there.
#[derive(ShaderType, Clone, Copy, Debug, Default)]
pub(crate) struct LensUniform {
    up: Vec4,
    range: Vec4,
    tilt: Vec4,
    sizes: Vec4,
    exposure: Vec4,
    timing: Vec4,
    bloom: Vec4,
    look: Vec4,
    fx: Vec4,
    flash_color: Vec4,
    flags: UVec4,
    spots: [Vec4; MAX_SPOTS],
}

impl LensUniform {
    /// Lowest and highest exposure are the same, so the meter has nothing to decide.
    fn set_by_hand(&mut self, studio: Studio) {
        self.exposure = Vec4::new(studio.ev, studio.ev, studio.ev, 0.0);
        self.timing.x = exposure::BY_HAND;
        self.timing.y = exposure::BY_HAND;
        self.bloom.x *= studio.glow.max(0.0);
    }
}

/// Everything about the lens of one camera that comes from the main world.
#[derive(Component, Clone, Debug)]
pub(crate) struct ExtractedLens {
    focus: LensFocus,
    fx: ScreenFx,
    eye: GlobalTransform,
    studio: Option<Studio>,
    spots: Vec<Vec4>,
    pub blur: bool,
    pub bloom: bool,
    pub motion_blur: bool,
    motes: bool,
    grain: bool,
}

impl ExtractedLens {
    pub fn has_effects(&self) -> bool {
        !self.fx.is_idle()
    }

    /// Where the camera is.
    pub fn eye(&self) -> &GlobalTransform {
        &self.eye
    }

    /// `internal` is the size of the 3D picture before the upscaler.
    pub fn uniform(
        &self,
        (output, internal): (UVec2, UVec2),
        time: &Time,
        frame: u32,
        history: History,
    ) -> LensUniform {
        let (size, internal) = (output.as_vec2(), internal.as_vec2());
        let optics = Optics::new(&self.focus, &self.eye, size.y);
        let fx = self.fx.clamped();
        let mut flags = 0;
        if self.blur {
            flags |= FLAG_DOF;
        }
        if self.bloom {
            flags |= FLAG_BLOOM;
        }
        if self.motes {
            flags |= FLAG_MOTES;
        }
        if history == History::Cut {
            flags |= FLAG_CUT;
        }
        let mut spots = [Vec4::ZERO; MAX_SPOTS];
        for (slot, spot) in spots.iter_mut().zip(&self.spots) {
            *slot = *spot;
        }
        let mut lens = LensUniform {
            up: optics.up,
            range: optics.range,
            tilt: optics.tilt,
            sizes: Vec4::new(size.x, size.y, internal.x, internal.y),
            exposure: Vec4::new(
                exposure::LOWEST,
                exposure::HIGHEST,
                exposure::BIAS,
                exposure::ADAPTATION,
            ),
            timing: Vec4::new(
                exposure::CLOSING,
                exposure::OPENING,
                time.delta_secs(),
                time.elapsed_secs_wrapped(),
            ),
            bloom: Vec4::new(
                bloom::INTENSITY,
                bloom::THRESHOLD,
                bloom::KNEE,
                look::VIGNETTE,
            ),
            look: Vec4::new(
                if self.grain { look::GRAIN } else { 0.0 },
                look::SATURATION,
                look::CONTRAST,
                look::SPLIT_TONE,
            ),
            fx: Vec4::new(fx.emp, fx.damage, fx.boost, fx.flash),
            flash_color: fx.flash_color.to_vec4(),
            flags: UVec4::new(
                flags,
                self.spots.len() as u32,
                frame,
                u32::from(history == History::Steady),
            ),
            spots,
        };
        if let Some(studio) = self.studio {
            lens.set_by_hand(studio);
        }
        lens
    }
}

/// Copies the lens of every game camera, and the things it must keep sharp, to the renderer.
pub(crate) fn extract_lens(
    mut commands: Commands,
    settings: Extract<Option<Res<RenderSettings>>>,
    cameras: Extract<
        Query<
            (
                RenderEntity,
                &LensFocus,
                &ScreenFx,
                &GlobalTransform,
                Option<&Studio>,
            ),
            With<GameCamera>,
        >,
    >,
    spots: Extract<Query<(&KeepSharp, &GlobalTransform, &InheritedVisibility)>>,
) {
    let Some(settings) = settings.as_ref() else {
        return;
    };
    let spots: Vec<(Vec3, f32)> = spots
        .iter()
        .filter(|(_, _, visible)| visible.get())
        .map(|(spot, at, _)| (at.translation(), spot.radius))
        .collect();
    for (entity, focus, fx, eye, studio) in &cameras {
        commands.entity(entity).insert(ExtractedLens {
            focus: *focus,
            fx: *fx,
            eye: *eye,
            studio: studio.copied(),
            spots: nearest_spots(eye, &spots),
            blur: settings.lens_blur && focus.strength > 0.0,
            bloom: settings.bloom,
            motion_blur: settings.motion_blur,
            motes: settings.volumetrics,
            grain: settings.film_grain,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL_LIGHT: &str = include_str!("shaders/local_light.wesl");

    /// The value of a constant in a shader.
    fn constant(shader: &str, name: &str) -> f32 {
        let start = format!("const {name}: f32 = ");
        let line = shader.lines().find_map(|line| line.strip_prefix(&start));
        let value = line.and_then(|line| line.trim_end_matches(';').parse().ok());
        value.unwrap_or_else(|| panic!("no number {name}"))
    }

    /// The same maths as in `shaders/local_light.wesl`, with the constants of the shader.
    fn pulled(level: f32) -> f32 {
        let over = level.max(0.0);
        constant(LOCAL_LIGHT, "PULL") * over * over / (over + constant(LOCAL_LIGHT, "SETS_IN"))
    }

    /// Brightness of a pixel after the local exposure, `area` and `own` as they are before it.
    fn burnt_in(area: f32, own: f32) -> f32 {
        let untouched = constant(LOCAL_LIGHT, "UNTOUCHED");
        let t = ((own.log2() - untouched) / -untouched).clamp(0.0, 1.0);
        let most = pulled(own.log2()) + constant(LOCAL_LIGHT, "DETAIL") * t * t * (3.0 - 2.0 * t);
        own * (-pulled(area.log2()).min(most)).exp2()
    }

    #[test]
    fn a_studio_holds_the_exposure_and_dims_the_glow() {
        let mut lens = LensUniform {
            exposure: Vec4::new(exposure::LOWEST, exposure::HIGHEST, 0.0, 0.7),
            timing: Vec4::new(3.5, 1.3, 0.016, 5.0),
            bloom: Vec4::new(0.10, 1.7, 0.6, 0.24),
            ..default()
        };
        lens.set_by_hand(Studio {
            ev: -0.5,
            glow: 0.5,
            haze: 0.0,
        });
        assert_eq!(lens.exposure, Vec4::new(-0.5, -0.5, -0.5, 0.0));
        // The clock and the shape of the glow stay as they are.
        assert_eq!((lens.timing.z, lens.timing.w), (0.016, 5.0));
        assert_eq!(lens.bloom, Vec4::new(0.05, 1.7, 0.6, 0.24));
        lens.set_by_hand(Studio::default());
        assert_eq!(lens.exposure.x, 0.0);
    }

    #[test]
    fn a_window_keeps_its_shapes() {
        // The bright room seen from under the bed, with the exposure wide open: log2(14) = 3.807,
        // 0.8 * 3.807^2 / 4.307 = 2.692 stops, 14 / 2^2.692 = 2.166.
        assert!((burnt_in(14.0, 14.0) - 2.166).abs() < 0.01);
        // Something in it that is a sixth darker stays a sixth darker.
        let ratio = burnt_in(14.0, 11.67) / burnt_in(14.0, 14.0);
        assert!((ratio - 11.67 / 14.0).abs() < 1.0e-3, "{ratio}");
    }

    #[test]
    fn the_dark_and_the_small_are_left_alone() {
        // A dark car in front of that window, and a glint on a car in the shade.
        assert_eq!(burnt_in(14.0, 0.2), 0.2);
        assert_eq!(burnt_in(0.4, 30.0), 30.0);
    }

    #[test]
    fn brighter_stays_brighter() {
        for area in [0.5, 1.0, 2.0, 4.0, 14.0, 48.0] {
            let mut last = 0.0;
            for step in -40..70 {
                let own = (step as f32 * 0.1).exp2();
                let shown = burnt_in(area, own);
                assert!(shown >= last, "area {area}, {own}: {shown} after {last}");
                last = shown;
            }
        }
    }

    /// The exposure after every frame of a sixtieth of a second, the same way as `resolve` in
    /// `shaders/exposure.wesl` and with its constants.
    fn follow(targets: impl Iterator<Item = f32>, start: f32) -> Vec<f32> {
        let number = |name: &str| constant(include_str!("shaders/exposure.wesl"), name);
        let share = |rate: f32| 1.0 - (-rate / 60.0).exp();
        let (mut used_to, mut reflex) = (start, 0.0_f32);
        let mut shown = Vec::new();
        for target in targets {
            let rate = if target > used_to {
                exposure::OPENING
            } else {
                exposure::CLOSING
            };
            let slowest = used_to - number("CLOSES_AT_MOST") / 60.0;
            used_to = (used_to + (target - used_to) * share(rate)).max(slowest);
            let glare =
                (target - used_to + number("DAZZLES")).clamp(-number("STRONGEST_REFLEX"), 0.0);
            let haste = number(if glare < reflex {
                "REFLEX_IN"
            } else {
                "REFLEX_OUT"
            });
            reflex += (glare - reflex) * share(haste);
            shown.push(used_to + reflex);
        }
        shown
    }

    #[test]
    fn a_blast_is_answered_at_once_and_soon_forgotten() {
        // Under the bed, wide open at 3.2 stops; for a tenth of a second the light of a blast
        // calls for -0.5.
        let shown = follow([-0.5; 6].into_iter().chain([3.2; 30]), 3.2);
        // One and a half stops darker after two frames.
        assert!(shown[1] < 1.7, "{shown:?}");
        // A quarter of a second after its end, the dark under the bed can be seen again.
        assert!(shown[20] > 2.5, "{shown:?}");
    }

    #[test]
    fn coming_out_into_the_sun_does_not_flicker() {
        // From under the bed onto the sunny rug at once, the hardest change there is.
        let shown = follow([-1.0; 120].into_iter(), 3.2);
        // Most of the way in a third of a second, all of it in two.
        assert!(shown[19] < 0.4, "{shown:?}");
        assert!((shown[119] + 1.0).abs() < 0.15, "{shown:?}");
        // The reflex lets go a little later than the slow part takes over: the picture may get
        // brighter again by a tenth of a stop, but not by more.
        let mut darkest = f32::MAX;
        for ev in shown {
            darkest = darkest.min(ev);
            assert!(ev < darkest + 0.1, "{ev} after {darkest}");
        }
    }

    #[test]
    fn a_blast_glows_without_filling_the_picture() {
        // Every level of the glow at its brightest. It came to 3.6 when a blast turned the whole
        // picture white.
        let carry = constant(include_str!("shaders/bloom_up.wesl"), "CARRY");
        let brightest = constant(include_str!("shaders/bloom_first.wesl"), "BRIGHTEST");
        let levels: f32 = (0..7).map(|level| carry.powi(level)).sum();
        // 7 * 0.085 * 2.72 = 1.62 where all is on fire; a fifth of the picture gives a third.
        assert!(brightest * bloom::INTENSITY * levels < 1.7);
        assert!(bloom::INTENSITY * levels < 0.25);
    }
}
