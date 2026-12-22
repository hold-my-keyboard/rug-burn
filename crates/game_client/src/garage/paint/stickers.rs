//! The right panel of the paint shop: stripes, the race number and four stickers.

use super::art::{PaintArt, side_of};
use super::colors::{contrast, ui_color};
use super::knobs::{Knob, WIDTH, knob_row};
use super::sheet::{Source, sticker};
use super::{Brush, Target, stretched};
use crate::garage::Cue;
use crate::garage::draft::Draft;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::Button;
use core_sim::loadout::{Decal, DecalArt, DecalFace, PaintJob, StripePattern};
use core_sim::prelude::Shell;

const FACES: [DecalFace; 4] = [
    DecalFace::Sides,
    DecalFace::Top,
    DecalFace::Front,
    DecalFace::Rear,
];

pub fn stripes_label(pattern: StripePattern) -> &'static str {
    match pattern {
        StripePattern::None => "No stripes",
        StripePattern::Rally => "Rally stripes",
        StripePattern::Center => "One fat stripe",
        StripePattern::SideWedge => "Side wedge",
        StripePattern::Chevron => "Hazard chevrons",
        StripePattern::Flames => "Flames",
        StripePattern::TwoTone => "Two-tone",
        StripePattern::Checker => "Checkered tail",
    }
}

pub fn art_label(art: DecalArt) -> &'static str {
    match art {
        DecalArt::None => "None",
        DecalArt::Roundel => "Number",
        DecalArt::Bolt => "Bolt",
        DecalArt::Skull => "Skull",
        DecalArt::Star => "Star",
        DecalArt::Crown => "Crown",
        DecalArt::Paw => "Paw",
        DecalArt::Cherry => "Cherry",
        DecalArt::Eye => "Eye",
        DecalArt::Wrench => "Wrench",
        DecalArt::Dice => "Dice",
        DecalArt::Rocket => "Rocket",
    }
}

fn face_label(face: DecalFace) -> &'static str {
    match face {
        DecalFace::Sides => "Sides",
        DecalFace::Top => "Top",
        DecalFace::Front => "Front",
        DecalFace::Rear => "Rear",
    }
}

#[derive(Component)]
struct StripeButton(StripePattern);

/// The two layers of a stripe picture that take the colours of the car.
#[derive(Component)]
enum Layer {
    Base,
    Accent,
}

#[derive(Component)]
struct SlotButton(usize);

#[derive(Component)]
struct ArtButton(DecalArt);

#[derive(Component)]
struct FaceButton(DecalFace);

#[derive(Component)]
struct PlacePlane;

/// The controls that only make sense with a sticker in the slot.
#[derive(Component)]
struct NeedsSticker;

/// Fills the right panel.
pub fn spawn(panel: &mut ChildSpawnerCommands, art: &PaintArt) {
    panel
        .spawn((
            Name::new("Stripes and stickers"),
            Node {
                flex_grow: 1.0,
                justify_content: JustifyContent::SpaceBetween,
                ..column(8.0)
            },
        ))
        .with_children(|list| {
            list.spawn(small_heading("Stripes"));
            list.spawn(grid(4)).with_children(|cells| {
                for pattern in StripePattern::ALL {
                    stripe_button(cells, pattern, art);
                }
            });
            knob_row(
                list,
                "Number",
                Knob::Number,
                SliderSpec::new(0.0, 99.0, 0.0).step(1.0),
            );
            list.spawn(divider());
            list.spawn(small_heading("Stickers"));
            list.spawn(grid(4)).with_children(|cells| {
                for slot in 0..4 {
                    slot_button(cells, slot);
                }
            });
            list.spawn(grid(6)).with_children(|cells| {
                for art in DecalArt::ALL {
                    cells
                        .spawn((ArtButton(art), Tooltip::new(art_label(art)), key(52.0)))
                        .with_children(|b| sticker(b, Source::Art(art)))
                        .observe(choose_art);
                }
            });
            list.spawn((NeedsSticker, column(8.0)))
                .with_children(|tools| {
                    tools.spawn(grid(4)).with_children(|cells| {
                        for face in FACES {
                            cells
                                .spawn((FaceButton(face), key(34.0)))
                                .with_child(word(face_label(face)))
                                .observe(choose_face);
                        }
                    });
                    tools
                        .spawn((
                            PlacePlane,
                            plane(
                                PlaneSpec::new(Vec2::new(WIDTH, 108.0), Vec2::splat(0.5))
                                    .knob(34.0),
                            ),
                            BackgroundColor(color::PAPER_DIM),
                        ))
                        // The side of the car the knob moves on.
                        .with_child((
                            ImageNode {
                                image: art.field.clone(),
                                color: color::INK.with_alpha(0.34),
                                image_mode: NodeImageMode::Stretch,
                                ..default()
                            },
                            Node {
                                position_type: PositionType::Absolute,
                                width: percent(100),
                                height: percent(100),
                                ..default()
                            },
                            ZIndex(-1),
                            Pickable::IGNORE,
                        ));
                    knob_row(
                        tools,
                        "Size",
                        Knob::Size,
                        SliderSpec::new(0.08, 1.0, 0.5).percent().step(0.02),
                    );
                    knob_row(
                        tools,
                        "Turn",
                        Knob::Turn,
                        SliderSpec::new(-180.0, 178.6, 0.0).step(5.0),
                    );
                });
        });
}

fn small_heading(words: &str) -> impl Bundle + use<> {
    (
        display(words.to_owned(), 26.0, color::INK),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    )
}

fn grid(columns: u16) -> Node {
    Node {
        display: Display::Grid,
        grid_template_columns: RepeatedGridTrack::flex(columns, 1.0),
        row_gap: px(8),
        column_gap: px(8),
        ..default()
    }
}

/// A small button, still empty.
fn key(height: f32) -> impl Bundle + use<> {
    (
        Button,
        Focusable,
        Skin {
            depth: 3.0,
            tilt: 0.0,
            ..Skin::CARD
        },
        Node {
            height: px(height),
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
    )
}

/// The word on a small button.
fn word(label: &str) -> impl Bundle + use<> {
    (
        display(label.to_owned(), 18.0, color::INK),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    )
}

/// A piece of the car on a button, in its base colour.
fn painted() -> impl Bundle + use<> {
    (
        Layer::Base,
        Node {
            width: percent(100),
            height: percent(100),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(5)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
        BackgroundColor(color::WHITE),
        BorderColor::all(color::INK),
        Pickable::IGNORE,
    )
}

fn stripe_button(cells: &mut ChildSpawnerCommands, pattern: StripePattern, art: &PaintArt) {
    cells
        .spawn((
            StripeButton(pattern),
            Button,
            Focusable,
            Tooltip::new(stripes_label(pattern)),
            Skin {
                depth: 3.0,
                tilt: 0.0,
                grow: 0.05,
                ..Skin::CARD
            },
            Node {
                height: px(54),
                padding: UiRect::all(px(4)),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(radius::SMALL)),
                ..default()
            },
        ))
        .with_children(|b| {
            b.spawn(painted()).with_child((
                Layer::Accent,
                stretched(art.stripes(pattern)),
                Node {
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
                Pickable::IGNORE,
            ));
        })
        .observe(
            |ev: On<Activate>,
             buttons: Query<&StripeButton>,
             mut draft: ResMut<Draft>,
             mut cues: MessageWriter<Cue>| {
                if let Ok(StripeButton(pattern)) = buttons.get(ev.entity) {
                    draft.end_step();
                    draft.paint("stripes", |paint| paint.stripes = *pattern);
                    draft.end_step();
                    cues.write(Cue::Painted);
                }
            },
        );
}

fn slot_button(cells: &mut ChildSpawnerCommands, slot: usize) {
    cells
        .spawn((
            SlotButton(slot),
            Tooltip::new("Up to four stickers, each with its own place"),
            key(60.0),
        ))
        .insert(Node {
            height: px(60),
            padding: UiRect::all(px(4)),
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            ..default()
        })
        .with_children(|b| {
            b.spawn(painted())
                .with_children(|patch| sticker(patch, Source::Slot(slot)));
        })
        .observe(
            |ev: On<Activate>, slots: Query<&SlotButton>, mut brush: ResMut<Brush>| {
                if let Ok(SlotButton(slot)) = slots.get(ev.entity) {
                    brush.slot = *slot;
                    brush.target = Target::Sticker;
                }
            },
        );
}

/// Puts another picture into the slot. An empty slot starts with a good size and place.
fn stick(paint: &mut PaintJob, slot: usize, art: DecalArt, shell: Shell) {
    let light = [245, 240, 226];
    let dark = [24, 20, 34];
    let base = paint.base;
    let others = paint
        .decals
        .iter()
        .enumerate()
        .filter(|(i, d)| *i != slot && d.art != DecalArt::None)
        .count() as u8;
    let decal = &mut paint.decals[slot];
    if decal.art == DecalArt::None {
        let (u, v, size) = Decal::side_spot(shell);
        *decal = Decal {
            face: DecalFace::Sides,
            // Next to the ones that are there already.
            u: u.wrapping_add([0, 52, 204, 24][usize::from(others.min(3))]),
            v,
            size,
            turn: 0,
            color: if contrast(light, base) > contrast(dark, base) {
                light
            } else {
                dark
            },
            art,
        };
    }
    decal.art = art;
}

fn choose_art(
    ev: On<Activate>,
    buttons: Query<&ArtButton>,
    mut brush: ResMut<Brush>,
    mut draft: ResMut<Draft>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(ArtButton(art)) = buttons.get(ev.entity) else {
        return;
    };
    let (slot, shell) = (brush.slot, draft.build().shell);
    draft.end_step();
    draft.paint("sticker", |paint| stick(paint, slot, *art, shell));
    draft.end_step();
    let (target, cue) = if *art == DecalArt::None {
        (Target::Base, Cue::Painted)
    } else {
        (Target::Sticker, Cue::Stuck)
    };
    brush.target = target;
    cues.write(cue);
}

fn choose_face(
    ev: On<Activate>,
    buttons: Query<&FaceButton>,
    mut brush: ResMut<Brush>,
    mut draft: ResMut<Draft>,
) {
    let Ok(FaceButton(face)) = buttons.get(ev.entity) else {
        return;
    };
    let slot = brush.slot;
    draft.end_step();
    draft.paint("sticker face", |paint| paint.decals[slot].face = *face);
    draft.end_step();
    brush.target = Target::Sticker;
}

/// From the knob on the plane, which counts downwards, to the bytes of a sticker, which count up.
fn to_place(at: Vec2) -> [u8; 2] {
    [at.x, 1.0 - at.y].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn to_plane([u, v]: [u8; 2]) -> Vec2 {
    Vec2::new(f32::from(u), 255.0 - f32::from(v)) / 255.0
}

fn place_moved(
    ev: On<PlaneMoved>,
    planes: Query<(), With<PlacePlane>>,
    mut brush: ResMut<Brush>,
    mut draft: ResMut<Draft>,
) {
    if !planes.contains(ev.entity) {
        return;
    }
    let slot = brush.slot;
    let [u, v] = to_place(ev.value);
    draft.paint("sticker place", |paint| {
        paint.decals[slot].u = u;
        paint.decals[slot].v = v;
    });
    if ev.is_final {
        draft.end_step();
        brush.target = Target::Sticker;
    }
}

/// Everything in the panel follows the draft.
fn show(
    draft: Res<Draft>,
    brush: Res<Brush>,
    art: Res<PaintArt>,
    fresh: Query<(), Added<PlacePlane>>,
    buttons: Query<
        (
            Entity,
            Option<&StripeButton>,
            Option<&SlotButton>,
            Option<&ArtButton>,
            Option<&FaceButton>,
        ),
        Or<(
            With<StripeButton>,
            With<SlotButton>,
            With<ArtButton>,
            With<FaceButton>,
        )>,
    >,
    mut layers: Query<(&Layer, Option<&mut BackgroundColor>, Option<&mut ImageNode>)>,
    mut images: ResMut<Assets<Image>>,
    mut painted_side: Local<Option<(Shell, DecalFace)>>,
    mut places: Query<&mut Plane, With<PlacePlane>>,
    mut tools: Query<&mut Visibility, With<NeedsSticker>>,
    mut commands: Commands,
) {
    if !draft.is_changed() && !brush.is_changed() && fresh.is_empty() {
        return;
    }
    let paint = draft.build().paint;
    let decal = paint.decals[brush.slot];
    for (entity, stripes, slot, picture, face) in &buttons {
        let on = stripes.is_some_and(|b| b.0 == paint.stripes)
            || slot.is_some_and(|b| b.0 == brush.slot)
            || picture.is_some_and(|b| b.0 == decal.art)
            || face.is_some_and(|b| b.0 == decal.face);
        if on {
            commands.entity(entity).insert(Selected);
        } else {
            commands.entity(entity).remove::<Selected>();
        }
    }
    for (layer, fill, image) in &mut layers {
        match (layer, fill, image) {
            (Layer::Base, Some(mut fill), _) => {
                fill.set_if_neq(BackgroundColor(ui_color(paint.base)));
            }
            (Layer::Accent, _, Some(mut image)) => image.color = ui_color(paint.accent),
            _ => {}
        }
    }
    let has = decal.art != DecalArt::None;
    for mut shown in &mut tools {
        shown.set_if_neq(if has {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        });
    }
    let side = (draft.build().shell, decal.face);
    if *painted_side != Some(side) {
        *painted_side = Some(side);
        // Replaced as a whole, like the field of shades: the handle stays the same.
        if let Err(err) = images.insert(&art.field, side_of(side.0, side.1)) {
            warn!("the side of the car cannot be repainted: {err}");
        }
    }
    let at = to_plane([decal.u, decal.v]);
    for mut plane in &mut places {
        if plane.value.distance(at) > 0.5 / 255.0 {
            plane.value = at;
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(place_moved).add_systems(
        Update,
        show.after(super::check_brush)
            .run_if(super::painting)
            .run_if(crate::garage::open),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_on_the_plane_is_up_on_the_car() {
        assert_eq!(to_place(Vec2::new(0.0, 0.0)), [0, 255]);
        for place in [[0, 0], [128, 110], [255, 37]] {
            assert_eq!(to_place(to_plane(place)), place);
        }
    }

    #[test]
    fn a_new_sticker_can_be_seen_and_a_swap_keeps_its_place() {
        let shell = Shell::Brickhouse;
        for base in [[245, 243, 236], [16, 16, 20], [214, 38, 30]] {
            let mut paint = PaintJob {
                base,
                decals: [Decal::default(); 4],
                ..default()
            };
            stick(&mut paint, 0, DecalArt::Star, shell);
            assert!(paint.decals[0].size > 60);
            assert!(contrast(paint.decals[0].color, base) > 0.2);
            paint.decals[0].u = 30;
            paint.decals[0].turn = 9;
            stick(&mut paint, 0, DecalArt::Skull, shell);
            assert_eq!((paint.decals[0].u, paint.decals[0].turn), (30, 9));
            stick(&mut paint, 1, DecalArt::Paw, shell);
            assert_ne!(paint.decals[1].u, 30);
            stick(&mut paint, 0, DecalArt::None, shell);
            assert_eq!(paint.decals[0].art, DecalArt::None);
        }
    }
}
