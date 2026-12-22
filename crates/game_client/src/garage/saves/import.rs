//! Builds from files: the import dialog, and a file dropped on the window.

use super::super::Cue;
use super::super::draft::Draft;
use super::super::parts::Slot;
use super::super::shelf::{Shelf, read_build};
use super::rows::names;
use crate::ui::*;
use bevy::prelude::*;
use bevy::ui_widgets::{Button, ScrollArea};
use bevy::window::FileDragAndDrop;
use core_sim::prelude::*;
use std::path::PathBuf;

/// Files offered by the import dialog.
const MOST_IMPORTS: usize = 40;

/// A file in the import dialog.
#[derive(Component)]
struct ImportRow(PathBuf);

pub(super) fn import_dialog(shelf: &Shelf, commands: &mut Commands) -> Result<(), String> {
    let folder = shelf
        .share_folder()
        .ok_or("Files are switched off in this run")?;
    let files = shelf.importable();
    if files.is_empty() {
        return Err(format!("Put build files into {}", folder.display()));
    }
    let mut dialog = commands.spawn(modal(
        "Import a build",
        text(
            format!("From {}", folder.display()),
            Face::Regular,
            20.0,
            color::INK_SOFT,
        ),
        (
            ImportList,
            ScrollArea,
            Node {
                max_height: px(520),
                overflow: Overflow::scroll_y(),
                padding: UiRect::all(px(8)),
                ..column(8.0)
            },
        ),
    ));
    let rows: Vec<(PathBuf, Result<Loadout, String>)> = files
        .into_iter()
        .take(MOST_IMPORTS)
        .map(|path| {
            let build = read_build(&path);
            (path, build)
        })
        .collect();
    dialog.insert(Offers(rows));
    Ok(())
}

/// Where the rows of the import dialog go.
#[derive(Component)]
struct ImportList;

/// What the import dialog offers, until its rows are made.
#[derive(Component)]
struct Offers(Vec<(PathBuf, Result<Loadout, String>)>);

fn fill_import_dialog(
    dialogs: Query<(Entity, &Offers)>,
    lists: Query<Entity, Added<ImportList>>,
    mut commands: Commands,
) {
    let (Ok((dialog, Offers(rows))), Some(list)) = (dialogs.single(), lists.iter().next()) else {
        return;
    };
    commands.entity(list).with_children(|list| {
        for (path, build) in rows {
            let file = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let words = match build {
                Ok(build) => format!(
                    "{}: {}",
                    build.name,
                    names(build, &[Slot::Shell, Slot::Drivetrain, Slot::Primary])
                ),
                Err(reason) => reason.clone(),
            };
            let mut row = list.spawn((
                ImportRow(path.clone()),
                Button,
                Focusable,
                Skin {
                    depth: 4.0,
                    tilt: 0.0,
                    grow: 0.0,
                    ..Skin::CARD
                },
                Node {
                    padding: UiRect::axes(px(16), px(8)),
                    border: UiRect::all(px(edge::NORMAL)),
                    border_radius: BorderRadius::all(px(radius::MEDIUM)),
                    flex_shrink: 0.0,
                    ..column(0.0)
                },
                children![
                    (
                        display(file, 24.0, color::INK),
                        TextLayout::no_wrap(),
                        Pickable::IGNORE
                    ),
                    (
                        text(words, Face::Regular, 18.0, color::INK_SOFT),
                        TextLayout::no_wrap(),
                        Pickable::IGNORE
                    ),
                ],
            ));
            if build.is_err() {
                row.insert(InteractionDisabled);
            }
            row.observe(
                move |ev: On<Activate>,
                      rows: Query<&ImportRow>,
                      mut importer: Importer,
                      mut commands: Commands| {
                    if let Ok(ImportRow(path)) = rows.get(ev.entity) {
                        importer.take(path);
                    }
                    commands.entity(dialog).despawn();
                },
            );
        }
    });
    commands.entity(dialog).remove::<Offers>();
}

/// Reads a file onto the turntable.
#[derive(bevy::ecs::system::SystemParam)]
struct Importer<'w> {
    draft: ResMut<'w, Draft>,
    toasts: MessageWriter<'w, Toast>,
    cues: MessageWriter<'w, Cue>,
}

impl Importer<'_> {
    fn take(&mut self, path: &std::path::Path) {
        match read_build(path) {
            Ok(build) => {
                self.toasts
                    .write(Toast::good(format!("{} is on the turntable", build.name)));
                self.draft.load(build, None);
            }
            Err(reason) => {
                self.toasts.write(Toast::error(reason));
                self.cues.write(Cue::Rejected);
            }
        }
    }
}

/// A file dropped on the window goes onto the turntable, in every section.
fn dropped_file(mut drops: MessageReader<FileDragAndDrop>, mut importer: Importer) {
    for drop in drops.read() {
        if let FileDragAndDrop::DroppedFile { path_buf, .. } = drop {
            importer.take(path_buf);
        }
    }
}

pub(super) fn plugin(app: &mut App) {
    app.add_systems(
        Update,
        (dropped_file, fill_import_dialog).run_if(crate::garage::open),
    );
}
