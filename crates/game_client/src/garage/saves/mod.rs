//! The left panel of the saves section: the name, the shelf of builds, stock builds, share codes and
//! files.

mod import;
mod rows;

use super::draft::{Draft, over_budget};
use super::icons::{Icon, Icons};
use super::shelf::{NAME_LENGTH, Shelf};
use super::{Cue, Section, share};
use crate::ui::*;
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::ui::Selected;
use bevy::ui_widgets::{Button, ScrollArea, TextInput};
use core_sim::prelude::*;
use import::import_dialog;
use rows::{BuildList, Row};

/// Width of everything in the panel, in design pixels: what its frame and padding leave.
const WIDTH: f32 = 444.0;

#[derive(Component)]
struct NameField;

/// The line that says whether this build is on the shelf.
#[derive(Component)]
struct Status;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
enum Action {
    Save,
    SaveNew,
    Copy,
    Paste,
    Export,
    Import,
    RandomName,
}

/// Fills the left panel.
pub fn spawn(panel: &mut ChildSpawnerCommands, draft: &Draft, icons: &Icons) {
    panel
        .spawn((
            Name::new("Saves"),
            Node {
                padding: UiRect::new(px(14), px(14), px(14), px(16)),
                flex_grow: 1.0,
                min_height: px(0),
                ..column(12.0)
            },
        ))
        .with_children(|page| {
            page.spawn(row(10.0)).with_children(|line| {
                line.spawn((
                    NameField,
                    text_field(
                        FieldSpec::new(draft.build().name.clone())
                            .most(NAME_LENGTH)
                            .wide(WIDTH - 66.0)
                            .empty_hint("Name of this build"),
                    ),
                ))
                .observe(|ev: On<FieldEdited>, mut draft: ResMut<Draft>| {
                    if ev.how.is_finished() {
                        draft.rename(&ev.text);
                    }
                });
                action(line, Action::RandomName, "Let the dice name it", |b| {
                    b.spawn(icons.node(Icon::Dice, 32.0, color::INK));
                });
            });
            page.spawn((
                Status,
                text("", Face::Regular, 20.0, color::INK_SOFT),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
            ));
            page.spawn(row(10.0)).with_children(|line| {
                for (what, words, kind, help) in [
                    (
                        Action::Save,
                        "Save",
                        Skin::ORANGE,
                        "Puts this build on your shelf",
                    ),
                    (
                        Action::SaveNew,
                        "Save as new",
                        Skin::PAPER,
                        "Keeps the old one and adds this one",
                    ),
                ] {
                    word_button(line, what, words, kind, help);
                }
            });
            page.spawn(divider());
            // The soft edge at the end of a list wants a column of its own.
            page.spawn(Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                min_height: px(0),
                ..column(space::M)
            })
            .with_children(|part| {
                part.spawn((
                    BuildList,
                    ScrollArea,
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(8),
                        // Room for shadows and the focus ring inside the scrolling area.
                        padding: UiRect::new(px(8), px(8), px(6), px(12)),
                        overflow: Overflow::scroll_y(),
                        flex_grow: 1.0,
                        flex_basis: px(0),
                        min_height: px(0),
                        ..default()
                    },
                ));
                part.spawn(more_below());
            });
            page.spawn(divider());
            for pair in [
                [
                    (
                        Action::Copy,
                        "Copy code",
                        "A short text with the whole build in it, for a chat or a mail",
                    ),
                    (
                        Action::Paste,
                        "Paste code",
                        "Puts a copied code or file text on the turntable",
                    ),
                ],
                [
                    (
                        Action::Export,
                        "Export file",
                        "Writes a JSON file into the share folder",
                    ),
                    (
                        Action::Import,
                        "Import file",
                        "Shows what is in the share folder. Dropping a file on the window works too",
                    ),
                ],
            ] {
                page.spawn(row(10.0)).with_children(|line| {
                    for (what, words, help) in pair {
                        word_button(line, what, words, Skin::PAPER, help);
                    }
                });
            }
        });
}

/// A small square or wide button that runs an [`Action`].
fn action(
    line: &mut ChildSpawnerCommands,
    what: Action,
    help: &str,
    inside: impl FnOnce(&mut ChildSpawnerCommands),
) {
    line.spawn((
        what,
        Button,
        Focusable,
        Tooltip::new(help),
        Skin {
            depth: 5.0,
            ..Skin::PAPER
        },
        Node {
            width: px(56),
            height: px(56),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
    ))
    .with_children(inside)
    .observe(act);
}

fn word_button(line: &mut ChildSpawnerCommands, what: Action, words: &str, skin: Skin, help: &str) {
    let mut button = line.spawn((
        what,
        Button,
        Focusable,
        Tooltip::new(help),
        Skin { depth: 5.0, ..skin },
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            height: px(48),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        children![(
            SkinText,
            display(words.to_uppercase(), 22.0, skin.text),
            TextLayout::no_wrap(),
            Pickable::IGNORE,
        )],
    ));
    button.observe(act);
    if what == Action::Save {
        button.insert(FocusFirst);
    }
}

fn act(
    ev: On<Activate>,
    actions: Query<&Action>,
    time: Res<Time<Real>>,
    mut draft: ResMut<Draft>,
    mut shelf: ResMut<Shelf>,
    mut clipboard: ClipboardAccess,
    mut toasts: MessageWriter<Toast>,
    mut cues: MessageWriter<Cue>,
    mut commands: Commands,
) {
    let Ok(action) = actions.get(ev.entity) else {
        return;
    };
    let result = match action {
        Action::Save | Action::SaveNew => save(&mut draft, &mut shelf, *action == Action::SaveNew)
            .map(|name| {
                cues.write(Cue::Saved);
                Some(format!("{name} is on your shelf"))
            }),
        Action::Copy => {
            if clipboard.copy(&share::code(draft.build())) {
                Ok(Some("Copied. Paste it wherever you like".to_owned()))
            } else {
                Err("The clipboard is not available".to_owned())
            }
        }
        Action::Paste => clipboard
            .paste()
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| "There is nothing to paste".to_owned())
            .and_then(|text| share::read(&text))
            .map(|build| {
                let words = format!("{} is on the turntable", build.name);
                draft.load(build, None);
                Some(words)
            }),
        Action::Export => shelf
            .export(draft.build())
            .map(|path| Some(format!("Written to {}", path.display()))),
        Action::Import => import_dialog(&shelf, &mut commands).map(|()| None),
        Action::RandomName => {
            draft.rename(&random_name(time.elapsed().as_micros() as u64));
            Ok(None)
        }
    };
    match result {
        Ok(Some(words)) => {
            toasts.write(Toast::good(words));
        }
        Ok(None) => {}
        Err(reason) => {
            toasts.write(Toast::error(reason));
            cues.write(Cue::Rejected);
        }
    }
}

/// Puts the draft on the shelf and returns its name.
fn save(draft: &mut Draft, shelf: &mut Shelf, as_new: bool) -> Result<String, String> {
    if let Some(over) = over_budget(draft.build()) {
        return Err(format!("{over}: this build cannot leave the garage"));
    }
    let same_file = draft.file.clone().filter(|id| shelf.get(id).is_some());
    match same_file.filter(|_| !as_new) {
        Some(id) => shelf.save(&id, draft.build())?,
        None => {
            let name = shelf.free_name(&draft.build().name);
            draft.rename(&name);
            draft.file = Some(shelf.save_new(draft.build())?);
        }
    }
    Ok(draft.build().name.clone())
}

/// Name, status line and the marked row follow the draft.
fn refresh(
    draft: Res<Draft>,
    shelf: Res<Shelf>,
    focus: Res<InputFocus>,
    lines: Query<(), With<TextInput>>,
    mut fields: Query<&mut TextField, With<NameField>>,
    fresh: Query<(), Added<Row>>,
    rows: Query<(Entity, &Row)>,
    mut status: Query<&mut Text, With<Status>>,
    mut commands: Commands,
) {
    if !draft.is_changed() && !shelf.is_changed() && fresh.is_empty() {
        return;
    }
    let typing = focus.get().is_some_and(|e| lines.contains(e));
    for mut field in &mut fields {
        if !typing && field.text != draft.build().name {
            field.text.clone_from(&draft.build().name);
        }
    }
    let on_shelf = draft.file.as_deref().and_then(|id| shelf.get(id));
    let words = match on_shelf {
        Some(saved) if saved.content.as_ref() == Ok(draft.build()) => {
            format!("On your shelf as {}", saved.label())
        }
        Some(saved) => format!("Changed since {} was saved", saved.label()),
        None => "Not on your shelf yet".to_owned(),
    };
    for mut text in &mut status {
        text.set_if_neq(Text(words.clone()));
    }
    for (entity, row) in &rows {
        let on = match row {
            Row::Saved(id) => draft.file.as_ref() == Some(id),
            Row::Stock(shell) => draft.file.is_none() && *draft.build() == Loadout::stock(*shell),
        };
        if on {
            commands.entity(entity).insert(Selected);
        } else {
            commands.entity(entity).remove::<Selected>();
        }
    }
}

/// A name nobody would give a real car.
fn random_name(seed: u64) -> String {
    const FIRST: [&str; 20] = [
        "Angry", "Crumb", "Sock", "Turbo", "Sticky", "Rusty", "Tiny", "Midnight", "Grumpy",
        "Jelly", "Thunder", "Biscuit", "Carpet", "Lost", "Nervous", "Velvet", "Bathtub", "Pocket",
        "Sunday", "Borrowed",
    ];
    const SECOND: [&str; 20] = [
        "Badger", "Cruiser", "Thief", "Toaster", "Wasp", "Bandit", "Button", "Comet", "Pickle",
        "Hamster", "Hammer", "Waffle", "Goblin", "Marble", "Rocket", "Teapot", "Beetle", "Outlaw",
        "Zipper", "Muffin",
    ];
    let mixed = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    let first = FIRST[(mixed >> 32) as usize % FIRST.len()];
    let second = SECOND[(mixed >> 48) as usize % SECOND.len()];
    format!("{first} {second}")
}

fn open(section: Res<Section>) -> bool {
    *section == Section::Saves
}

pub(super) fn plugin(app: &mut App) {
    app.add_plugins((rows::plugin, import::plugin))
        .add_systems(Update, refresh.run_if(open).run_if(super::open));
}

#[cfg(test)]
mod tests {
    use super::super::parts::Part;
    use super::*;

    #[test]
    fn saving_again_changes_the_same_file_and_as_new_makes_another() {
        let mut shelf = Shelf::open(None);
        let mut draft = Draft::new(Loadout::stock(Shell::Zipline));
        draft.rename("Wasp");
        assert_eq!(save(&mut draft, &mut shelf, false), Ok("Wasp".into()));
        assert_eq!(shelf.builds.len(), 1);

        draft.paint("base", |p| p.base = [1, 2, 3]);
        assert_eq!(save(&mut draft, &mut shelf, false), Ok("Wasp".into()));
        assert_eq!(shelf.builds.len(), 1);

        assert_eq!(save(&mut draft, &mut shelf, true), Ok("Wasp 2".into()));
        assert_eq!(shelf.builds.len(), 2);
        assert_eq!(draft.build().name, "Wasp 2");

        // Deleted by hand or in another window: saving puts it back instead of failing.
        let id = draft.file.clone().unwrap();
        shelf.delete(&id).unwrap();
        assert!(save(&mut draft, &mut shelf, false).is_ok());
        assert_eq!(shelf.builds.len(), 2);
    }

    #[test]
    fn a_build_that_cannot_drive_is_not_saved() {
        let mut shelf = Shelf::open(None);
        let mut draft = Draft::new(Loadout::stock(Shell::Dustmite));
        draft
            .fit(Part::Drivetrain(Drivetrain::Treads))
            .expect("fits, but is too heavy");
        assert!(save(&mut draft, &mut shelf, false).is_err());
        assert!(shelf.builds.is_empty());
    }

    #[test]
    fn random_names_fit_and_differ() {
        let names: std::collections::HashSet<String> = (0..200).map(random_name).collect();
        assert!(names.len() > 60, "{}", names.len());
        assert!(names.iter().all(|n| n.chars().count() <= NAME_LENGTH));
    }
}
