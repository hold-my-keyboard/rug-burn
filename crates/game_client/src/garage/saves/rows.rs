//! The list of builds: the player's shelf, and the twelve cars straight from the box.

use super::super::draft::Draft;
use super::super::icons::{Icon, Icons};
use super::super::parts::{Part, Slot};
use super::super::portraits::BuildPicture;
use super::super::shelf::{SavedBuild, Shelf};
use super::super::{Cue, Pointed, fitted};
use crate::ui::*;
use bevy::input_focus::InputFocus;
use bevy::picking::hover::Hovered;
use bevy::prelude::*;
use bevy::ui_widgets::Button;
use core_sim::prelude::*;

/// Tag of the "really delete?" question.
const DELETE: u32 = 6402;

/// The scrolling list; its rows are made again when the shelf changes.
#[derive(Component)]
pub(super) struct BuildList;

/// A row that puts a build on the turntable.
#[derive(Component, Clone, Debug)]
pub(super) enum Row {
    /// A file on the shelf, by its id.
    Saved(String),
    Stock(Shell),
}

/// The bin at the end of a row.
#[derive(Component)]
struct BinButton(String);

/// The build somebody asked to delete, until the question is answered.
#[derive(Resource, Default)]
struct Doomed(Option<String>);

/// The room for words in a row, without and with the bin beside it.
const WORDS: f32 = 284.0;
const WORDS_BY_BIN: f32 = 226.0;

/// The names of some parts of a build: `Zipline, Nail Gatling`.
pub(super) fn names(build: &Loadout, slots: &[Slot]) -> String {
    let names: Vec<&str> = slots.iter().map(|s| Part::of(build, *s).label()).collect();
    names.join(", ")
}

/// Makes the rows again when the shelf or the open file changes.
fn list_builds(
    shelf: Res<Shelf>,
    icons: Res<Icons>,
    lists: Query<(Entity, Ref<BuildList>)>,
    mut commands: Commands,
) {
    for (entity, list) in &lists {
        if !shelf.is_changed() && !list.is_added() {
            continue;
        }
        commands
            .entity(entity)
            .despawn_related::<Children>()
            .with_children(|list| {
                list.spawn(section_title("Your shelf"));
                if shelf.builds.is_empty() {
                    list.spawn((
                        text(
                            "Nothing here yet. Save this build and it stays, whatever you do to the car next.",
                            Face::Regular,
                            20.0,
                            color::INK_SOFT,
                        ),
                        Pickable::IGNORE,
                    ));
                }
                for saved in &shelf.builds {
                    saved_row(list, saved, &icons);
                }
                list.spawn(section_title("Straight from the box"));
                for shell in Shell::ALL {
                    let build = Loadout::stock(shell);
                    let details = names(&build, &[Slot::Drivetrain, Slot::Primary]);
                    build_row(list, Row::Stock(shell), &build.name, &details, Some(&build));
                }
            });
    }
}

fn section_title(words: &str) -> impl Bundle + use<> {
    (
        display(words.to_owned(), 24.0, color::INK),
        TextLayout::no_wrap(),
        Pickable::IGNORE,
    )
}

fn saved_row(list: &mut ChildSpawnerCommands, saved: &SavedBuild, icons: &Icons) {
    let id = saved.id.clone();
    list.spawn(row(8.0)).with_children(|line| {
        match &saved.content {
            Ok(build) => {
                build_row(
                    line,
                    Row::Saved(id.clone()),
                    &build.name,
                    &names(build, &[Slot::Shell, Slot::Primary]),
                    Some(build),
                );
            }
            // The whole story comes up when the row is pressed.
            Err(_) => {
                let words = "This file is damaged";
                build_row(line, Row::Saved(id.clone()), saved.label(), words, None);
            }
        }
        line.spawn((
            BinButton(id),
            Button,
            Focusable,
            Tooltip::new("Take it off the shelf for good"),
            Skin {
                depth: 4.0,
                ..Skin::PAPER
            },
            Node {
                width: px(50),
                height: px(62),
                border: UiRect::all(px(edge::NORMAL)),
                border_radius: BorderRadius::all(px(radius::MEDIUM)),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            },
        ))
        .with_children(|b| {
            b.spawn(icons.node(Icon::Trash, 28.0, color::RED));
        })
        .observe(
            |ev: On<Activate>,
             bins: Query<&BinButton>,
             shelf: Res<Shelf>,
             mut doomed: ResMut<Doomed>,
             mut commands: Commands| {
                if let Ok(BinButton(id)) = bins.get(ev.entity) {
                    ask_to_delete(id, &shelf, &mut doomed, &mut commands);
                }
            },
        );
    });
}

/// One build: a drawing of it, its name and what it is made of. Without a build the file is damaged.
fn build_row(
    list: &mut ChildSpawnerCommands,
    what: Row,
    name: &str,
    details: &str,
    build: Option<&Loadout>,
) {
    let room = match what {
        Row::Saved(_) => WORDS_BY_BIN,
        Row::Stock(_) => WORDS,
    };
    list.spawn((
        Name::new(format!("Build {name}")),
        what,
        Button,
        Focusable,
        Skin {
            depth: 4.0,
            grow: 0.01,
            tilt: 0.0,
            ..Skin::CARD
        },
        Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            // Long names are cut off instead of pushing the bin out of the panel.
            min_width: px(0),
            min_height: px(62),
            padding: UiRect::axes(px(10), px(4)),
            column_gap: px(12),
            border: UiRect::all(px(edge::NORMAL)),
            border_radius: BorderRadius::all(px(radius::MEDIUM)),
            align_items: AlignItems::Center,
            overflow: Overflow::clip(),
            ..default()
        },
    ))
    .with_children(|line| {
        // The car itself, or a grey patch for a file that cannot be read.
        let mut picture = line.spawn((
            Node {
                width: px(96),
                height: px(56),
                flex_shrink: 0.0,
                ..default()
            },
            Pickable::IGNORE,
        ));
        match build {
            Some(build) => {
                picture.insert(BuildPicture(build.clone()));
            }
            None => {
                picture.insert(BackgroundColor(color::GREY));
            }
        }
        line.spawn((
            Node {
                flex_grow: 1.0,
                flex_basis: px(0),
                overflow: Overflow::clip(),
                ..column(0.0)
            },
            Pickable::IGNORE,
        ))
        .with_children(|words| {
            words.spawn((
                display(name, fitted(name, 24.0, room), color::INK),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
            ));
            words.spawn((
                text(
                    details,
                    Face::Regular,
                    17.0,
                    if build.is_some() {
                        color::INK_SOFT
                    } else {
                        color::RED
                    },
                ),
                TextLayout::no_wrap(),
                Pickable::IGNORE,
            ));
        });
    })
    .observe(press_row);
}

fn press_row(
    ev: On<Activate>,
    rows: Query<&Row>,
    shelf: Res<Shelf>,
    mut draft: ResMut<Draft>,
    mut toasts: MessageWriter<Toast>,
) {
    let (build, file) = match rows.get(ev.entity) {
        Ok(Row::Saved(id)) => match shelf.get(id).map(|s| s.content.clone()) {
            Some(Ok(build)) => (build, Some(id.clone())),
            Some(Err(reason)) => {
                toasts.write(Toast::error(reason));
                return;
            }
            None => return,
        },
        Ok(Row::Stock(shell)) => (Loadout::stock(*shell), None),
        Err(_) => return,
    };
    draft.load(build, file);
}

fn ask_to_delete(id: &str, shelf: &Shelf, doomed: &mut Doomed, commands: &mut Commands) {
    let Some(saved) = shelf.get(id) else {
        return;
    };
    doomed.0 = Some(id.to_owned());
    commands.spawn(confirm(
        format!("Delete {}?", saved.label()),
        "It comes off the shelf for good. The car on the turntable stays as it is.",
        "Delete",
        true,
        DELETE,
    ));
}

/// Delete on the keyboard or X on the pad, on the row that has the focus.
fn delete_key(
    keys: Res<ButtonInput<KeyCode>>,
    pad: Pad,
    focus: Res<InputFocus>,
    rows: Query<&Row>,
    shelf: Res<Shelf>,
    mut doomed: ResMut<Doomed>,
    mut commands: Commands,
) {
    let pressed = keys.just_pressed(KeyCode::Delete)
        || pad
            .get()
            .is_some_and(|p| p.just_pressed(GamepadButton::West));
    if pressed && let Some(Row::Saved(id)) = focus.get().and_then(|e| rows.get(e).ok()) {
        ask_to_delete(id, &shelf, &mut doomed, &mut commands);
    }
}

fn delete(
    mut answers: MessageReader<ConfirmAnswer>,
    mut doomed: ResMut<Doomed>,
    mut shelf: ResMut<Shelf>,
    mut draft: ResMut<Draft>,
    mut toasts: MessageWriter<Toast>,
    mut cues: MessageWriter<Cue>,
) {
    for answer in answers.read().filter(|a| a.tag == DELETE) {
        let Some(id) = doomed.0.take().filter(|_| answer.accepted) else {
            continue;
        };
        match shelf.delete(&id) {
            Ok(()) => {
                if draft.file.as_deref() == Some(&*id) {
                    draft.file = None;
                }
                cues.write(Cue::Deleted);
            }
            Err(reason) => {
                toasts.write(Toast::error(reason));
            }
        }
    }
}

/// Which row is under the pointer or the focus: the dashboard shows what it can do.
fn point(
    device: Res<InputDevice>,
    focus: Res<InputFocus>,
    rows: Query<(Entity, &Row, &Hovered)>,
    shelf: Res<Shelf>,
    draft: Res<Draft>,
    mut pointed: ResMut<Pointed>,
) {
    let row = rows
        .iter()
        .find(|(entity, _, hovered)| match *device {
            InputDevice::Mouse => hovered.get(),
            _ => focus.get() == Some(*entity),
        })
        .map(|(_, row, _)| row);
    let build = match row {
        Some(Row::Saved(id)) => shelf.get(id).and_then(|s| s.content.clone().ok()),
        Some(Row::Stock(shell)) => Some(Loadout::stock(*shell)),
        None => None,
    };
    pointed.set_if_neq(Pointed {
        part: None,
        build: build.filter(|b| b != draft.build()),
    });
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Doomed>().add_systems(
        Update,
        (
            delete.run_if(crate::garage::open),
            (delete_key.run_if(not(typing)), list_builds, point)
                .chain()
                .run_if(super::open)
                .run_if(crate::garage::open),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shelf_shows_saved_damaged_and_stock_builds() {
        let mut world = World::new();
        world.init_resource::<Assets<Image>>();
        world.init_resource::<Icons>();
        let mut shelf = Shelf::open(None);
        shelf
            .save_new(&Loadout::stock(Shell::Thimble))
            .expect("saved in memory");
        let mut torn = shelf.builds[0].clone();
        torn.id = "torn".into();
        torn.content = Err("The file is damaged".into());
        shelf.builds.push(torn);
        world.insert_resource(shelf);
        world.spawn(BuildList);
        world.run_system_cached(list_builds).expect("the list");
        world.flush();
        let rows = world.query::<&Row>().iter(&world).count();
        assert_eq!(rows, Shell::ALL.len() + 2);
        // Only what is on the shelf can be thrown away.
        assert_eq!(world.query::<&BinButton>().iter(&world).count(), 2);
    }
}
