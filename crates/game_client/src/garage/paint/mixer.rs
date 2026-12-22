//! The left panel of the paint shop: the colour mixer, thirty pots of paint, finishes and the dice.

use super::super::Cue;
use super::super::draft::Draft;
use super::super::icons::{Icon, Icons};
use super::colors::{FINISHES, PALETTE, from_hex, hex, shades, to_rgb, ui_color};
use super::{Brush, PaintArt, READOUT, Target, random, stretched};
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::{Button, SliderValue, TextInput};
use core_sim::loadout::{DecalArt, PaintJob};
use core_sim::prelude::*;

/// Width of everything in the left panel, in design pixels: what its frame and padding leave.
const WIDTH: f32 = 444.0;
const SHADE: Vec2 = Vec2::new(288.0, 166.0);

/// The finish sliders, all from 0 to 1.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
enum Coat {
    Flake,
    Gloss,
    Clear,
    Wear,
}

impl Coat {
    const ALL: [Self; 4] = [Self::Flake, Self::Gloss, Self::Clear, Self::Wear];

    fn look(self) -> (&'static str, &'static str) {
        match self {
            Self::Flake => ("Metallic", "Metal flakes in the base coat"),
            Self::Gloss => ("Gloss", "From chalk to mirror"),
            Self::Clear => ("Clear coat", "The thick shine on top"),
            Self::Wear => ("Wear", "Scratches, chipped edges and dust"),
        }
    }

    fn get(self, paint: &PaintJob) -> f32 {
        let byte = match self {
            Self::Flake => paint.flake,
            Self::Gloss => 255 - paint.roughness,
            Self::Clear => paint.clearcoat,
            Self::Wear => paint.weathering,
        };
        f32::from(byte) / 255.0
    }

    fn set(self, paint: &mut PaintJob, value: f32) {
        let byte = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        match self {
            Self::Flake => paint.flake = byte,
            Self::Gloss => paint.roughness = 255 - byte,
            Self::Clear => paint.clearcoat = byte,
            Self::Wear => paint.weathering = byte,
        }
    }

    fn tag(self) -> &'static str {
        self.look().0
    }
}

#[derive(Component)]
struct TargetButton(Target);

/// Shows the colour of a target.
#[derive(Component)]
struct TargetSwatch(Target);

#[derive(Component)]
struct ShadePlane;

#[derive(Component)]
struct HuePlane;

/// Shows the colour being mixed.
#[derive(Component)]
struct Mixed;

#[derive(Component)]
struct HexField;

#[derive(Component)]
struct PotButton([u8; 3]);

#[derive(Component)]
struct FinishButton(usize);

/// Fills the left panel.
pub fn spawn(panel: &mut ChildSpawnerCommands, art: &PaintArt, icons: &Icons) {
    panel
        .spawn((
            Name::new("Paint mixer"),
            Node {
                padding: UiRect::new(px(14), px(14), px(14), px(16)),
                justify_content: JustifyContent::SpaceBetween,
                flex_grow: 1.0,
                ..column(10.0)
            },
        ))
        .with_children(|list| {
            list.spawn(row(12.0)).with_children(|line| {
                for target in Target::ALL {
                    target_button(line, target);
                }
            });
            list.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::Stretch,
                ..row(12.0)
            })
            .with_children(|line| {
                line.spawn((
                    ShadePlane,
                    plane(PlaneSpec::new(SHADE, Vec2::new(1.0, 0.0))),
                    stretched(art.shades.clone()),
                ));
                line.spawn(Node {
                    width: px(WIDTH - SHADE.x - 12.0),
                    justify_content: JustifyContent::SpaceBetween,
                    ..column(10.0)
                })
                .with_children(|side| {
                    side.spawn((
                        Mixed,
                        Node {
                            flex_grow: 1.0,
                            border: UiRect::all(px(edge::NORMAL)),
                            border_radius: BorderRadius::all(px(radius::SMALL)),
                            ..default()
                        },
                        BackgroundColor(color::WHITE),
                        BorderColor::all(color::INK),
                        Pickable::IGNORE,
                    ));
                    side.spawn((
                        HexField,
                        text_field(
                            FieldSpec::new("")
                                .most(7)
                                .wide(WIDTH - SHADE.x - 12.0)
                                .empty_hint("Hex")
                                .allowed(|c| c.is_ascii_hexdigit() || c == '#'),
                        ),
                    ))
                    .observe(hex_edited);
                });
            });
            list.spawn((
                HuePlane,
                plane(PlaneSpec::new(Vec2::new(WIDTH, 32.0), Vec2::ZERO).flat()),
                stretched(art.hues.clone()),
            ));
            list.spawn(Node {
                display: Display::Grid,
                grid_template_columns: RepeatedGridTrack::flex(10, 1.0),
                row_gap: px(6),
                column_gap: px(6),
                ..default()
            })
            .with_children(|pots| {
                for (rgb, name) in PALETTE {
                    pot(pots, rgb, name);
                }
            });
            list.spawn(divider());
            list.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                ..row(6.0)
            })
            .with_children(|line| {
                for (index, finish) in FINISHES.iter().enumerate() {
                    line.spawn((
                        FinishButton(index),
                        chip_button(finish.label),
                        Tooltip::new(finish.help),
                    ))
                    .observe(press_finish);
                }
            });
            list.spawn(column(0.0)).with_children(|sliders| {
                for coat in Coat::ALL {
                    coat_slider(sliders, coat);
                }
            });
            list.spawn(Node {
                justify_content: JustifyContent::SpaceBetween,
                ..row(12.0)
            })
            .with_children(|line| {
                line.spawn((
                    button(ButtonSpec::new("Surprise me").small().primary()),
                    Tooltip::new("Rolls a whole new paint job"),
                ))
                .with_children(|b| {
                    b.spawn((
                        Node {
                            margin: UiRect::left(px(10)),
                            ..default()
                        },
                        children![icons.node(Icon::Dice, 28.0, color::INK)],
                        Pickable::IGNORE,
                    ));
                })
                .observe(|_: On<Activate>, mut shop: Randomiser| shop.roll());
                line.spawn((
                    button(ButtonSpec::new("Factory").small()),
                    Tooltip::new("Back to the paint this shell came in"),
                ))
                .observe(|_: On<Activate>, mut draft: ResMut<Draft>| {
                    let stock = Loadout::stock(draft.build().shell).paint;
                    draft.end_step();
                    draft.paint("factory", |paint| *paint = stock);
                    draft.end_step();
                });
            });
        });
}

fn target_button(line: &mut ChildSpawnerCommands, target: Target) {
    let (label, help) = target.look();
    line.spawn((
        TargetButton(target),
        Button,
        Focusable,
        Tooltip::new(help),
        Skin {
            depth: 4.0,
            tilt: 0.0,
            ..Skin::CARD
        },
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(52),
            padding: UiRect::horizontal(px(8)),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            align_items: AlignItems::Center,
            column_gap: px(8),
            ..default()
        },
    ))
    .with_children(|b| {
        b.spawn((
            TargetSwatch(target),
            Node {
                width: px(30),
                height: px(30),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::MAX,
                flex_shrink: 0.0,
                ..default()
            },
            BackgroundColor(color::WHITE),
            BorderColor::all(color::INK),
            Pickable::IGNORE,
        ));
        b.spawn((
            display(label.to_uppercase(), 20.0, color::INK),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        ));
    })
    .observe(
        |ev: On<Activate>, buttons: Query<&TargetButton>, mut brush: ResMut<Brush>| {
            if let Ok(TargetButton(target)) = buttons.get(ev.entity) {
                brush.target = *target;
            }
        },
    );
}

fn pot(pots: &mut ChildSpawnerCommands, rgb: [u8; 3], name: &'static str) {
    let fill = ui_color(rgb);
    pots.spawn((
        PotButton(rgb),
        Button,
        Focusable,
        Tooltip::new(name),
        Skin {
            fill,
            lit: fill,
            pressed: fill,
            on: fill,
            depth: 3.0,
            grow: 0.12,
            tilt: 0.0,
            ..Skin::PAPER
        },
        Node {
            height: px(40),
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            ..default()
        },
    ))
    .observe(
        |ev: On<Activate>,
         pots: Query<&PotButton>,
         brush: Res<Brush>,
         mut draft: ResMut<Draft>,
         mut cues: MessageWriter<Cue>| {
            if let Ok(PotButton(rgb)) = pots.get(ev.entity) {
                draft.end_step();
                brush.write(&mut draft, *rgb);
                draft.end_step();
                cues.write(Cue::Painted);
            }
        },
    );
}

/// A narrow button for a row of short words.
fn chip_button(label: &str) -> impl Bundle + use<> {
    (
        Button,
        Focusable,
        Skin {
            depth: 4.0,
            tilt: 0.0,
            ..Skin::CARD
        },
        Node {
            flex_grow: 1.0,
            height: px(40),
            padding: UiRect::horizontal(px(5)),
            border: UiRect::all(px(3)),
            border_radius: BorderRadius::all(px(radius::SMALL)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        children![(
            display(label.to_uppercase(), 19.0, color::INK),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        )],
    )
}

fn press_finish(
    ev: On<Activate>,
    buttons: Query<&FinishButton>,
    mut draft: ResMut<Draft>,
    mut cues: MessageWriter<Cue>,
) {
    if let Ok(FinishButton(index)) = buttons.get(ev.entity) {
        draft.end_step();
        draft.paint("finish", |paint| FINISHES[*index].apply(paint));
        draft.end_step();
        cues.write(Cue::Painted);
    }
}

fn coat_slider(list: &mut ChildSpawnerCommands, coat: Coat) {
    let (label, help) = coat.look();
    list.spawn((
        Node {
            height: px(48),
            ..row(0.0)
        },
        Tooltip::new(help),
    ))
    .with_children(|line| {
        line.spawn((
            text(label, Face::Bold, 22.0, color::INK),
            TextLayout::no_wrap(),
            Node {
                width: px(122),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
        line.spawn((
            coat,
            slider(
                SliderSpec::new(0.0, 1.0, 0.0)
                    .percent()
                    .step(0.05)
                    .width(WIDTH - 122.0 - READOUT),
            ),
        ))
        .observe(
            |ev: On<ValueChange<f32>>, coats: Query<&Coat>, mut draft: ResMut<Draft>| {
                let Ok(coat) = coats.get(ev.source) else {
                    return;
                };
                draft.paint(coat.tag(), |paint| coat.set(paint, ev.value));
                if ev.is_final {
                    draft.end_step();
                }
            },
        );
    });
}

/// Rolls a paint job.
#[derive(bevy::ecs::system::SystemParam)]
struct Randomiser<'w> {
    draft: ResMut<'w, Draft>,
    time: Res<'w, Time<Real>>,
    cues: MessageWriter<'w, Cue>,
}

impl Randomiser<'_> {
    fn roll(&mut self) {
        // The moment of the press is random enough, and a scripted run repeats exactly.
        let seed = self.time.elapsed().as_micros() as u64;
        self.draft.end_step();
        let paint_job = random::paint_job(seed, self.draft.build().shell);
        self.draft.paint("random", |paint| *paint = paint_job);
        self.draft.end_step();
        self.cues.write(Cue::Painted);
    }
}

/// R, or Y on the pad.
fn surprise_key(keys: Res<ButtonInput<KeyCode>>, pad: Pad, mut shop: Randomiser) {
    let pad = pad
        .get()
        .is_some_and(|p| p.just_pressed(GamepadButton::North));
    if keys.just_pressed(KeyCode::KeyR) || pad {
        shop.roll();
    }
}

fn shade_moved(
    ev: On<PlaneMoved>,
    planes: Query<(Has<ShadePlane>, Has<HuePlane>)>,
    mut brush: ResMut<Brush>,
    mut draft: ResMut<Draft>,
    mut cues: MessageWriter<Cue>,
) {
    match planes.get(ev.entity) {
        Ok((true, _)) => {
            brush.hsv.y = ev.value.x;
            brush.hsv.z = 1.0 - ev.value.y;
        }
        // 360 degrees is 0 degrees again: the knob would jump to the other end.
        Ok((_, true)) => brush.hsv.x = (ev.value.x * 360.0).min(359.9),
        _ => return,
    }
    let rgb = to_rgb(brush.hsv);
    brush.write(&mut draft, rgb);
    if ev.is_final {
        draft.end_step();
        cues.write(Cue::Painted);
    }
}

fn hex_edited(ev: On<FieldEdited>, brush: Res<Brush>, mut draft: ResMut<Draft>) {
    if let Some(rgb) = from_hex(&ev.text) {
        draft.end_step();
        brush.write(&mut draft, rgb);
        draft.end_step();
    }
}

/// Everything in the left panel follows the draft, whoever changed it.
fn show(
    draft: Res<Draft>,
    brush: Res<Brush>,
    art: Res<PaintArt>,
    fresh: Query<(), Added<ShadePlane>>,
    mut images: ResMut<Assets<Image>>,
    mut painted_hue: Local<Option<f32>>,
    mut planes: Query<(&mut Plane, Has<ShadePlane>, Has<HuePlane>)>,
    mut fills: ParamSet<(
        Query<&mut BackgroundColor, With<Mixed>>,
        Query<(&TargetSwatch, &mut BackgroundColor)>,
    )>,
    targets: Query<(Entity, &TargetButton)>,
    coats: Query<(Entity, &Coat, &SliderValue)>,
    mut fields: Query<&mut TextField, With<HexField>>,
    focus: Res<bevy::input_focus::InputFocus>,
    lines: Query<(), With<TextInput>>,
    mut commands: Commands,
) {
    if !draft.is_changed() && !brush.is_changed() && fresh.is_empty() {
        return;
    }
    let paint = draft.build().paint;
    let rgb = brush.read(&paint);
    if *painted_hue != Some(brush.hsv.x) {
        *painted_hue = Some(brush.hsv.x);
        // Replaced as a whole: cheap at this size, and the handle stays the same.
        if let Err(err) = images.insert(&art.shades, shades(brush.hsv.x)) {
            warn!("the colour field cannot be repainted: {err}");
        }
    }
    for (mut plane, shade, hue) in &mut planes {
        let value = if shade {
            Vec2::new(brush.hsv.y, 1.0 - brush.hsv.z)
        } else if hue {
            Vec2::new(brush.hsv.x / 360.0, 0.5)
        } else {
            continue;
        };
        if plane.value.distance(value) > 1e-3 {
            plane.value = value;
        }
    }
    for mut fill in &mut fills.p0() {
        fill.set_if_neq(BackgroundColor(ui_color(rgb)));
    }
    for (TargetSwatch(target), mut fill) in &mut fills.p1() {
        let shown = Brush {
            target: *target,
            ..*brush
        };
        fill.set_if_neq(BackgroundColor(ui_color(shown.read(&paint))));
    }
    for (entity, TargetButton(target)) in &targets {
        let mut button = commands.entity(entity);
        if *target == brush.target {
            button.insert(Selected);
        } else {
            button.remove::<Selected>();
        }
        let empty = paint.decals[brush.slot].art == DecalArt::None;
        if *target == Target::Sticker && empty {
            button.insert(InteractionDisabled);
        } else {
            button.remove::<InteractionDisabled>();
        }
    }
    for (entity, coat, shown) in &coats {
        let value = coat.get(&paint);
        // Half a byte: the slider keeps its own finer value while it is being dragged.
        if (shown.0 - value).abs() > 0.5 / 255.0 {
            commands.entity(entity).insert(SliderValue(value));
        }
    }
    let typing = focus.get().is_some_and(|e| lines.contains(e));
    for mut field in &mut fields {
        if !typing && field.text != hex(rgb) {
            field.text = hex(rgb);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_observer(shade_moved).add_systems(
        Update,
        (
            surprise_key.run_if(not(typing)).before(super::check_brush),
            show.after(super::check_brush),
        )
            .run_if(super::painting)
            .run_if(crate::garage::open),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliders_read_back_what_they_set() {
        let mut paint = PaintJob::default();
        for coat in Coat::ALL {
            for value in [0.0, 0.2, 0.5, 1.0] {
                coat.set(&mut paint, value);
                assert!((coat.get(&paint) - value).abs() < 0.003, "{coat:?} {value}");
            }
        }
    }
}
