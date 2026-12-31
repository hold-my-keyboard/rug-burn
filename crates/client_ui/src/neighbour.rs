//! Which widget the arrows lead to.

use bevy::input_focus::directional_navigation::{AutoNavigationConfig, FocusableArea};
use bevy::input_focus::navigator::find_best_candidate;
use bevy::math::CompassOctant;
use bevy::prelude::*;

/// Share of its height that a widget at the left or right must have in common with this one.
const SAME_LINE: f32 = 0.15;
/// From this share of their heights apart, one widget is over or under the other. At a half they just
/// touch, and the thick edges of two stickers may overlap a little.
const BEYOND: f32 = 0.4;

/// A line with a label at the left. For the arrows the label belongs to the first widget in the line, or
/// they would pass it on their way from something that stands over or under the label.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Labelled;

/// The widget an arrow leads to.
///
/// Left and right stay in the line. Up and down find something as long as there is anything above or
/// below: it need not be straight ahead, but the further it stands aside, the nearer it must be.
pub(super) fn next_widget(
    from: &FocusableArea,
    dir: CompassOctant,
    all: &[FocusableArea],
) -> Option<Entity> {
    let upright = matches!(dir, CompassOctant::North | CompassOctant::South);
    let beyond = |to: &FocusableArea| {
        (to.position.y - from.position.y).abs() >= (to.size.y + from.size.y) * BEYOND
    };
    let candidates: Vec<FocusableArea> = all
        .iter()
        .copied()
        .filter(|to| !upright || beyond(to))
        .collect();
    let config = AutoNavigationConfig {
        min_alignment_factor: if upright { 0.0 } else { SAME_LINE },
        max_search_distance: None,
        prefer_aligned: true,
    };
    find_best_candidate(from, dir, &candidates, &config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::math::CompassOctant::{East, North, South, West};

    /// The match setup, measured in a picture of 1920 x 1080: left, right, top and bottom of each widget.
    /// The labels of the lines belong to their first widgets.
    const SETUP: [(&str, [f32; 4]); 8] = [
        ("deathmatch", [72.0, 282.0, 181.0, 344.0]),
        ("race", [758.0, 970.0, 181.0, 344.0]),
        ("cars", [78.0, 840.0, 437.0, 486.0]),
        ("play to", [78.0, 949.0, 677.0, 739.0]),
        ("shuffle", [78.0, 778.0, 762.0, 818.0]),
        ("roll", [795.0, 949.0, 765.0, 818.0]),
        ("back", [45.0, 194.0, 979.0, 1038.0]),
        ("start", [1043.0, 1875.0, 955.0, 1040.0]),
    ];

    fn go(from: &str, dir: CompassOctant) -> &'static str {
        let mut areas = Vec::new();
        for (index, (_, [left, right, top, bottom])) in (1..).zip(SETUP) {
            areas.push(FocusableArea {
                entity: Entity::from_raw_u32(index).unwrap(),
                position: Vec2::new(left + right, top + bottom) / 2.0,
                size: Vec2::new(right - left, bottom - top),
            });
        }
        let at = SETUP.iter().position(|(name, _)| *name == from).unwrap();
        let next = next_widget(&areas[at], dir, &areas);
        let place = areas.iter().position(|area| Some(area.entity) == next);
        place.map_or("nowhere", |place| SETUP[place].0)
    }

    #[test]
    fn the_last_line_is_no_dead_end() {
        assert_eq!(go("roll", South), "start");
        assert_eq!(go("shuffle", South), "back");
        assert_eq!(go("start", North), "roll");
        assert_eq!(go("back", North), "shuffle");
    }

    #[test]
    fn no_line_is_left_out() {
        assert_eq!(go("deathmatch", South), "cars");
        assert_eq!(go("race", South), "cars");
        assert_eq!(go("cars", South), "play to");
        assert_eq!(go("play to", South), "shuffle");
    }

    #[test]
    fn beside_is_not_below() {
        assert_eq!(go("start", South), "nowhere");
        assert_eq!(go("start", West), "back");
    }

    #[test]
    fn left_and_right_stay_in_the_line() {
        assert_eq!(go("race", East), "nowhere");
        assert_eq!(go("shuffle", East), "roll");
    }
}
