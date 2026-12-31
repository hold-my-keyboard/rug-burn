//! Names that float over the cars of the stage: who is who in the lobby and on the podium.

use super::stage::{Shown, Stage, View};
use bevy::prelude::*;
use client_cars::vehicles::VehicleModel;
use client_ui::*;
use render_rt::prelude::GameCamera;

/// Room above the roof of a car for its weapon, in world units.
const LIFT: f32 = 1.7;
/// The top of a tag is this much above the point it belongs to, in pixels of the interface.
const ABOVE: f32 = 80.0;
/// Room between two tags.
const GAP: f32 = 8.0;
/// How fast a tag makes way for another one, per second.
const GLIDE: f32 = 9.0;

/// A tag over display car number `car`. Spawn it as a child of a [`tag_layer`].
#[derive(Component, Clone, Copy, Debug)]
#[require(Node, Raised)]
pub struct NameTag {
    pub car: usize,
}

/// How far a tag has moved up to keep clear of the ones in front of it, once it is on the screen.
#[derive(Component, Clone, Copy, Debug, Default)]
struct Raised(Option<f32>);

/// The layer that holds the tags: over the 3D scene and under every screen.
pub fn tag_layer() -> impl Bundle {
    (
        Name::new("Name tags"),
        GlobalZIndex(-1),
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        Pickable::IGNORE,
    )
}

pub fn name_tag(car: usize, name: &str, detail: &str, tint: Color) -> impl Bundle + use<> {
    (
        NameTag { car },
        Node {
            position_type: PositionType::Absolute,
            width: px(0),
            justify_content: JustifyContent::Center,
            ..default()
        },
        Visibility::Hidden,
        Pickable::IGNORE,
        children![(
            Node {
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                padding: UiRect::axes(px(18), px(6)),
                border: UiRect::all(px(edge::NORMAL)),
                border_radius: BorderRadius::all(px(radius::MEDIUM)),
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(tint),
            BorderColor::all(color::INK),
            BoxShadow::new(color::INK, px(0), px(5), px(0), px(0)),
            children![
                (
                    display(name.to_owned(), size::BODY, color::INK),
                    TextLayout::new(Justify::Center, LineBreak::NoWrap),
                ),
                (
                    text(detail.to_owned(), Face::Regular, size::CAPTION, color::INK),
                    TextLayout::new(Justify::Center, LineBreak::NoWrap),
                ),
            ],
        )],
    )
}

/// How far up a tag has to go until it touches none of those that have their place already.
fn way_up(tag: Rect, taken: &[Rect]) -> f32 {
    let mut up = 0.0;
    // Every step passes at least one of them for good.
    for _ in taken {
        let in_the_way = taken.iter().find(|other| {
            tag.min.x < other.max.x + GAP
                && other.min.x < tag.max.x + GAP
                && tag.min.y - up < other.max.y + GAP
                && other.min.y < tag.max.y - up + GAP
        });
        let Some(other) = in_the_way else { break };
        // A hair more than the gap, or rounding could find the same one again.
        up = tag.max.y + GAP + 0.1 - other.min.y;
    }
    up
}

fn follow(
    time: Res<Time<Real>>,
    camera: Query<(&Camera, &GlobalTransform), With<GameCamera>>,
    cars: Query<(&Shown, &VehicleModel, &GlobalTransform)>,
    scale: Res<UiScale>,
    stage: Res<Stage>,
    papers: Query<&ComputedNode>,
    mut tags: Query<(&NameTag, &Children, &mut Raised, &mut Node, &mut Visibility)>,
) {
    let Ok((camera, eye)) = camera.single() else {
        return;
    };
    let in_view = matches!(stage.view, View::LineUp | View::Podium);
    let ease = 1.0 - (-GLIDE * time.delta_secs()).exp();
    // The first cars are in front: their tags stay where they belong, the others make way.
    let mut tags: Vec<_> = tags.iter_mut().collect();
    tags.sort_by_key(|(tag, ..)| tag.car);
    let mut taken: Vec<Rect> = Vec::with_capacity(tags.len());
    for (tag, children, mut raised, mut node, mut shown) in tags {
        let spot = cars
            .iter()
            .filter(|_| in_view)
            .find(|(Shown(index), ..)| *index == tag.car)
            .and_then(|(_, model, car)| {
                let roof = model.0.shell.spec().size.y + LIFT;
                camera
                    .world_to_viewport(eye, car.translation() + Vec3::Y * roof)
                    .ok()
            });
        // The size is known once the tag was laid out for the first time.
        let size = children
            .first()
            .and_then(|paper| papers.get(*paper).ok())
            .map(|paper| paper.size() * paper.inverse_scale_factor())
            .filter(|size| size.x > 0.0);
        let (Some(spot), Some(size)) = (spot, size) else {
            shown.set_if_neq(Visibility::Hidden);
            raised.0 = None;
            continue;
        };
        let middle = spot / scale.0 - Vec2::Y * ABOVE;
        let corner = middle - Vec2::X * size.x / 2.0;
        let place = Rect::from_corners(corner, corner + size);
        let up = way_up(place, &taken);
        taken.push(Rect::from_corners(
            corner - Vec2::Y * up,
            corner + size - Vec2::Y * up,
        ));
        // Somebody new takes the right place at once.
        let now = raised.0.map_or(up, |now| now + (up - now) * ease);
        raised.0 = Some(now);
        // Whole pixels keep the letters still while the camera drifts.
        let (left, top) = (px(middle.x.round()), px((middle.y - now).round()));
        if node.left != left || node.top != top {
            node.left = left;
            node.top = top;
        }
        shown.set_if_neq(Visibility::Inherited);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        PostUpdate,
        follow
            .after(TransformSystems::Propagate)
            .run_if(any_with_component::<NameTag>),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(x: f32, y: f32) -> Rect {
        Rect::from_corners(Vec2::new(x, y), Vec2::new(x + 200.0, y + 70.0))
    }

    fn moved(tag: Rect, up: f32) -> Rect {
        Rect::from_corners(tag.min - Vec2::Y * up, tag.max - Vec2::Y * up)
    }

    #[test]
    fn a_tag_moves_only_when_another_one_is_in_the_way() {
        let front = [tag(0.0, 100.0)];
        assert_eq!(way_up(tag(0.0, 100.0), &[]), 0.0);
        assert_eq!(way_up(tag(300.0, 100.0), &front), 0.0);
        assert_eq!(way_up(tag(0.0, 0.0), &front), 0.0);
        assert!(way_up(tag(100.0, 80.0), &front) > 0.0);
    }

    #[test]
    fn tags_in_a_heap_all_find_a_place() {
        let mut taken: Vec<Rect> = Vec::new();
        for i in 0..12 {
            let wanted = tag((i % 4) as f32 * 90.0, 300.0 - (i / 4) as f32 * 25.0);
            let up = way_up(wanted, &taken);
            assert!(up >= 0.0);
            let place = moved(wanted, up);
            for other in &taken {
                let shared = place.intersect(*other).size();
                assert!(shared.min_element() <= 0.0, "tag {i} covers another one");
            }
            taken.push(place);
        }
    }
}
