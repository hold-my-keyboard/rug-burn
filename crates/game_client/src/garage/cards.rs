//! The left panel of the part sections: one card per part, with what it costs and why it does not
//! fit.

use super::draft::{Draft, Verdict, number};
use super::icons::{Icon, Icons};
use super::parts::{Part, Slot};
use super::{Cue, Pointed, fitted};
use crate::ui::*;
use bevy::input_focus::{FocusCause, InputFocus};
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::{Button, ScrollArea};

/// Height of a card in design pixels: five fit the panel without scrolling.
const CARD_HEIGHT: f32 = 146.0;
/// The picture on the left of a card.
const PICTURE: Vec2 = Vec2::new(142.0, 96.0);

/// A card for this part.
#[derive(Component, Clone, Copy, Debug)]
pub struct PartCard(pub Part);

/// The red label that says why a part does not fit.
#[derive(Component)]
struct Reason(Part);

/// Room for the words of a card.
const WORDS: f32 = 256.0;

/// The picture of the part.
#[derive(Component, Clone, Copy, Debug)]
pub struct PartPicture(pub Part);

/// Colours of the three budgets, used on cards and gauges alike.
pub const WEIGHT: Color = color::BLUE;
pub const POWER: Color = color::YELLOW;
pub const HEAT: Color = color::ORANGE;

/// Fills the panel with the cards of a slot.
pub fn spawn(panel: &mut ChildSpawnerCommands, slot: Slot, draft: &Draft, icons: &Icons) {
    panel
        .spawn((
            Name::new("Part cards"),
            ScrollArea,
            Node {
                flex_direction: FlexDirection::Column,
                row_gap: px(space::M - 2.0),
                // Room for the shadow and the focus ring inside the scrolling area.
                padding: UiRect::new(px(12), px(12), px(10), px(16)),
                overflow: Overflow::scroll_y(),
                flex_grow: 1.0,
                min_height: px(0),
                ..default()
            },
        ))
        .with_children(|list| {
            for part in slot.parts() {
                card(list, part, draft, icons);
            }
        });
    panel.spawn(more_below());
}

fn card(list: &mut ChildSpawnerCommands, part: Part, draft: &Draft, icons: &Icons) {
    let is_on = Part::of(draft.build(), part.slot()) == part;
    let mut card = list.spawn((
        Name::new(format!("Card {}", part.label())),
        PartCard(part),
        Button,
        Focusable,
        Skin {
            depth: 6.0,
            grow: 0.012,
            tilt: 0.0,
            ..Skin::CARD
        },
        Node {
            min_height: px(CARD_HEIGHT),
            padding: UiRect::all(px(10)),
            column_gap: px(14),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            flex_shrink: 0.0,
            ..default()
        },
    ));
    if is_on {
        card.insert((FocusFirst, Selected));
    }
    card.with_children(|card| {
        card.spawn((
            PartPicture(part),
            Node {
                width: px(PICTURE.x),
                height: px(PICTURE.y),
                border: UiRect::all(px(edge::THIN)),
                border_radius: BorderRadius::all(px(radius::SMALL)),
                flex_shrink: 0.0,
                align_self: AlignSelf::Center,
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(color::PAPER_DIM),
            BorderColor::all(color::INK),
            Pickable::IGNORE,
        ))
        .with_child(reason(part));
        card.spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                row_gap: px(2),
                ..column(2.0)
            },
            Pickable::IGNORE,
        ))
        .with_children(|text| {
            text.spawn((
                display(part.label(), fitted(part.label(), 27.0, WORDS), color::INK),
                TextLayout::new(Justify::Left, LineBreak::NoWrap),
                Pickable::IGNORE,
            ));
            text.spawn((
                self::text(part.line(), Face::Regular, 19.0, color::INK_SOFT),
                Pickable::IGNORE,
            ));
            text.spawn((grow(), Pickable::IGNORE));
            text.spawn((
                Node {
                    column_gap: px(space::S),
                    align_items: AlignItems::Center,
                    min_height: px(32),
                    ..default()
                },
                Pickable::IGNORE,
            ))
            .with_children(|row| match part {
                Part::Shell(shell) => {
                    row.spawn(tag(shell.class().label()));
                }
                _ => {
                    if let Some(cost) = part.cost() {
                        row.spawn(chip(icons, Icon::Weight, WEIGHT, cost.weight));
                        row.spawn(chip(icons, Icon::Power, POWER, cost.power));
                        row.spawn(chip(icons, Icon::Heat, HEAT, cost.heat));
                    }
                }
            });
        });
    });
}

/// Stuck across the lower edge of the picture, like a "sold out" on a box.
fn reason(part: Part) -> impl Bundle {
    (
        Reason(part),
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: px(-7),
            bottom: px(-7),
            max_width: px(PICTURE.x + 8.0),
            padding: UiRect::axes(px(9), px(2)),
            border: UiRect::all(px(edge::THIN)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            ..default()
        },
        // Over the picture, which arrives later.
        ZIndex(1),
        UiTransform::from_rotation(Rot2::degrees(-3.0)),
        BackgroundColor(color::RED),
        BorderColor::all(color::INK),
        Pickable::IGNORE,
        children![(
            self::text("", Face::Bold, 17.0, color::WHITE),
            TextLayout::new(Justify::Left, LineBreak::WordBoundary),
            Pickable::IGNORE,
        )],
    )
}

/// A small dark label: the class of a shell.
fn tag(words: &'static str) -> impl Bundle {
    (
        Node {
            padding: UiRect::axes(px(10), px(2)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            ..default()
        },
        BackgroundColor(color::INK),
        Pickable::IGNORE,
        children![(
            self::text(words, Face::Bold, 18.0, color::PAPER),
            Pickable::IGNORE
        )],
    )
}

/// One cost: an icon in its colour and the number.
fn chip(icons: &Icons, icon: Icon, tint: Color, value: f32) -> impl Bundle + use<> {
    (
        Node {
            column_gap: px(4),
            padding: UiRect::new(px(5), px(9), px(2), px(2)),
            border: UiRect::all(px(edge::THIN)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            ..default()
        },
        BackgroundColor(tint),
        BorderColor::all(color::INK),
        Pickable::IGNORE,
        children![
            icons.node(icon, 20.0, color::INK),
            (display(number(value), 20.0, color::INK), Pickable::IGNORE),
        ],
    )
}

/// Marks what is on, greys out what cannot go on and says why.
fn refresh(
    draft: Res<Draft>,
    added: Query<(), Added<PartCard>>,
    cards: Query<(Entity, &PartCard)>,
    mut reasons: Query<(&Reason, &mut Visibility, &Children)>,
    mut texts: Query<&mut Text>,
    mut commands: Commands,
) {
    if !draft.is_changed() && added.is_empty() {
        return;
    }
    for (entity, PartCard(part)) in &cards {
        let mut card = commands.entity(entity);
        if draft.verdict(*part) == Verdict::Fitted {
            card.insert(Selected);
        } else {
            card.remove::<Selected>();
        }
        if matches!(draft.verdict(*part), Verdict::Misfit(_)) {
            card.insert(InteractionDisabled);
        } else {
            card.remove::<InteractionDisabled>();
        }
    }
    for (Reason(part), mut shown, children) in &mut reasons {
        let words = match draft.verdict(*part) {
            Verdict::Fitted | Verdict::Fits => {
                shown.set_if_neq(Visibility::Hidden);
                continue;
            }
            Verdict::OverBudget(reason) => reason,
            Verdict::Misfit(reason) => reason.to_owned(),
        };
        shown.set_if_neq(Visibility::Inherited);
        for child in children {
            if let Ok(mut text) = texts.get_mut(*child) {
                text.set_if_neq(Text(words.clone()));
            }
        }
    }
}

/// The part under the pointer, or under the focus when somebody uses keys or a gamepad.
fn point(
    device: Res<InputDevice>,
    focus: Res<InputFocus>,
    cards: Query<(Entity, &PartCard, &Hovered)>,
    draft: Res<Draft>,
    mut pointed: ResMut<Pointed>,
) {
    if cards.is_empty() {
        return;
    }
    let part = cards
        .iter()
        .find(|(entity, _, hovered)| match *device {
            InputDevice::Mouse => hovered.get(),
            _ => focus.get() == Some(*entity),
        })
        .map(|(_, card, _)| card.0);
    if pointed.part != part || draft.is_changed() {
        let build = part
            .filter(|p| p.misfit(draft.build().shell).is_none())
            .map(|p| draft.with(p))
            .filter(|b| b != draft.build());
        pointed.set_if_neq(Pointed { part, build });
    }
}

/// A press on a card bolts the part on.
fn press(
    ev: On<Activate>,
    cards: Query<&PartCard>,
    mut draft: ResMut<Draft>,
    mut focus: ResMut<InputFocus>,
    mut cues: MessageWriter<Cue>,
) {
    let Ok(PartCard(part)) = cards.get(ev.entity) else {
        return;
    };
    focus.set(ev.entity, FocusCause::Pressed);
    if draft.verdict(*part) == Verdict::Fitted {
        return;
    }
    if draft.fit(*part).is_err() {
        cues.write(Cue::Rejected);
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(press)
        .add_systems(Update, (refresh, point).chain().run_if(super::open));
}
