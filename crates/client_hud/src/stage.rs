//! Where instruments sit and how big they are.

use super::ink::{Ink, Pen};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use client_base::prefs::HudPrefs;
use client_camera::View;
use client_ui::{ViewMetrics, space};
use core_sim::prelude::*;

/// Free edge around the instruments.
const MARGIN: f32 = space::XL;
/// Seconds the instruments take to slide in when a car appears.
const ENTRANCE: f32 = 0.35;
/// How far they come from.
const TRAVEL: f32 = 70.0;
/// Half the width of the match bar, and its height with everything that hangs below it.
const BAR: Vec2 = Vec2::new(360.0, 104.0);
/// Width of all plates of the dashboard together, and the height of the ones in the middle.
const PLATES: Vec2 = Vec2::new(1170.0, 162.0);

/// Layout of this frame, in design pixels.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Stage {
    /// The centred 21:9 area without its margin.
    pub area: Rect,
    pub scale: f32,
    pub opacity: f32,
    /// Only what is needed to drive and shoot.
    pub minimal: bool,
    /// Match time in seconds, stands still while the game is paused.
    pub now: f32,
    pub dt: f32,
    /// 0..1: how far the instruments of the car have slid in. 0 without a car.
    entrance: f32,
}

/// A place on the edge of the area that instruments hang on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Center,
    BottomLeft,
    Bottom,
    BottomRight,
}

impl Stage {
    pub fn new(metrics: &ViewMetrics, prefs: &HudPrefs) -> Self {
        let size = metrics.size.max(Vec2::ONE);
        let half = Vec2::new(metrics.safe_width.min(size.x), size.y) / 2.0;
        Self {
            area: Rect::from_center_half_size(size / 2.0, (half - MARGIN).max(Vec2::ZERO)),
            scale: prefs.scale.clamp(0.5, 2.0),
            opacity: prefs.opacity.clamp(0.1, 1.0),
            minimal: prefs.minimal,
            ..default()
        }
    }

    /// From the left edge of the area to the right one, in design pixels of the instruments.
    pub fn width(&self) -> f32 {
        self.area.width() / self.scale.max(0.1)
    }

    /// How much lower something this wide has to hang in an upper corner, so that it does not run
    /// into the match bar. Matters with large instruments in a narrow window.
    pub fn below_bar(&self, width: f32) -> f32 {
        let tight = self.width() / 2.0 - BAR.x < width;
        if tight { BAR.y } else { 0.0 }
    }

    /// The same for something in the middle of the lower edge, between the plates of the dashboard.
    pub fn above_plates(&self, width: f32) -> f32 {
        let tight = self.width() - PLATES.x < width && !self.minimal;
        if tight { PLATES.y } else { 0.0 }
    }

    pub fn point(&self, anchor: Anchor) -> Vec2 {
        let (low, mid, high) = (self.area.min, self.area.center(), self.area.max);
        match anchor {
            Anchor::TopLeft => low,
            Anchor::Top => Vec2::new(mid.x, low.y),
            Anchor::TopRight => Vec2::new(high.x, low.y),
            Anchor::Center => mid,
            Anchor::BottomLeft => Vec2::new(low.x, high.y),
            Anchor::Bottom => Vec2::new(mid.x, high.y),
            Anchor::BottomRight => high,
        }
    }
}

/// The sheet to draw on together with the layout.
#[derive(SystemParam)]
pub struct Canvas<'w> {
    pub ink: ResMut<'w, Ink>,
    pub stage: Res<'w, Stage>,
}

impl Canvas<'_> {
    /// A pen for something that hangs on the edge of the screen. X points right and Y down, so at
    /// the right edge X is negative.
    pub fn hung(&mut self, anchor: Anchor) -> Pen<'_> {
        let stage = *self.stage;
        self.ink
            .pen(stage.point(anchor), stage.scale, stage.opacity)
    }

    /// The same for instruments of the car: they slide in when it appears.
    pub fn instrument(&mut self, anchor: Anchor) -> Pen<'_> {
        let stage = *self.stage;
        let late = (1.0 - stage.entrance).powi(3);
        let origin = stage.point(anchor) + Vec2::Y * TRAVEL * late;
        let alpha = stage.opacity * stage.entrance.min(1.0);
        self.ink.pen(origin, stage.scale, alpha)
    }

    /// A pen for a mark at this place of the window, for things that belong to the world.
    pub fn spot(&mut self, at: Vec2) -> Pen<'_> {
        let stage = *self.stage;
        self.ink.pen(at, stage.scale, stage.opacity)
    }
}

pub fn set_stage(
    time: Res<Time>,
    metrics: Res<ViewMetrics>,
    prefs: Res<HudPrefs>,
    view: Res<View>,
    cars: Query<(), With<LocalVehicle>>,
    mut stage: ResMut<Stage>,
) {
    let dt = time.delta_secs();
    // `Off` is a camera from the command line, for pictures of the instruments.
    let at_the_wheel = !cars.is_empty() && matches!(*view, View::Drive | View::Off);
    let step = if at_the_wheel { dt } else { -dt } / ENTRANCE;
    let entrance = if cars.is_empty() {
        0.0
    } else {
        (stage.entrance + step).clamp(0.0, 1.0)
    };
    *stage = Stage {
        now: time.elapsed_secs(),
        dt,
        entrance,
        ..Stage::new(&metrics, &prefs)
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stage(width: f32) -> Stage {
        let metrics = ViewMetrics {
            size: Vec2::new(width, 1080.0),
            safe_width: width.min(2520.0),
        };
        Stage::new(&metrics, &HudPrefs::default())
    }

    #[test]
    fn large_instruments_make_room_for_each_other() {
        let mut stage = stage(1920.0);
        assert_eq!(
            (stage.below_bar(540.0), stage.above_plates(500.0)),
            (0.0, 0.0)
        );
        stage.scale = 1.3;
        assert!(stage.below_bar(540.0) > 0.0 && stage.above_plates(500.0) > 0.0);
        assert_eq!(stage.above_plates(200.0), 0.0);
    }

    #[test]
    fn instruments_stay_in_the_middle_of_a_very_wide_window() {
        // Two 4K monitors side by side are 32:9.
        let wide = stage(3840.0);
        assert_eq!(wide.point(Anchor::Top).x, 1920.0);
        assert_eq!(wide.area.width(), 2520.0 - 2.0 * MARGIN);
        assert!(wide.point(Anchor::BottomLeft).x > 600.0);
        let normal = stage(1920.0);
        assert_eq!(normal.point(Anchor::TopLeft), Vec2::splat(MARGIN));
        assert_eq!(normal.point(Anchor::BottomRight), Vec2::new(1880.0, 1040.0));
    }
}
