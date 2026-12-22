//! What a sticker looks like on a button: pictures cut out of the sheet that the renderer prints on
//! the cars, so both always show the same.

use super::colors::ui_color;
use super::stickers::art_label;
use crate::garage::draft::Draft;
use crate::garage::icons::stencil;
use crate::ui::*;
use asset_gen::textures::decals::{CELL_PX, CELLS, SPREAD_PX, pixels};
use bevy::prelude::*;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use core_sim::loadout::{DecalArt, PaintJob};

/// Size of a picture in pixels.
const SIZE: usize = 96;
/// Size of a picture on a button, in design pixels.
const SHOWN: f32 = 40.0;

/// The pictures, in the order of [`DecalArt::ALL`].
#[derive(Resource, Default)]
struct Pictures {
    images: Vec<Handle<Image>>,
    task: Option<Task<Vec<Vec<u8>>>>,
}

/// Which sticker a button shows.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub enum Source {
    /// This one, in ink.
    Art(DecalArt),
    /// The one in this place on the car, in its own colour.
    Slot(usize),
}

/// The three ways a sticker is drawn. Only one of them is visible.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
enum Way {
    Picture,
    /// The race number on its disc.
    Disc,
    Word,
}

/// The text on the disc.
#[derive(Component)]
struct Number;

/// Cuts one cell out of the sheet. The sheet holds distances to the outline; here they become a
/// smooth edge.
fn cut(sheet: &[u8], art: DecalArt) -> Vec<u8> {
    let (cell, cells) = (CELL_PX as usize, CELLS as usize);
    let side = cell * cells;
    let index = art as usize;
    let (left, top) = (index % cells * cell, index / cells * cell);
    // Nothing reaches the outer rim of its cell.
    let rim = cell as f32 * 0.06;
    let step = (cell as f32 - rim * 2.0) / SIZE as f32;
    let texel = |x: usize, y: usize| {
        let (x, y) = (x.min(cell - 1), y.min(cell - 1));
        f32::from(sheet[(top + y) * side + left + x])
    };
    (0..SIZE * SIZE)
        .map(|i| {
            let at = |k: usize| (rim + (k as f32 + 0.5) * step - 0.5).max(0.0);
            let (x, y) = (at(i % SIZE), at(i / SIZE));
            let (fx, fy) = (x.fract(), y.fract());
            let (x, y) = (x as usize, y as usize);
            let upper = texel(x, y) * (1.0 - fx) + texel(x + 1, y) * fx;
            let lower = texel(x, y + 1) * (1.0 - fx) + texel(x + 1, y + 1) * fx;
            let value = (upper * (1.0 - fy) + lower * fy) / 255.0;
            let distance = (value - 0.5) * 2.0 * SPREAD_PX / step;
            ((distance + 0.5).clamp(0.0, 1.0) * 255.0) as u8
        })
        .collect()
}

fn start(mut pictures: ResMut<Pictures>) {
    if pictures.images.is_empty() && pictures.task.is_none() {
        pictures.task = Some(AsyncComputeTaskPool::get().spawn(async {
            let sheet = pixels();
            DecalArt::ALL.map(|art| cut(&sheet, art)).to_vec()
        }));
    }
}

fn collect(mut pictures: ResMut<Pictures>, mut images: ResMut<Assets<Image>>) {
    let Some(done) = pictures.task.as_mut().and_then(|t| block_on(poll_once(t))) else {
        return;
    };
    pictures.task = None;
    pictures.images = done
        .iter()
        .map(|alpha| images.add(stencil(SIZE, SIZE, alpha)))
        .collect();
}

/// The inside of a button that shows a sticker.
pub fn sticker(button: &mut ChildSpawnerCommands, source: Source) {
    let square = Node {
        width: px(SHOWN),
        height: px(SHOWN),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        ..default()
    };
    button.spawn((
        source,
        Way::Picture,
        ImageNode::default(),
        Node {
            display: Display::None,
            ..square.clone()
        },
        Pickable::IGNORE,
    ));
    button
        .spawn((
            source,
            Way::Disc,
            Node {
                display: Display::None,
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::MAX,
                ..square
            },
            BackgroundColor(color::WHITE),
            BorderColor::all(color::INK),
            Pickable::IGNORE,
        ))
        .with_child((
            Number,
            display("", 20.0, color::INK),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        ));
    button.spawn((
        source,
        Way::Word,
        display("", 17.0, color::INK),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    ));
}

/// How this one is drawn right now, and in which colour.
fn look(source: Source, paint: &PaintJob, ready: bool) -> (Way, DecalArt, Color) {
    let (art, tint) = match source {
        Source::Art(art) => (art, color::INK),
        Source::Slot(slot) => {
            let decal = paint.decals[slot];
            (decal.art, ui_color(decal.color))
        }
    };
    let way = match art {
        DecalArt::None => Way::Word,
        DecalArt::Roundel => Way::Disc,
        _ if ready => Way::Picture,
        _ => Way::Word,
    };
    (way, art, tint)
}

fn show(
    draft: Res<Draft>,
    pictures: Res<Pictures>,
    fresh: Query<(), Added<Source>>,
    mut parts: Query<(
        &Source,
        &Way,
        &mut Node,
        Option<&mut ImageNode>,
        Option<&mut Text>,
    )>,
    mut numbers: Query<&mut Text, (With<Number>, Without<Source>)>,
) {
    if !draft.is_changed() && !pictures.is_changed() && fresh.is_empty() {
        return;
    }
    let paint = draft.build().paint;
    for (source, way, mut node, image, text) in &mut parts {
        let (now, art, tint) = look(*source, &paint, !pictures.images.is_empty());
        let shown = if now == *way {
            Display::Flex
        } else {
            Display::None
        };
        if node.display != shown {
            node.display = shown;
        }
        if let Some(mut image) = image
            && let Some(picture) = pictures.images.get(art as usize)
            && (image.image != *picture || image.color != tint)
        {
            image.image = picture.clone();
            image.color = tint;
        }
        if let Some(mut text) = text {
            let word = match (art, source) {
                (DecalArt::None, Source::Slot(slot)) => (slot + 1).to_string(),
                _ => art_label(art).to_owned(),
            };
            text.set_if_neq(Text(word));
        }
    }
    for mut text in &mut numbers {
        text.set_if_neq(Text(paint.number.to_string()));
    }
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Pictures>()
        .add_systems(OnEnter(crate::state::AppState::Garage), start)
        .add_systems(
            Update,
            (
                collect.run_if(|p: Res<Pictures>| p.task.is_some()),
                show.run_if(super::painting),
            )
                .chain()
                .run_if(crate::garage::open),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sticker_has_a_picture_with_a_soft_edge_and_an_empty_rim() {
        let sheet = pixels();
        for art in &DecalArt::ALL[2..] {
            let alpha = cut(&sheet, *art);
            assert_eq!(alpha.len(), SIZE * SIZE);
            let full = alpha.iter().filter(|a| **a == 255).count();
            let share = full as f32 / alpha.len() as f32;
            assert!((0.10..0.85).contains(&share), "{art:?} {share}");
            assert!(alpha.iter().any(|a| (40..215).contains(a)), "{art:?}");
            let rim = (0..SIZE).flat_map(|i| [i, i * SIZE, (SIZE - 1) * SIZE + i]);
            assert!(rim.into_iter().all(|i| alpha[i] < 128), "{art:?}");
        }
    }

    #[test]
    fn a_place_on_the_car_shows_what_is_in_it() {
        let mut paint = PaintJob::default();
        paint.decals[1].art = DecalArt::None;
        assert_eq!(look(Source::Slot(1), &paint, true).0, Way::Word);
        paint.decals[1].art = DecalArt::Roundel;
        assert_eq!(look(Source::Slot(1), &paint, false).0, Way::Disc);
        paint.decals[1].art = DecalArt::Paw;
        paint.decals[1].color = [255, 0, 0];
        let (way, art, tint) = look(Source::Slot(1), &paint, true);
        assert_eq!((way, art), (Way::Picture, DecalArt::Paw));
        assert_eq!(tint, ui_color([255, 0, 0]));
        // Until the pictures are there, words do.
        assert_eq!(look(Source::Slot(1), &paint, false).0, Way::Word);
    }
}
