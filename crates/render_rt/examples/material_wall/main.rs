//! A sample of every surface under sun and lamp, for looking at shaders and tuning them.
//!
//! ```text
//! cargo run -p render_rt --profile play --example material_wall -- \
//!     --page 0 --shots "120:captures/wall-0.png" --frames 130
//! ```
//!
//! Arguments: `--page N` (eight samples each, then the cars, then a window), `--close Brass` (one kind
//! and its neighbours from nearby), `--studio NAME` (instead of the wall: real cars under soft boxes,
//! all of them or only one model), `--floor ShagRug` (one slab of any kind instead of the boards in the
//! studio), `--camera "x,y,z:tx,ty,tz:fov"`,
//! `--rt off|hybrid|full|reference`, `--size 1920x1080`, `--scale 0.67`, `--gpu 3090`,
//! `--lamp` (evening: lamp instead of sun), `--turn` (rotates the cars),
//! `--shots "frame:file,..."`, `--frames N`, `--average N` (every picture is the mean of N frames,
//! which shows ray-traced light without its noise), `--shaders DIR` (reads the `.wesl` files from that
//! folder instead of the ones built in, so tuning needs no compiler).

mod run;
mod studio;

use asset_gen::prelude::SurfaceKind;
use bevy::prelude::*;
use render_rt::materials::wall;
use render_rt::prelude::*;

/// `--studio all` shows every car.
const CARS_ALL: &str = "all";

/// Command line, by hand: this is a test tool, not the game.
#[derive(Resource, Clone, Debug)]
pub struct Args {
    pub page: usize,
    pub close: Option<String>,
    pub studio: Option<String>,
    pub floor: Option<String>,
    pub camera: Option<(Vec3, Vec3, f32)>,
    pub rt: RtMode,
    pub size: UVec2,
    pub scale: f32,
    pub gpu: Option<String>,
    pub lamp: bool,
    pub turn: bool,
    pub shots: Vec<(u32, String)>,
    pub frames: u32,
    pub average: u32,
    pub shaders: Option<String>,
}

fn vector(text: &str) -> Vec3 {
    let mut parts = text.split(',').map(|p| p.trim().parse().unwrap_or(0.0));
    let mut next = || parts.next().unwrap_or(0.0);
    Vec3::new(next(), next(), next())
}

impl Args {
    fn parse() -> Self {
        let mut args = Self {
            page: 0,
            close: None,
            studio: None,
            floor: None,
            camera: None,
            rt: RtMode::Full,
            size: UVec2::new(1920, 1080),
            scale: 1.0,
            gpu: None,
            lamp: false,
            turn: false,
            shots: Vec::new(),
            frames: 130,
            average: 1,
            shaders: None,
        };
        let mut it = std::env::args().skip(1);
        while let Some(flag) = it.next() {
            let mut value = || it.next().unwrap_or_default();
            match flag.as_str() {
                "--page" => args.page = value().parse().unwrap_or(0),
                "--close" => args.close = Some(value()),
                "--studio" => args.studio = Some(value()),
                "--floor" => args.floor = Some(value()),
                "--camera" => {
                    let text = value();
                    let mut parts = text.split(':');
                    let mut next = || parts.next().unwrap_or("0,0,0").to_owned();
                    let (eye, target, fov) = (next(), next(), next());
                    args.camera = Some((
                        vector(&eye),
                        vector(&target),
                        fov.parse().ok().filter(|f| *f > 1.0).unwrap_or(40.0),
                    ));
                }
                "--rt" => {
                    args.rt = match value().as_str() {
                        "off" => RtMode::Off,
                        "hybrid" => RtMode::Hybrid,
                        "reference" => RtMode::Reference,
                        _ => RtMode::Full,
                    }
                }
                "--size" => {
                    let text = value();
                    if let Some((w, h)) = text.split_once('x') {
                        args.size =
                            UVec2::new(w.parse().unwrap_or(1920), h.parse().unwrap_or(1080));
                    }
                }
                "--scale" => args.scale = value().parse().unwrap_or(1.0),
                "--gpu" => args.gpu = Some(value()),
                "--lamp" => args.lamp = true,
                "--turn" => args.turn = true,
                "--shots" => {
                    args.shots = value()
                        .split(',')
                        .filter_map(|s| s.split_once(':'))
                        .filter_map(|(f, p)| Some((f.parse().ok()?, p.to_owned())))
                        .collect();
                }
                "--frames" => args.frames = value().parse().unwrap_or(130),
                "--average" => args.average = value().parse().unwrap_or(1).max(1),
                "--shaders" => args.shaders = Some(value()),
                other => eprintln!("unknown argument {other}"),
            }
        }
        args
    }
}

fn spawn(
    mut commands: Commands,
    args: Res<Args>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut surfaces: Surfaces,
) {
    let usual_view = if let Some(only) = &args.studio {
        let only = CARS_ALL.ne(only).then_some(only.as_str());
        studio::build(&mut commands, &mut meshes, &mut surfaces, only);
        let floor = args.floor.as_deref().and_then(SurfaceKind::from_slot_name);
        studio::floor(&mut commands, &mut meshes, &mut surfaces, floor);
        studio::view()
    } else {
        wall::build(&mut commands, &mut meshes, &mut surfaces);
        let close = args.close.as_deref().and_then(wall::close_view);
        let (eye, target) = close.unwrap_or_else(|| wall::page_view(args.page));
        (eye, target, 40.0)
    };
    let (eye, target, fov) = args.camera.unwrap_or(usual_view);
    commands.spawn((
        GameCamera,
        Transform::from_translation(eye).looking_at(target, Vec3::Y),
        Projection::Perspective(PerspectiveProjection {
            fov: fov.to_radians(),
            near: 0.1,
            ..default()
        }),
        LensFocus {
            distance: eye.distance(target),
            strength: 0.0,
            ..default()
        },
    ));
    if args.studio.is_some() {
        return;
    }
    if args.lamp {
        commands.spawn((
            PointLight {
                intensity: 900.0 * 10_000.0,
                color: Color::linear_rgb(1.0, 0.72, 0.42),
                radius: 2.0,
                range: 400.0,
                ..default()
            },
            Transform::from_translation(target + Vec3::new(-14.0, 26.0, 6.0)),
        ));
    } else {
        commands.spawn((
            DirectionalLight {
                illuminance: 4_000.0,
                color: Color::linear_rgb(1.0, 0.93, 0.82),
                ..default()
            },
            Transform::from_xyz(-6.0, 9.0, 7.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
    }
}

fn turn(args: Res<Args>, mut cars: Query<&mut Transform, With<PaintDamage>>) {
    if args.turn {
        for mut car in &mut cars {
            car.rotate_y(0.01);
        }
    }
}

fn main() -> AppExit {
    let args = Args::parse();
    let mut app = App::new();
    run::build(&mut app, &args);
    if args.studio.is_some() {
        app.add_systems(Startup, studio::light);
    }
    app.insert_resource(RenderSettings {
        rt: args.rt,
        render_scale: args.scale,
        dynamic_fps: None,
        ..default()
    })
    .insert_resource(args)
    .add_systems(Startup, spawn)
    .add_systems(Update, turn)
    .run()
}
