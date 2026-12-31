//! Small pictures in one colour. Drawn white, tinted where they are used.

use super::{Shape, Sketch};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use std::f32::consts::TAU;

/// The grid icons are drawn on, in design pixels.
const GRID: f32 = 64.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// Deathmatch: a wrecked car's crossed spanner and bolt.
    Wreck,
    /// Team Demolition: two flags.
    Teams,
    /// King of the Dresser.
    Crown,
    /// Race-to-Kill: chequered flag.
    Flag,
    Trophy,
    Star,
    Heart,
    Shield,
    Clock,
    Target,
    Flame,
    Bolt,
    /// Random.
    Dice,
    Gear,
    Wrench,
    People,
    Person,
    Robot,
    Globe,
    House,
    Play,
    Pause,
    Exit,
    Tick,
    Cross,
    Plus,
    Copy,
    Screen,
    Speaker,
    Gamepad,
    Mouse,
    Keyboard,
    Gauge,
    Car,
    Lock,
    Warning,
    Medal,
}

impl Icon {
    pub const ALL: [Self; 37] = [
        Self::Wreck,
        Self::Teams,
        Self::Crown,
        Self::Flag,
        Self::Trophy,
        Self::Star,
        Self::Heart,
        Self::Shield,
        Self::Clock,
        Self::Target,
        Self::Flame,
        Self::Bolt,
        Self::Dice,
        Self::Gear,
        Self::Wrench,
        Self::People,
        Self::Person,
        Self::Robot,
        Self::Globe,
        Self::House,
        Self::Play,
        Self::Pause,
        Self::Exit,
        Self::Tick,
        Self::Cross,
        Self::Plus,
        Self::Copy,
        Self::Screen,
        Self::Speaker,
        Self::Gamepad,
        Self::Mouse,
        Self::Keyboard,
        Self::Gauge,
        Self::Car,
        Self::Lock,
        Self::Warning,
        Self::Medal,
    ];

    /// What is filled, and what is cut out of it again.
    fn parts(self) -> Vec<(Shape, bool)> {
        let v = Vec2::new;
        let solid = |shape: Shape| (shape, true);
        let hole = |shape: Shape| (shape, false);
        let mid = Vec2::splat(GRID / 2.0);
        match self {
            Self::Wreck => {
                // A skull made of car parts: round head, wheel eyes, grille teeth.
                let mut parts = vec![
                    solid(Shape::circle(v(32.0, 27.0), 21.0)),
                    solid(Shape::block(v(20.0, 38.0), v(24.0, 18.0), 5.0)),
                    hole(Shape::circle(v(23.5, 28.0), 6.4)),
                    hole(Shape::circle(v(40.5, 28.0), 6.4)),
                    hole(Shape::polygon(&[
                        v(32.0, 34.0),
                        v(28.8, 40.0),
                        v(35.2, 40.0),
                    ])),
                ];
                for x in [26.0, 32.0, 38.0] {
                    parts.push(hole(Shape::line(&[v(x, 47.0), v(x, 56.0)], 2.6)));
                }
                parts
            }
            Self::Teams => {
                let flag = |x: f32, side: f32| {
                    let pole = Shape::line(&[v(x, 10.0), v(x, 56.0)], 5.0);
                    let cloth = Shape::polygon(&[
                        v(x, 10.0),
                        v(x + 22.0 * side, 14.0),
                        v(x + 16.0 * side, 22.0),
                        v(x + 22.0 * side, 30.0),
                        v(x, 34.0),
                    ]);
                    pole.and(cloth)
                };
                vec![solid(flag(37.5, 1.0)), solid(flag(26.5, -1.0))]
            }
            Self::Crown => vec![
                solid(Shape::polygon(&[
                    v(8.0, 18.0),
                    v(20.0, 32.0),
                    v(32.0, 12.0),
                    v(44.0, 32.0),
                    v(56.0, 18.0),
                    v(51.0, 46.0),
                    v(13.0, 46.0),
                ])),
                solid(Shape::block(v(13.0, 49.0), v(38.0, 6.5), 3.0)),
                solid(Shape::circle(v(8.0, 16.0), 4.0)),
                solid(Shape::circle(v(32.0, 10.0), 4.0)),
                solid(Shape::circle(v(56.0, 16.0), 4.0)),
            ],
            Self::Flag => {
                let mut parts = vec![
                    solid(Shape::line(&[v(12.0, 8.0), v(12.0, 57.0)], 5.0)),
                    solid(Shape::block(v(12.0, 9.0), v(43.0, 30.0), 2.0)),
                ];
                for row in 0..3 {
                    for column in 0..4 {
                        if (row + column) % 2 == 1 {
                            let at = v(15.5 + column as f32 * 9.4, 11.5 + row as f32 * 8.4);
                            parts.push(hole(Shape::block(at, v(9.4, 8.4), 0.0)));
                        }
                    }
                }
                parts
            }
            Self::Trophy => vec![
                solid(Shape::arc(v(18.0, 20.0), 9.0, 180.0, 360.0, 5.0)),
                solid(Shape::arc(v(46.0, 20.0), 9.0, 0.0, 180.0, 5.0)),
                solid(Shape::polygon(&[
                    v(17.0, 8.0),
                    v(47.0, 8.0),
                    v(45.0, 26.0),
                    v(38.0, 36.0),
                    v(26.0, 36.0),
                    v(19.0, 26.0),
                ])),
                solid(Shape::block(v(28.5, 34.0), v(7.0, 14.0), 1.0)),
                solid(Shape::block(v(18.0, 46.0), v(28.0, 9.0), 3.0)),
            ],
            Self::Star => vec![solid(Shape::star(v(32.0, 34.0), 27.0, 12.0, 5).grown(1.5))],
            Self::Heart => vec![solid(
                Shape::circle(v(21.5, 24.0), 12.5)
                    .and(Shape::circle(v(42.5, 24.0), 12.5))
                    .and(Shape::polygon(&[
                        v(11.0, 30.5),
                        v(32.0, 22.0),
                        v(53.0, 30.5),
                        v(32.0, 55.0),
                    ])),
            )],
            Self::Shield => vec![solid(Shape::polygon(&[
                v(32.0, 7.0),
                v(54.0, 14.0),
                v(52.0, 34.0),
                v(44.0, 47.0),
                v(32.0, 57.0),
                v(20.0, 47.0),
                v(12.0, 34.0),
                v(10.0, 14.0),
            ]))],
            Self::Clock => vec![
                solid(Shape::circle(v(32.0, 34.0), 24.0)),
                solid(Shape::block(v(27.0, 4.0), v(10.0, 7.0), 2.0)),
                hole(Shape::circle(v(32.0, 34.0), 18.0)),
                solid(Shape::line(
                    &[v(32.0, 22.0), v(32.0, 35.0), v(41.0, 40.0)],
                    5.0,
                )),
            ],
            Self::Target => vec![
                solid(Shape::circle(mid, 25.0)),
                hole(Shape::circle(mid, 18.5)),
                solid(Shape::circle(mid, 12.0)),
                hole(Shape::circle(mid, 5.5)),
            ],
            Self::Flame => vec![
                solid(Shape::polygon(&[
                    v(33.0, 5.0),
                    v(44.0, 20.0),
                    v(47.0, 16.0),
                    v(53.0, 34.0),
                    v(47.0, 50.0),
                    v(32.0, 58.0),
                    v(17.0, 50.0),
                    v(11.0, 35.0),
                    v(18.0, 21.0),
                    v(23.0, 28.0),
                ])),
                hole(Shape::polygon(&[
                    v(33.0, 31.0),
                    v(41.0, 42.0),
                    v(37.0, 51.0),
                    v(28.0, 51.0),
                    v(24.0, 43.0),
                ])),
            ],
            Self::Bolt => vec![solid(Shape::polygon(&[
                v(36.0, 5.0),
                v(13.0, 36.0),
                v(28.0, 36.0),
                v(24.0, 59.0),
                v(51.0, 25.0),
                v(35.0, 25.0),
                v(43.0, 5.0),
            ]))],
            Self::Dice => {
                let mut parts = vec![solid(
                    Shape::block(v(10.0, 10.0), v(44.0, 44.0), 9.0).turned(10.0, mid),
                )];
                for (x, y) in [
                    (21.0, 21.0),
                    (43.0, 21.0),
                    (32.0, 32.0),
                    (21.0, 43.0),
                    (43.0, 43.0),
                ] {
                    parts.push(hole(Shape::circle(v(x, y), 4.6).turned(10.0, mid)));
                }
                parts
            }
            Self::Gear => {
                let mut teeth = Shape::circle(mid, 19.0);
                for i in 0..8 {
                    let tooth = Shape::block(v(27.0, 5.0), v(10.0, 14.0), 2.5);
                    teeth = teeth.and(tooth.turned(i as f32 * 45.0, mid));
                }
                vec![solid(teeth), hole(Shape::circle(mid, 8.5))]
            }
            Self::Wrench => vec![
                solid(Shape::line(&[v(16.0, 48.0), v(40.0, 24.0)], 11.0)),
                solid(Shape::circle(v(43.0, 21.0), 14.0)),
                hole(Shape::block(v(38.0, 1.0), v(10.0, 19.0), 1.0).turned(45.0, v(43.0, 21.0))),
                hole(Shape::circle(v(17.0, 47.0), 2.6)),
            ],
            Self::People => vec![
                solid(Shape::circle(v(44.0, 21.0), 8.5)),
                solid(Shape::block(v(33.0, 32.0), v(25.0, 23.0), 10.0)),
                hole(Shape::circle(v(24.0, 20.0), 14.0)),
                hole(Shape::block(v(5.0, 31.0), v(38.0, 30.0), 15.0)),
                solid(Shape::circle(v(24.0, 20.0), 11.0)),
                solid(Shape::block(v(8.0, 34.0), v(32.0, 22.0), 11.0)),
            ],
            Self::Person => vec![
                solid(Shape::circle(v(32.0, 19.0), 12.5)),
                solid(Shape::block(v(12.0, 35.0), v(40.0, 22.0), 13.0)),
            ],
            Self::Robot => vec![
                solid(Shape::line(&[v(32.0, 8.0), v(32.0, 18.0)], 4.0)),
                solid(Shape::circle(v(32.0, 8.0), 4.5)),
                solid(Shape::block(v(12.0, 18.0), v(40.0, 34.0), 8.0)),
                solid(Shape::block(v(5.0, 28.0), v(6.0, 14.0), 3.0)),
                solid(Shape::block(v(53.0, 28.0), v(6.0, 14.0), 3.0)),
                hole(Shape::circle(v(23.5, 31.0), 5.0)),
                hole(Shape::circle(v(40.5, 31.0), 5.0)),
                hole(Shape::line(&[v(23.0, 43.0), v(41.0, 43.0)], 4.0)),
            ],
            Self::Globe => {
                let ring = |stretch: f32, width: f32| {
                    let points: Vec<Vec2> = (0..=40)
                        .map(|i| {
                            let a = i as f32 / 40.0 * TAU;
                            mid + v(a.sin() * 22.0 * stretch, -a.cos() * 22.0)
                        })
                        .collect();
                    Shape::line(&points, width)
                };
                vec![
                    solid(ring(1.0, 5.0)),
                    solid(ring(0.45, 4.0)),
                    solid(Shape::line(&[v(10.0, 32.0), v(54.0, 32.0)], 4.0)),
                    solid(Shape::line(&[v(14.0, 21.0), v(50.0, 21.0)], 3.4)),
                    solid(Shape::line(&[v(14.0, 43.0), v(50.0, 43.0)], 3.4)),
                ]
            }
            Self::House => vec![
                solid(Shape::polygon(&[v(32.0, 8.0), v(58.0, 32.0), v(6.0, 32.0)]).grown(1.5)),
                solid(Shape::block(v(14.0, 28.0), v(36.0, 28.0), 3.0)),
                hole(Shape::block(v(27.0, 38.0), v(10.0, 18.5), 1.5)),
            ],
            Self::Play => vec![solid(
                Shape::polygon(&[v(18.0, 12.0), v(52.0, 32.0), v(18.0, 52.0)]).grown(3.0),
            )],
            Self::Pause => vec![
                solid(Shape::block(v(15.0, 11.0), v(12.5, 42.0), 4.0)),
                solid(Shape::block(v(36.5, 11.0), v(12.5, 42.0), 4.0)),
            ],
            Self::Exit => vec![
                solid(Shape::block(v(10.0, 8.0), v(28.0, 48.0), 5.0)),
                hole(Shape::block(v(17.0, 15.0), v(21.5, 34.0), 1.0)),
                hole(Shape::block(v(30.0, 22.0), v(10.0, 20.0), 0.0)),
                solid(Shape::line(&[v(27.0, 32.0), v(50.0, 32.0)], 6.0)),
                solid(Shape::polygon(&[
                    v(44.0, 20.0),
                    v(58.0, 32.0),
                    v(44.0, 44.0),
                ])),
            ],
            Self::Tick => vec![solid(Shape::line(
                &[v(12.0, 34.0), v(26.0, 48.0), v(52.0, 17.0)],
                10.0,
            ))],
            Self::Cross => vec![
                solid(Shape::line(&[v(15.0, 15.0), v(49.0, 49.0)], 10.0)),
                solid(Shape::line(&[v(49.0, 15.0), v(15.0, 49.0)], 10.0)),
            ],
            Self::Plus => vec![
                solid(Shape::line(&[v(32.0, 12.0), v(32.0, 52.0)], 10.0)),
                solid(Shape::line(&[v(12.0, 32.0), v(52.0, 32.0)], 10.0)),
            ],
            Self::Copy => vec![
                solid(Shape::block(v(9.0, 8.0), v(32.0, 38.0), 5.0)),
                hole(Shape::block(v(15.0, 14.0), v(20.0, 26.0), 1.0)),
                hole(Shape::block(v(19.0, 15.0), v(39.0, 45.0), 8.0)),
                solid(Shape::block(v(22.0, 18.0), v(33.0, 39.0), 5.0)),
            ],
            Self::Screen => vec![
                solid(Shape::block(v(5.0, 10.0), v(54.0, 35.0), 5.0)),
                hole(Shape::block(v(11.0, 16.0), v(42.0, 23.0), 1.5)),
                solid(Shape::block(v(27.0, 44.0), v(10.0, 8.0), 0.0)),
                solid(Shape::block(v(18.0, 50.0), v(28.0, 6.0), 3.0)),
            ],
            Self::Speaker => vec![
                solid(Shape::polygon(&[
                    v(7.0, 23.0),
                    v(18.0, 23.0),
                    v(33.0, 10.0),
                    v(33.0, 54.0),
                    v(18.0, 41.0),
                    v(7.0, 41.0),
                ])),
                solid(Shape::arc(v(33.0, 32.0), 11.0, 45.0, 135.0, 5.0)),
                solid(Shape::arc(v(33.0, 32.0), 21.0, 45.0, 135.0, 5.0)),
            ],
            Self::Gamepad => vec![
                solid(Shape::block(v(8.0, 18.0), v(48.0, 24.0), 12.0)),
                solid(Shape::circle(v(15.0, 39.0), 10.0)),
                solid(Shape::circle(v(49.0, 39.0), 10.0)),
                hole(Shape::line(&[v(15.5, 30.0), v(26.5, 30.0)], 4.0)),
                hole(Shape::line(&[v(21.0, 24.5), v(21.0, 35.5)], 4.0)),
                hole(Shape::circle(v(41.0, 33.0), 3.2)),
                hole(Shape::circle(v(47.5, 26.5), 3.2)),
            ],
            Self::Mouse => vec![
                solid(Shape::block(v(16.0, 6.0), v(32.0, 52.0), 16.0)),
                hole(Shape::line(&[v(32.0, 16.0), v(32.0, 25.0)], 5.0)),
            ],
            Self::Keyboard => {
                let mut parts = vec![solid(Shape::block(v(3.0, 15.0), v(58.0, 34.0), 6.0))];
                for row in 0..2 {
                    for column in 0..6 {
                        let at = v(9.0 + column as f32 * 8.2, 21.0 + row as f32 * 8.2);
                        parts.push(hole(Shape::block(at, v(5.2, 5.2), 1.0)));
                    }
                }
                parts.push(hole(Shape::block(v(18.0, 38.0), v(28.0, 5.2), 1.0)));
                parts
            }
            Self::Gauge => vec![
                solid(Shape::arc(v(32.0, 38.0), 23.0, -115.0, 115.0, 6.5)),
                solid(Shape::polygon(&[
                    v(28.0, 35.0),
                    v(47.0, 20.0),
                    v(36.0, 41.0),
                ])),
                solid(Shape::circle(v(32.0, 38.0), 5.5)),
            ],
            Self::Car => vec![
                solid(Shape::polygon(&[
                    v(5.0, 33.0),
                    v(18.0, 30.0),
                    v(26.0, 18.0),
                    v(44.0, 18.0),
                    v(51.0, 30.0),
                    v(59.0, 33.0),
                    v(59.0, 44.0),
                    v(5.0, 44.0),
                ])),
                hole(Shape::polygon(&[
                    v(24.0, 30.0),
                    v(29.0, 22.5),
                    v(41.0, 22.5),
                    v(45.0, 30.0),
                ])),
                hole(Shape::circle(v(18.0, 44.0), 10.5)),
                hole(Shape::circle(v(46.0, 44.0), 10.5)),
                solid(Shape::circle(v(18.0, 44.0), 7.6)),
                solid(Shape::circle(v(46.0, 44.0), 7.6)),
            ],
            Self::Lock => vec![
                solid(Shape::arc(v(32.0, 25.0), 12.0, -95.0, 95.0, 7.0)),
                solid(Shape::block(v(12.0, 27.0), v(40.0, 29.0), 6.0)),
                hole(Shape::circle(v(32.0, 39.0), 4.5)),
                hole(Shape::line(&[v(32.0, 40.0), v(32.0, 47.0)], 4.0)),
            ],
            Self::Warning => vec![
                solid(Shape::polygon(&[v(32.0, 10.0), v(56.0, 52.0), v(8.0, 52.0)]).grown(4.0)),
                hole(Shape::line(&[v(32.0, 24.0), v(32.0, 37.0)], 6.0)),
                hole(Shape::circle(v(32.0, 47.0), 3.6)),
            ],
            Self::Medal => vec![
                solid(Shape::polygon(&[
                    v(14.0, 5.0),
                    v(27.0, 5.0),
                    v(36.0, 26.0),
                    v(25.0, 30.0),
                ])),
                solid(Shape::polygon(&[
                    v(50.0, 5.0),
                    v(37.0, 5.0),
                    v(28.0, 26.0),
                    v(39.0, 30.0),
                ])),
                solid(Shape::circle(v(32.0, 41.0), 17.5)),
                hole(Shape::circle(v(32.0, 41.0), 12.5)),
                solid(Shape::star(v(32.0, 42.0), 10.0, 4.4, 5)),
            ],
        }
    }

    fn draw(self) -> Image {
        let mut sketch = Sketch::new(Vec2::splat(GRID));
        sketch.cut_outs(&self.parts());
        sketch.finish(Color::WHITE)
    }
}

/// An icon in a square of `size` design pixels.
pub fn icon(icon: Icon, size: f32, tint: Color) -> impl Bundle {
    (
        IconNode(icon),
        Node {
            width: px(size),
            height: px(size),
            flex_shrink: 0.0,
            ..default()
        },
        ImageNode {
            color: tint,
            ..default()
        },
        Pickable::IGNORE,
    )
}

/// Shows an icon; change it to show another.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct IconNode(pub Icon);

#[derive(Resource, Default)]
struct Icons(HashMap<Icon, Handle<Image>>);

fn show(
    mut nodes: Query<(&IconNode, &mut ImageNode), Changed<IconNode>>,
    mut icons: ResMut<Icons>,
    mut images: ResMut<Assets<Image>>,
) {
    for (IconNode(icon), mut node) in &mut nodes {
        node.image = icons
            .0
            .entry(*icon)
            .or_insert_with(|| images.add(icon.draw()))
            .clone();
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Icons>()
        .add_systems(PostUpdate, show.before(bevy::ui::UiSystems::Prepare));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_fits_its_grid() {
        for icon in Icon::ALL {
            for (shape, _) in icon.parts() {
                let b = shape.bounds();
                assert!(
                    b.min.cmpge(Vec2::splat(-1.0)).all()
                        && b.max.cmple(Vec2::splat(GRID + 1.0)).all(),
                    "{icon:?} reaches {b:?}"
                );
            }
        }
    }
}
