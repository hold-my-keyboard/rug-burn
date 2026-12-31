//! The 3D scene behind the menus: toy cars in the bedroom and a slow camera.
//!
//! [`Stage::view`] says what to look at. The camera glides there; behind the closed curtain it
//! jumps. On the title screen it follows the song instead, see [`tour`]. The cars on show follow the
//! state: all twelve around the room in the menu, everybody's in the lobby, the winners on the podium.

use super::results::Report;
use super::tour;
use avian3d::prelude::*;
use bevy::prelude::*;
use client_base::cli::Args;
use client_base::flow::Curtain;
use client_base::music::TitleBar;
use client_base::prefs::PlayerBuild;
use client_base::state::{AppState, MatchView};
use client_cars::vehicles::{Headlights, VehicleModel};
use client_ui::{DESIGN_HEIGHT, ViewMetrics};
use core_sim::layers::Layer;
use core_sim::prelude::*;
use core_sim::vehicle::MAX_SLOTS;
use net_sync::NetStatus;
use render_rt::prelude::*;
use render_rt::upscale::Upscaler;

/// Where the player's car stands: on the rug, in the sun that falls through the window. `y` is
/// looked up, see [`ground`]. The plush whale in the west and the posts of the orange track in the
/// east and south leave a gap here that a full lobby and the podium fit into. It is narrow: a step
/// aside puts a post through a car or in front of one. The tests measure it in the real room.
const CAR_SPOT: Vec3 = Vec3::new(9.0, 0.0, -66.0);
/// Its heading in degrees, and where the camera stands: the sun comes over the camera's shoulder,
/// and the castle of letter blocks is behind the car.
const CAR_HEADING: f32 = -9.0;
const CAR_VIEW: f32 = -169.0;
/// Cars in the lobby stand side by side, this far apart, in rows of a few behind each other. Close
/// together, so that the camera can come close to them.
const LINE_SPACING: f32 = 8.5;
const PER_ROW: usize = 4;
const ROW_SPACING: f32 = 14.0;
/// What the last car of a row takes of the picture beyond its place.
const ROW_END: f32 = 8.0;
/// How far the camera stands from a row for each unit of its width: then the row fills what the list
/// of players leaves free of the picture. A single car wants some air.
const PER_WIDTH: f32 = 1.76;
const NEAREST_ROW: f32 = 26.0;
/// How many degrees the camera looks down on one, two and three rows, to see all cars over the roofs
/// of the ones in front.
const LOOK_DOWN: [f32; MAX_SLOTS.div_ceil(PER_ROW)] = [9.0, 17.5, 20.0];

/// The drawn pile of the rug stands this much above the ground that wheels touch, less what a tyre
/// presses down. A car that is parked for a look would hide its wheels in it.
pub(super) const PILE: f32 = 0.34;

/// How fast the camera glides to a new view, per second.
const GLIDE: f32 = 2.6;
/// The shape of the window that every view is composed for, see [`fit`].
const COMPOSED_FOR: f32 = 16.0 / 9.0;

/// What the camera shows behind a menu.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum View {
    /// All cars, one after the other, wherever they are in the room.
    #[default]
    Tour,
    /// The player's car, with room for a menu on the left.
    Car,
    /// All cars of the lobby.
    LineUp,
    /// The part of the room a mode is about, for the picture on the setup page.
    Room(GameMode),
    /// The first three of the last match.
    Podium,
}

/// Where the camera stands and what it looks at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pose {
    pub eye: Vec3,
    pub target: Vec3,
    /// Vertical, in degrees.
    pub fov: f32,
    /// Shifts the picture sideways, as a share of the height the menus are laid out in: 0.3 puts the
    /// target 324 of their pixels right of the middle, whatever the shape of the window is.
    pub aside: f32,
    /// Depth that stays sharp around the target, and how strong the blur outside is.
    pub range: f32,
    pub blur: f32,
}

#[derive(Resource, Debug, Default)]
pub struct Stage {
    pub view: View,
    /// The car that the tour is at.
    pub car: Option<usize>,
    now: Option<Pose>,
    seconds: f32,
    /// The shot of the tour that the last picture was from.
    shot: Option<usize>,
    /// How dark the picture is, and what is left of the dark of a cut that nobody saw coming.
    shade: f32,
    blink: f32,
}

impl Stage {
    /// Whether the menus own the camera and the scene.
    fn is_on(app: &State<AppState>, view: Option<&State<MatchView>>) -> bool {
        matches!(app.get(), AppState::Menu | AppState::Lobby)
            || view.is_some_and(|v| *v.get() == MatchView::Results)
    }
}

/// The floor below a spot, whatever the room has there. On the rug it is the top of the pile.
fn ground(space: &Space, kinds: &Query<&GroundSurface>, spot: Vec3) -> Vec3 {
    let (height, pile) = below(space, kinds, spot).unwrap_or((spot.y, false));
    spot.with_y(height + if pile { PILE } else { 0.0 })
}

/// The height of the ground below a spot, and whether it has a pile.
fn below(space: &Space, kinds: &Query<&GroundSurface>, spot: Vec3) -> Option<(f32, bool)> {
    const FROM: f32 = 6.0;
    let filter = SpatialQueryFilter::from_mask(Layer::World);
    let from = spot + Vec3::Y * FROM;
    let hit = space.cast_ray(from, Dir3::NEG_Y, FROM * 2.0, true, &filter)?;
    let pile = matches!(kinds.get(hit.entity), Ok(GroundSurface::Carpet));
    Some((from.y - hit.distance, pile))
}

/// A point `height` above and `distance` away from `target`, at `angle` degrees (0 = south).
fn around(target: Vec3, angle: f32, distance: f32, height: f32) -> Vec3 {
    let a = angle.to_radians();
    target + Vec3::new(a.sin() * distance, height, a.cos() * distance)
}

/// The camera in front of whatever stands between it and its target: the room changes, and nobody
/// wants to look at the menus from inside a wall.
fn in_sight(space: &Space, pose: Pose) -> Pose {
    const MARGIN: f32 = 2.0;
    /// What is closer belongs to the target: it stands on it or under it.
    const NEAREST: f32 = 9.0;
    let Ok((direction, length)) = Dir3::new_and_length(pose.eye - pose.target) else {
        return pose;
    };
    let filter = SpatialQueryFilter::from_mask(Layer::World);
    match space.cast_ray(pose.target, direction, length + MARGIN, true, &filter) {
        Some(hit) if hit.distance > NEAREST => Pose {
            eye: pose.target + direction * (hit.distance - MARGIN),
            ..pose
        },
        _ => pose,
    }
}

fn pose(view: View, t: f32, arena: &ArenaInfo, spot: Vec3, cars: usize) -> Pose {
    let sway = |period: f32| (t * std::f32::consts::TAU / period).sin();
    match view {
        // The tour has poses of its own, this is only where it begins.
        View::Tour | View::Car => {
            let target = spot + Vec3::Y * 2.6;
            Pose {
                eye: around(
                    target,
                    CAR_VIEW + 20.0 * sway(58.0),
                    27.0,
                    5.2 + 1.8 * sway(41.0),
                ),
                target,
                fov: 32.0,
                aside: 0.36,
                range: 7.0,
                blur: 0.8,
            }
        }
        View::LineUp => {
            let width = (cars.clamp(1, PER_ROW) - 1) as f32 * LINE_SPACING + ROW_END;
            let behind = cars.div_ceil(PER_ROW).clamp(1, LOOK_DOWN.len()) - 1;
            let depth = behind as f32 * ROW_SPACING;
            let target = spot + Vec3::Y * 3.0 + across() * Vec3::NEG_Z * depth * 0.5;
            let distance = (width * PER_WIDTH).max(NEAREST_ROW) + depth * 0.5;
            let height = distance * LOOK_DOWN[behind].to_radians().tan();
            Pose {
                eye: around(target, CAR_VIEW + 6.0 * sway(47.0), distance, height),
                target,
                fov: 34.0,
                // The middle between the list of players and the edge of the picture.
                aside: 0.315,
                range: 10.0 + depth * 0.7,
                blur: 0.6,
            }
        }
        View::Podium => {
            let target = spot + Vec3::Y * 7.0;
            Pose {
                // The table of numbers is on the right.
                eye: around(
                    target,
                    CAR_VIEW + 8.0 * sway(37.0),
                    80.0,
                    13.0 + 3.0 * sway(29.0),
                ),
                target,
                fov: 34.0,
                aside: -0.35,
                range: 16.0,
                blur: 0.8,
            }
        }
        View::Room(mode) => room_pose(mode, t, arena),
    }
}

/// A look at the arena that says what the mode is about.
fn room_pose(mode: GameMode, t: f32, arena: &ArenaInfo) -> Pose {
    let overview = Pose {
        eye: around(Vec3::new(10.0, 12.0, 0.0), 40.0 + t * 3.0, 125.0, 92.0),
        target: Vec3::new(10.0, 12.0, 0.0),
        fov: 48.0,
        aside: 0.38,
        range: 90.0,
        blur: 0.5,
    };
    match mode {
        GameMode::KingOfTheDresser if !arena.zones.is_empty() => {
            // Every zone gets a look, from the middle of the room: behind most of them is a wall.
            const LOOK: f32 = 9.0;
            let zone = &arena.zones[(t / LOOK) as usize % arena.zones.len()];
            let inwards = (-zone.position.x).atan2(-zone.position.z).to_degrees();
            Pose {
                eye: around(zone.position, inwards + 30.0 * (t * 0.16).sin(), 58.0, 34.0),
                target: zone.position + Vec3::Y * 2.0,
                fov: 42.0,
                range: 26.0,
                blur: 0.7,
                ..overview
            }
        }
        GameMode::RaceToKill if arena.checkpoints.len() > 1 => {
            // Along the course from gate to gate, a little above it.
            const PER_GATE: f32 = 2.8;
            let gates = arena.checkpoints.len();
            let along = t / PER_GATE;
            let at = |i: usize| arena.checkpoints[i % gates].position;
            let spline = |x: f32| {
                let (i, f) = (x.floor() as usize, x.fract());
                let [a, b, c, d] = [at(i + gates - 1), at(i), at(i + 1), at(i + 2)];
                // Catmull-Rom: smooth, and through every gate.
                0.5 * ((2.0 * b)
                    + (c - a) * f
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f
                    + (3.0 * b - a - 3.0 * c + d) * f * f * f)
            };
            Pose {
                eye: spline(along) + Vec3::Y * 24.0,
                target: spline(along + 0.75) + Vec3::Y * 4.0,
                fov: 58.0,
                range: 40.0,
                blur: 0.5,
                ..overview
            }
        }
        GameMode::TeamDemolition => {
            let home = |team: u8| {
                let spots: Vec<Vec3> = arena
                    .spawns
                    .iter()
                    .filter(|s| s.team == Some(team))
                    .map(|s| s.position)
                    .collect();
                (!spots.is_empty()).then(|| spots.iter().sum::<Vec3>() / spots.len() as f32)
            };
            match (home(0), home(1)) {
                (Some(red), Some(blue)) => {
                    // Over the shoulder of one team towards the other, changing sides slowly.
                    let swing = 0.5 + 0.5 * (t * 0.12).cos();
                    let from = blue.lerp(red, swing);
                    let to = red.lerp(blue, swing);
                    Pose {
                        eye: from + (from - to).normalize_or(Vec3::X) * 34.0 + Vec3::Y * 58.0,
                        target: to.lerp(from, 0.35),
                        fov: 50.0,
                        ..overview
                    }
                }
                _ => overview,
            }
        }
        _ => overview,
    }
}

/// What the lens has to do in a window of this size, in pixels of the menus. The views are composed
/// for 16:9. A narrower window shows as much from side to side, or cars would slide under the menus:
/// first everything gets a little smaller, then the picture shows more above and below. Returns how
/// much wider the view gets by the first, and by the second.
fn fit(window: Vec2) -> (f32, f32) {
    if window.min_element() <= 0.0 {
        // Not laid out yet.
        return (1.0, 1.0);
    }
    (
        (DESIGN_HEIGHT * COMPOSED_FOR / window.x).max(1.0),
        (window.y / DESIGN_HEIGHT).max(1.0),
    )
}

/// Keeps the camera on what the stage wants to show.
fn film(
    time: Res<Time<Real>>,
    args: Res<Args>,
    curtain: Res<Curtain>,
    arena: Res<ArenaInfo>,
    metrics: Res<ViewMetrics>,
    app: Res<State<AppState>>,
    view: Option<Res<State<MatchView>>>,
    cars: Query<(), With<Shown>>,
    spot: Res<Spot>,
    space: Space,
    places: Res<Places>,
    title: Res<TitleBar>,
    mut stage: ResMut<Stage>,
    mut camera: Query<
        (
            &mut Transform,
            &mut Projection,
            &mut LensFocus,
            Option<&mut Upscaler>,
        ),
        With<GameCamera>,
    >,
) {
    let stage = &mut *stage;
    if !Stage::is_on(&app, view.as_deref()) {
        *stage = Stage {
            view: stage.view,
            seconds: stage.seconds,
            ..default()
        };
        return;
    }
    let dt = time.delta_secs().min(0.05);
    stage.seconds += dt;
    let look = (stage.view == View::Tour && !places.0.is_empty()).then(|| {
        let clock = stage.seconds / tour::BAR;
        let bar = match tour::rehearsal() {
            Some((from, speed)) => from + clock * speed,
            None => title.0.unwrap_or(clock),
        };
        tour::look(bar, &places.0)
    });
    let shot = look.as_ref().map(|look| look.shot);
    // From the last shot into the first one the camera just goes on.
    let round = (stage.shot, shot) == (Some(tour::LAST), Some(0));
    let cut = shot != stage.shot && !round;
    if cut {
        stage.now = None;
        stage.blink = 1.0;
    }
    stage.blink = (stage.blink - dt / tour::OPEN).max(0.0);
    stage.shade = look.as_ref().map_or(0.0, |l| l.shade).max(stage.blink);
    stage.shot = shot;
    stage.car = look.as_ref().and_then(|look| look.car);
    let touring = look.is_some();
    let goal = match look {
        Some(look) => look.pose,
        None => in_sight(
            &space,
            pose(
                stage.view,
                stage.seconds,
                &arena,
                spot.0,
                cars.iter().count(),
            ),
        ),
    };
    let hidden = touring || curtain.cover >= 1.0;
    let ease = 1.0 - (-GLIDE * dt).exp();
    let now = match stage.now {
        Some(p) if !hidden => Pose {
            eye: p.eye.lerp(goal.eye, ease),
            target: p.target.lerp(goal.target, ease),
            fov: p.fov.lerp(goal.fov, ease),
            aside: p.aside.lerp(goal.aside, ease),
            range: p.range.lerp(goal.range, ease),
            blur: p.blur.lerp(goal.blur, ease),
        },
        _ => goal,
    };
    stage.now = Some(now);
    let Ok((mut transform, mut projection, mut lens, upscaler)) = camera.single_mut() else {
        return;
    };
    if args.camera.is_some() {
        return;
    }
    if cut && let Some(mut upscaler) = upscaler {
        upscaler.reset = true;
    }
    let looking = Transform::from_translation(now.eye).looking_at(now.target, Vec3::Y);
    let distance = now.eye.distance(now.target);
    let (wider, taller) = fit(metrics.size);
    // Half the height of the menus, on a wall one unit away.
    let half = (now.fov.to_radians() / 2.0).tan() * wider;
    let shifted = now.target - looking.right() * now.aside * 2.0 * half * distance;
    *transform = looking.looking_at(shifted, Vec3::Y);
    if let Projection::Perspective(lens) = &mut *projection {
        lens.fov = 2.0 * (half * taller).atan();
    }
    *lens = LensFocus {
        distance,
        range: now.range,
        strength: now.blur,
        ..default()
    };
}

/// A display car of the stage, with its place in the row.
#[derive(Component)]
pub struct Shown(pub usize);

/// The spot the cars stand around, on the ground.
#[derive(Resource)]
pub struct Spot(pub Vec3);

/// Where the cars of the title screen stand, see [`tour::STOPS`].
#[derive(Resource, Default)]
struct Places(Vec<Transform>);

/// What makes the picture dark between two shots. It lies below the menus.
#[derive(Component)]
struct Shade;

fn hang_shade(mut commands: Commands) {
    commands.spawn((
        Name::new("Shade"),
        Shade,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::NONE),
        GlobalZIndex(-10),
        Pickable::IGNORE,
    ));
}

fn darken(stage: Res<Stage>, mut shades: Query<&mut BackgroundColor, With<Shade>>) {
    for mut shade in &mut shades {
        shade.set_if_neq(BackgroundColor(Color::BLACK.with_alpha(stage.shade)));
    }
}

/// Which way the row of cars runs: across the view of the camera.
pub fn across() -> Quat {
    Quat::from_rotation_y(CAR_VIEW.to_radians())
}

/// Puts the right cars on the stage and takes them away again.
fn cast(
    mut commands: Commands,
    app: Res<State<AppState>>,
    view: Option<Res<State<MatchView>>>,
    build: Res<PlayerBuild>,
    net: Res<NetStatus>,
    results: Res<Report>,
    space: Space,
    kinds: Query<&GroundSurface>,
    mut spot: ResMut<Spot>,
    mut places: ResMut<Places>,
    mut shown: Query<(
        Entity,
        &Shown,
        &mut VehicleModel,
        &mut Transform,
        &mut Headlights,
    )>,
) {
    if app.is_changed() || view.as_ref().is_some_and(|v| v.is_changed()) {
        spot.0 = ground(&space, &kinds, CAR_SPOT);
        places.0 = (tour::STOPS.iter())
            .map(|stop| tour::stand_on(stop, |at| below(&space, &kinds, at)))
            .collect();
        // Where it also stands in an empty lobby.
        places.0[tour::OWN] = stand(spot.0, 0, 1);
    }
    let spot = spot.0;
    let mut wanted: Vec<(Loadout, Transform)> = Vec::new();
    match app.get() {
        AppState::Menu => wanted.extend(tour::cars(&build.0).into_iter().zip(places.0.clone())),
        AppState::Lobby => match &*net {
            NetStatus::Lobby { players, .. } => {
                for (i, player) in players.iter().enumerate() {
                    let loadout = if player.is_you {
                        build.0.clone()
                    } else {
                        Loadout::stock(player.shell)
                    };
                    wanted.push((loadout, stand(spot, i, players.len())));
                }
            }
            _ => wanted.push((build.0.clone(), stand(spot, 0, 1))),
        },
        AppState::Match if view.is_some_and(|v| *v.get() == MatchView::Results) => {
            for (place, seat) in results.0.podium().iter().enumerate() {
                let step = across() * super::results::PODIUM[place].top();
                wanted.push((
                    seat.loadout.clone(),
                    Transform::from_translation(spot + step).with_rotation(heading()),
                ));
            }
        }
        _ => {}
    }
    let lights = |index| match app.get() {
        AppState::Menu => tour::headlights(index),
        _ => Headlights::Auto,
    };
    let mut there = vec![false; wanted.len()];
    for (entity, Shown(index), mut model, mut transform, mut lamps) in &mut shown {
        let Some((loadout, place)) = wanted.get(*index) else {
            commands.entity(entity).despawn();
            continue;
        };
        there[*index] = true;
        if model.0 != *loadout {
            model.0 = loadout.clone();
        }
        transform.set_if_neq(*place);
        lamps.set_if_neq(lights(*index));
    }
    for (index, (loadout, place)) in wanted.into_iter().enumerate() {
        if !there[index] {
            commands.spawn((
                Name::new("Display car"),
                Shown(index),
                VehicleModel(loadout),
                lights(index),
                place,
            ));
        }
    }
}

fn heading() -> Quat {
    Quat::from_rotation_y(CAR_HEADING.to_radians())
}

/// Place `index` of `count`: rows of [`PER_ROW`], each centred, the first one in front.
fn stand(spot: Vec3, index: usize, count: usize) -> Transform {
    let (row, column) = (index / PER_ROW, index % PER_ROW);
    let in_row = (count - row * PER_ROW).min(PER_ROW);
    // Every other row stands in the gaps of the one before, a little to the left: on the right
    // are the posts of the track.
    let shift = if row % 2 == 1 && in_row == PER_ROW {
        -0.5
    } else {
        0.0
    };
    let place = Vec3::new(
        (column as f32 - (in_row as f32 - 1.0) / 2.0 + shift) * LINE_SPACING,
        0.0,
        row as f32 * -ROW_SPACING,
    );
    Transform::from_translation(spot + across() * place).with_rotation(heading())
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Stage>()
        .init_resource::<Places>()
        // A game without sound has no jukebox that would bring it.
        .init_resource::<TitleBar>()
        .insert_resource(Spot(CAR_SPOT))
        .add_systems(Startup, hang_shade)
        .add_systems(Update, cast)
        .add_systems(
            PostUpdate,
            (film.before(TransformSystems::Propagate), darken.after(film)),
        );
}

#[cfg(test)]
mod tests {
    use super::super::results::PODIUM;
    use super::*;
    use arena_bedroom::level::{Level, world::StaticWorld};
    use asset_gen::prelude::Detail;

    /// Room for the largest car, whoever stands where: width, height and length.
    const CAR: Vec3 = Vec3::new(5.4, 5.0, 11.0);
    /// Wheels stand on the ground and may touch it. Everything above this height may not.
    const OFF_THE_GROUND: f32 = 0.6;
    /// Seconds into the slow swing of the camera at which the tests look.
    const LOOKS: [f32; 5] = [0.0, 9.0, 18.0, 27.0, 36.0];

    struct Room {
        level: Level,
        world: StaticWorld,
        spot: Vec3,
    }

    impl Room {
        fn new() -> Self {
            let level = Level::build(Detail::SolidsOnly);
            let world = StaticWorld::new(&level.piece.solids);
            let (y, kind) = world
                .ground(CAR_SPOT.x, CAR_SPOT.z, 6.0)
                .expect("there is a floor");
            assert_eq!(kind, GroundSurface::Carpet, "the cars stand on the rug");
            Self {
                level,
                world,
                spot: CAR_SPOT.with_y(y),
            }
        }

        /// Whether a box standing on the ground at `place` is clear of the room.
        fn is_free(&self, place: Transform, size: Vec3) -> bool {
            let high = size.y - OFF_THE_GROUND;
            let body = Collider::cuboid(size.x, high, size.z);
            let middle = place.translation + Vec3::Y * (OFF_THE_GROUND + high / 2.0);
            !self.world.touches(&body, place.with_translation(middle))
        }

        /// Whether the camera sees this point.
        fn sees(&self, eye: Vec3, point: Vec3) -> bool {
            let way = point - eye;
            self.world.cast(eye, way, way.length()).is_none()
        }
    }

    #[test]
    fn a_full_lobby_has_room_and_everybody_is_seen() {
        let room = Room::new();
        for cars in 1..=MAX_SLOTS {
            for car in 0..cars {
                let place = stand(room.spot, car, cars);
                assert!(
                    room.is_free(place, CAR),
                    "car {car} of {cars} stands in something at {}",
                    place.translation
                );
                let below = place.translation;
                let ground = room.world.ground(below.x, below.z, 6.0);
                assert!(
                    ground.is_some_and(|(y, _)| (y - below.y).abs() < 0.3),
                    "car {car} of {cars} does not stand on the rug at {below}"
                );
                for t in LOOKS {
                    let eye = pose(View::LineUp, t, &room.level.info, room.spot, cars).eye;
                    assert!(
                        room.sees(eye, below + Vec3::Y * CAR.y * 0.6),
                        "something hides car {car} of {cars} after {t} s"
                    );
                }
            }
        }
    }

    #[test]
    fn narrow_windows_show_as_much_from_side_to_side() {
        // In pixels of the menus: 16:9, 21:9, 16:10, 4:3 and 5:4, see `ui::layout`.
        let shapes = [
            (1920.0, 1080.0),
            (2580.0, 1080.0),
            (1728.0, 1080.0),
            (1728.0, 1296.0),
            (1728.0, 1382.4),
        ];
        for (width, height) in shapes {
            let (wider, taller) = fit(Vec2::new(width, height));
            let sideways = wider * taller * width / height;
            assert!(
                sideways > COMPOSED_FOR - 1e-3,
                "{width} x {height} shows only {sideways}"
            );
        }
        assert_eq!(fit(Vec2::new(1920.0, 1080.0)), (1.0, 1.0));
        assert_eq!(fit(Vec2::ZERO), (1.0, 1.0));
    }

    #[test]
    fn cars_do_not_stand_in_each_other() {
        for cars in 1..=MAX_SLOTS {
            let places: Vec<Vec3> = (0..cars)
                .map(|car| heading().inverse() * stand(Vec3::ZERO, car, cars).translation)
                .collect();
            for (a, one) in places.iter().enumerate() {
                for (b, other) in places.iter().enumerate().skip(a + 1) {
                    let apart = (*one - *other).abs();
                    assert!(
                        apart.x > CAR.x + 1.0 || apart.z > CAR.z + 1.0,
                        "cars {a} and {b} of {cars} are too close"
                    );
                }
            }
        }
    }

    #[test]
    fn the_podium_has_room_and_is_seen() {
        let room = Room::new();
        for (index, step) in PODIUM.iter().enumerate() {
            let top = step.top();
            let base = room.spot + across() * top.with_y(0.0);
            let place = Transform::from_translation(base).with_rotation(across());
            assert!(
                room.is_free(place, step.size().with_y(top.y + CAR.y)),
                "block {index} of the podium stands in something at {base}"
            );
            for t in LOOKS {
                let eye = pose(View::Podium, t, &room.level.info, room.spot, 3).eye;
                assert!(
                    room.sees(eye, room.spot + across() * (top + Vec3::Y * CAR.y * 0.6)),
                    "something hides place {index} of the podium after {t} s"
                );
            }
        }
    }

    #[test]
    fn the_first_row_is_in_front_and_rows_are_centred() {
        let local = |i, n| across().inverse() * stand(Vec3::ZERO, i, n).translation;
        assert!(local(0, 1).length() < 1e-4);
        // Along the row to the right, and the next row further away from the camera.
        assert!(local(1, 2).x > local(0, 2).x);
        assert!((local(0, 2).x + local(1, 2).x).abs() < 1e-3);
        assert!(local(4, 5).z < local(0, 5).z);
    }
}
