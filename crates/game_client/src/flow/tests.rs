//! The way through the screens and matches, in an app without a window. What comes must also go.

use super::{Curtain, Go, Playing, with_command_line};
use argh::FromArgs;
use avian3d::prelude::*;
use bevy::ecs::resource::IsResource;
use bevy::prelude::*;
use bevy::state::app::StatesPlugin;
use bevy::time::TimeUpdateStrategy;
use client_base::cli::Args;
use client_base::prefs::{PlayerBuild, Profile};
use client_base::state::{AppState, MatchView, PauseState};
use client_cars::vehicles::VehicleAssets;
use client_ui::UiModal;
use core_sim::arena::SpawnPoint;
use core_sim::layers::world_layers;
use core_sim::prelude::*;
use net_sync::NetStatus;
use render_rt::prelude::SurfaceLibrary;
use std::collections::BTreeMap;
use std::time::Duration;

/// Longest way from one screen to another, in frames: the curtain, a countdown and some air.
const PATIENCE: u32 = 1500;

fn room(mut commands: Commands, mut info: ResMut<ArenaInfo>) {
    commands.spawn((
        Name::new("Floor"),
        RigidBody::Static,
        Collider::cuboid(300.0, 4.0, 300.0),
        Transform::from_xyz(0.0, -2.0, 0.0),
        GroundSurface::Hardwood,
        world_layers(),
    ));
    info.bounds_min = Vec3::new(-150.0, -20.0, -150.0);
    info.bounds_max = Vec3::new(150.0, 100.0, 150.0);
    info.spawns = (0..12)
        .map(|i| {
            let angle = i as f32 / 12.0 * std::f32::consts::TAU;
            SpawnPoint {
                position: Vec3::new(angle.sin(), 0.0, angle.cos()) * 80.0,
                yaw: angle,
                team: None,
                grid: Some(i),
            }
        })
        .collect();
}

/// The game with its screens and rules, but nothing to look at.
struct Game(App);

impl Game {
    fn new() -> Self {
        let args = Args::from_args(&["rug_burn"], &[]).unwrap();
        let mut app = App::new();
        app.add_plugins((
            MinimalPlugins,
            TransformPlugin,
            StatesPlugin,
            AssetPlugin::default(),
            bevy::mesh::MeshPlugin,
            PhysicsPlugins::default().set(PhysicsInterpolationPlugin::interpolate_all()),
            CoreSimPlugin,
            bot_ai::BotPlugin,
            net_sync::NetPlugin,
        ))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
            1.0 / TICK_HZ,
        )))
        .insert_resource(args)
        .init_resource::<Profile>()
        .init_resource::<PlayerBuild>()
        .init_resource::<SurfaceLibrary>()
        .init_resource::<VehicleAssets>()
        .add_plugins(super::plugin)
        .add_systems(Startup, room);
        app.finish();
        app.cleanup();
        let mut game = Self(app);
        game.until("the menu after loading", |g| {
            g.screen() == AppState::Menu && g.is_open()
        });
        game
    }

    fn until(&mut self, what: &str, there: impl Fn(&Self) -> bool) {
        for _ in 0..PATIENCE {
            self.0.update();
            if there(self) {
                return;
            }
        }
        panic!(
            "never got to {what}: {:?}, {:?}, {:?}",
            self.screen(),
            self.phase(),
            self.0.world().resource::<Curtain>()
        );
    }

    fn go(&mut self, go: Go) {
        self.0.world_mut().write_message(go);
    }

    fn set<S: States + bevy::state::state::FreelyMutableState>(&mut self, state: S) {
        self.0.world_mut().resource_mut::<NextState<S>>().set(state);
    }

    fn screen(&self) -> AppState {
        *self.0.world().resource::<State<AppState>>().get()
    }

    fn view(&self) -> Option<MatchView> {
        self.0
            .world()
            .get_resource::<State<MatchView>>()
            .map(|v| *v.get())
    }

    fn phase(&self) -> MatchPhase {
        self.0.world().resource::<MatchState>().phase
    }

    fn is_open(&self) -> bool {
        self.0.world().resource::<Curtain>().is_open()
    }

    fn time_stands_still(&self) -> bool {
        self.0.world().resource::<Time<Virtual>>().is_paused()
    }

    /// The last seconds have come, and somebody has to win.
    fn last_second(&mut self) {
        let mut state = self.0.world_mut().resource_mut::<MatchState>();
        state.sudden_death = true;
        state.clock = 0.0;
    }

    /// Everything there is, by what it is made of. Resources are entities too, but do not count:
    /// some are only made when the first match asks for them.
    fn census(&mut self) -> BTreeMap<String, usize> {
        let world = self.0.world_mut();
        let mut query = world.query_filtered::<Entity, Without<IsResource>>();
        let everything: Vec<Entity> = query.iter(world).collect();
        let mut census = BTreeMap::new();
        for entity in everything {
            let name = world.get::<Name>(entity).map(ToString::to_string);
            let kind = name.unwrap_or_else(|| {
                let parts = world.inspect_entity(entity).into_iter().flatten();
                let mut names: Vec<_> = parts.map(|(_, c)| c.name().to_string()).collect();
                names.sort();
                names.join(" + ")
            });
            *census.entry(kind).or_default() += 1;
        }
        census
    }
}

#[test]
fn ten_matches_in_a_row_leave_nothing_behind() {
    let mut game = Game::new();
    let at_first = game.census();
    for round in 0..10_u64 {
        let rules = MatchConfig {
            mode: GameMode::ALL[round as usize % GameMode::ALL.len()],
            combatants: 6,
            seed: round,
            minutes: 1.0,
            ..default()
        };
        game.go(Go::Match(rules.clone()));
        game.until("the match", |g| g.is_open() && g.view().is_some());
        assert_eq!(game.phase(), MatchPhase::Countdown, "nobody missed it");
        game.until("the green light", |g| g.phase() == MatchPhase::Live);
        for _ in 0..40 {
            game.0.update();
        }
        match round % 3 {
            // To the end, and home from the podium.
            0 => {
                game.last_second();
                game.until("the podium", |g| {
                    g.view() == Some(MatchView::Results) && g.is_open()
                });
                assert_eq!(game.phase(), MatchPhase::Idle, "the cars are gone by then");
            }
            // Started over from the pause screen, then left in the middle.
            1 => {
                game.set(PauseState::Paused);
                game.0.update();
                game.0.update();
                assert!(game.time_stands_still());
                game.go(Go::Match(rules));
                game.until("the second start", |g| {
                    g.phase() == MatchPhase::Countdown && g.is_open()
                });
                assert!(!game.time_stands_still());
            }
            // Simply left.
            _ => {}
        }
        game.go(Go::Menu);
        game.until("the menu", |g| g.screen() == AppState::Menu && g.is_open());
        assert!(!game.time_stands_still(), "round {round}");
        assert_eq!(
            *game.0.world().resource::<Playing>(),
            Playing::Nothing,
            "round {round}"
        );
        assert_eq!(game.census(), at_first, "left over after round {round}");
    }
}

#[test]
fn the_screens_follow_the_server() {
    let mut game = Game::new();
    let room = || NetStatus::Lobby {
        is_host: false,
        config: MatchConfig::default(),
        players: Vec::new(),
    };
    let playing = || NetStatus::InMatch {
        ping_ms: 20.0,
        rollbacks: 0.0,
    };
    game.go(Go::Lobby);
    game.until("the lobby", |g| g.screen() == AppState::Lobby);
    game.0.insert_resource(room());
    game.0.update();

    // The host starts while somebody is asked whether to leave, and calls it off again.
    game.0.world_mut().spawn(UiModal);
    game.0.insert_resource(playing());
    game.until("the match", |g| g.screen() == AppState::Match);
    let mut questions = game.0.world_mut().query::<&UiModal>();
    let open = questions.iter(game.0.world()).count();
    assert_eq!(open, 0, "the question went with the lobby");
    assert_eq!(*game.0.world().resource::<Playing>(), Playing::Online);
    game.0.insert_resource(room());
    game.until("the lobby again", |g| {
        g.screen() == AppState::Lobby && g.is_open()
    });

    // The host is quicker to leave the podium than this player gets there, who had the menu open.
    game.0.insert_resource(playing());
    game.until("the second match", |g| g.screen() == AppState::Match);
    game.set(PauseState::Paused);
    let seat = SeatResult {
        place: 1,
        slot: SlotId(0),
        name: "Ada".into(),
        team: 0,
        is_bot: false,
        loadout: Loadout::default(),
        score: Score::default(),
        stats: default(),
    };
    game.0.world_mut().resource_mut::<MatchState>().phase = MatchPhase::Over;
    game.0.world_mut().resource_mut::<MatchResults>().seats = vec![seat];
    game.0.update();
    game.0.insert_resource(room());
    game.until("the podium", |g| g.view() == Some(MatchView::Results));
    let pause = game.0.world().resource::<State<PauseState>>();
    assert_eq!(*pause.get(), PauseState::Running, "nothing covers it");

    // The line breaks before the match has opened. The whistle and the numbers of the last match are
    // still there, and nobody may take them for the end of this one.
    let lost = || NetStatus::Failed("The connection was lost.".into());
    game.go(Go::Lobby);
    game.until("the lobby a third time", |g| g.screen() == AppState::Lobby);
    assert_eq!(game.phase(), MatchPhase::Over, "the last match left this");
    game.0.insert_resource(playing());
    game.until("the third match", |g| g.screen() == AppState::Match);
    game.0.insert_resource(lost());
    game.until("the way back", |g| {
        g.screen() == AppState::Lobby && g.is_open()
    });
    assert_eq!(*game.0.world().resource::<Playing>(), Playing::Nothing);

    // It breaks while the curtain is still closing: nobody goes into a match that is gone.
    game.0.insert_resource(room());
    game.0.update();
    game.0.insert_resource(playing());
    game.0.update();
    game.0.update();
    assert!(!game.is_open() && game.screen() == AppState::Lobby);
    game.0.insert_resource(lost());
    for _ in 0..200 {
        game.0.update();
        assert_eq!(game.screen(), AppState::Lobby, "an empty room");
    }
    assert!(game.is_open(), "the lobby can say what happened");
    assert_eq!(*game.0.world().resource::<NetStatus>(), lost());
}

#[test]
fn the_command_line_changes_only_what_it_names() {
    let own = MatchConfig {
        combatants: 4,
        laps: 5,
        ..MatchConfig::for_mode(GameMode::RaceToKill)
    };
    let with = |words: &[&str]| {
        let args = Args::from_args(&["rug_burn"], words).unwrap();
        with_command_line(&own, &args)
    };
    assert_eq!(with(&[]), own);
    assert_eq!(
        with(&["--minutes", "0.5"]),
        MatchConfig {
            minutes: 0.5,
            ..own.clone()
        }
    );
    // Another mode comes with its own length and limit; the number of cars stays.
    assert_eq!(
        with(&["--mode", "deathmatch"]),
        MatchConfig {
            combatants: 4,
            ..MatchConfig::for_mode(GameMode::Deathmatch)
        }
    );
}
