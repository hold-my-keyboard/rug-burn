//! The workbench where a [`Loadout`](core_sim::loadout::Loadout) is built: parts, tuning, paint, saves.
//!
//! * [`parts`], [`draft`], [`facts`]: what can be bolted on, the build being worked on, and what it
//!   is good at. Plain data, no interface.
//! * [`shelf`], [`share`]: saved builds on disk and as text.
//! * [`screen`] lays out the interface: [`cards`], [`paint`] or [`saves`] on the left, [`dash`] or the
//!   stickers on the right.
//! * [`portraits`]: the drawings on the cards.
//! * [`stage`]: the car on its turntable and the camera. [`set`]: the workbench around it. [`drop`]:
//!   new parts fall onto the car. [`show_off`]: then they show what they can do. [`touch`]: pressing
//!   a part of the car opens its page.
//!
//! The build the player drives is [`PlayerBuild`]: it follows the draft whenever that is legal. The
//! network hears about it from `flow::online`.

mod cards;
mod choreography;
mod dash;
mod draft;
mod drop;
mod facts;
mod icons;
mod paint;
mod parts;
mod portraits;
mod saves;
mod screen;
mod set;
mod share;
mod shelf;
mod show_off;
mod stage;
mod touch;

use crate::cli::Args;
use crate::prefs::PlayerBuild;
use crate::state::AppState;
use crate::ui::ToastInset;
use bevy::prelude::*;
use core_sim::prelude::*;
use draft::Draft;
use parts::Part;
pub use parts::Slot;

/// The platter under the car, for its motor's sound.
pub use set::Turntable;

/// Where messages appear: under the tabs, in design pixels from the top.
const BELOW_TABS: f32 = 128.0;

/// What the left panel shows.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Section {
    #[default]
    Shell,
    Drivetrain,
    Primary,
    Secondary,
    Core,
    Paint,
    Saves,
}

impl Section {
    pub const ALL: [Self; 7] = [
        Self::Shell,
        Self::Drivetrain,
        Self::Primary,
        Self::Secondary,
        Self::Core,
        Self::Paint,
        Self::Saves,
    ];

    /// The word on its tab.
    fn label(self) -> &'static str {
        match self {
            Self::Shell => "Shell",
            Self::Drivetrain => "Wheels",
            Self::Primary => "Weapon",
            Self::Secondary => "Gadget",
            Self::Core => "Core",
            Self::Paint => "Paint",
            Self::Saves => "Saves",
        }
    }

    /// The place on the car this section is about.
    fn slot(self) -> Option<Slot> {
        Some(match self {
            Self::Shell => Slot::Shell,
            Self::Drivetrain => Slot::Drivetrain,
            Self::Primary => Slot::Primary,
            Self::Secondary => Slot::Secondary,
            Self::Core => Slot::Core,
            Self::Paint | Self::Saves => return None,
        })
    }
}

/// What the pointer or the focus is on, and the build that would come of it if it changes anything.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Pointed {
    pub part: Option<Part>,
    pub build: Option<Loadout>,
}

/// Things that happen on the bench: for sounds, and for the parts that drop onto the car.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    /// A new part is on its way down.
    PartDropped(Slot),
    /// It hit the car.
    PartLanded(Slot),
    /// This part does not go there.
    Rejected,
    /// A colour, a finish or stripes went on.
    Painted,
    /// A sticker went on.
    Stuck,
    /// A build went onto the shelf.
    Saved,
    /// A build went into the bin.
    Deleted,
}

/// The size at which display letters fit a width: long names get smaller instead of being cut off.
fn fitted(words: &str, largest: f32, width: f32) -> f32 {
    /// Average width of a letter as a share of its height.
    const LETTER: f32 = 0.55;
    let letters = words.chars().count().max(1) as f32;
    (width / (letters * LETTER)).min(largest)
}

/// Run condition: somebody is in the garage.
fn open(state: Res<State<AppState>>) -> bool {
    *state.get() == AppState::Garage
}

fn enter(
    build: Res<PlayerBuild>,
    garage_class: Option<ResMut<crate::audio::GarageClass>>,
    mut commands: Commands,
) {
    commands.insert_resource(Draft::new(build.0.clone()));
    commands.insert_resource(Pointed::default());
    commands.insert_resource(ToastInset(BELOW_TABS));
    if let Some(mut gc) = garage_class {
        gc.set_if_neq(crate::audio::GarageClass(Some(build.0.shell.class())));
    }
}

fn leave(garage_class: Option<ResMut<crate::audio::GarageClass>>, mut commands: Commands) {
    commands.insert_resource(ToastInset::default());
    if let Some(mut gc) = garage_class {
        gc.set_if_neq(crate::audio::GarageClass(None));
    }
}

/// Keeps [`crate::audio::GarageClass`] synchronized with the active draft shell while in the garage.
fn sync_garage_class(draft: Res<Draft>, garage_class: Option<ResMut<crate::audio::GarageClass>>) {
    let Some(mut gc) = garage_class else {
        return;
    };
    let next = crate::audio::GarageClass(Some(draft.build().shell.class()));
    gc.set_if_neq(next);
}

/// Whatever leaves the garage is legal: the build the player drives only follows a legal draft.
fn follow_draft(draft: Res<Draft>, mut build: ResMut<PlayerBuild>) {
    if draft.is_changed() && draft.build().is_legal() && build.0 != *draft.build() {
        build.0 = draft.build().clone();
    }
}

pub fn plugin(app: &mut App) {
    // A scripted run must not touch anybody's files, unless it brings its own folder.
    let scripted = app
        .world()
        .get_resource::<Args>()
        .is_some_and(Args::scripted);
    let own_folder = std::env::var_os("GAME_DATA_DIR").is_some();
    let root = shelf::data_dir().filter(|_| !scripted || own_folder);
    app.insert_resource(shelf::Shelf::open(root))
        .init_resource::<crate::audio::GarageClass>()
        .init_resource::<crate::audio::GaragePlayback>()
        .init_resource::<Section>()
        .init_resource::<Pointed>()
        .init_resource::<icons::Icons>()
        .insert_resource(Draft::new(Loadout::default()))
        .add_message::<Cue>()
        .add_systems(OnEnter(AppState::Garage), enter)
        .add_systems(OnExit(AppState::Garage), leave)
        .add_systems(Update, (follow_draft, sync_garage_class).run_if(open))
        .add_plugins((
            screen::plugin,
            cards::plugin,
            portraits::plugin,
            paint::plugin,
            saves::plugin,
            dash::plugin,
            choreography::plugin,
            stage::plugin,
            drop::plugin,
            show_off::plugin,
            set::plugin,
        ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_get_smaller_and_short_ones_stay() {
        assert_eq!(fitted("Skiff", 24.0, 200.0), 24.0);
        let long = "The Carpet Shark of Doom";
        let size = fitted(long, 24.0, 200.0);
        assert!(size < 24.0 && size > 10.0, "{size}");
        assert_eq!(fitted("", 24.0, 200.0), 24.0);
    }

    #[test]
    fn only_legal_builds_leave_the_garage() {
        let mut app = App::new();
        let mut draft = Draft::new(Loadout::stock(Shell::Dustmite));
        draft
            .fit(Part::Drivetrain(Drivetrain::Treads))
            .expect("treads can be bolted on");
        app.insert_resource(draft)
            .init_resource::<PlayerBuild>()
            .add_systems(Update, follow_draft);
        app.update();
        assert_eq!(
            *app.world().resource::<PlayerBuild>(),
            PlayerBuild::default()
        );
        app.world_mut()
            .resource_mut::<Draft>()
            .fit(Part::Drivetrain(Drivetrain::Slick))
            .expect("slicks fit");
        app.update();
        let build = &app.world().resource::<PlayerBuild>().0;
        assert_eq!(build.drivetrain, Drivetrain::Slick);
        assert_eq!(build.shell, Shell::Dustmite);
    }

    #[test]
    fn garage_class_syncs_with_draft_and_clears_on_exit() {
        use bevy::ecs::system::RunSystemOnce;

        let mut world = World::new();
        world.insert_resource(PlayerBuild(Loadout::stock(Shell::Longhaul)));
        world.init_resource::<crate::audio::GarageClass>();

        world.run_system_once(enter).expect("enter runs");
        assert_eq!(
            world.resource::<crate::audio::GarageClass>().0,
            Some(VehicleClass::BigRig)
        );

        world
            .resource_mut::<Draft>()
            .fit(Part::Shell(Shell::Thimble))
            .expect("shell switches");
        world.run_system_once(sync_garage_class).expect("sync runs");
        assert_eq!(
            world.resource::<crate::audio::GarageClass>().0,
            Some(VehicleClass::Tank)
        );

        world.run_system_once(leave).expect("leave runs");
        assert_eq!(world.resource::<crate::audio::GarageClass>().0, None);
    }
}
