//! A film of the game: every picture in full quality, with the sound that belongs to it.
//!
//! `--offscreen --fixed-step --film clip.mp4 --sound clip.wav` moves the game on by 1/60 s per picture,
//! however long a picture takes, and hands the pictures to `ffmpeg`, which has to be installed. Next to
//! the film lies a list, `clip.txt`: where the film begins in the sound, and what happened when.
//!
//! `GAME_FILM_CODEC` replaces the encoder, for example with `-c:v h264_nvenc -qp 14`.

use crate::capture::OffscreenTarget;
use avian3d::prelude::LinearVelocity;
use bevy::prelude::*;
use bevy::render::gpu_readback::{Readback, ReadbackComplete};
use client_base::cli::Args;
use client_base::state::AppState;
use core_sim::prelude::*;
use render_rt::prelude::GameCamera;
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;

/// Pictures per second.
const RATE: f32 = 60.0;
/// Pictures that wait for the encoder before the game waits for it, too.
const WAITING: usize = 6;
/// Pictures between two lines about the own car.
const GLANCE: u32 = 15;
/// What happens further away than this is not worth a line.
const NEAR: f32 = 110.0;
/// Rams weaker than this are not worth a line either.
const RAM: f32 = 1500.0;
/// Rows of a texture arrive filled up to a multiple of this.
const ROW: usize = 256;

#[derive(Resource)]
struct Film {
    size: UVec2,
    /// Pictures of the game so far, counted like everywhere else from the moment it is loaded.
    frame: u32,
    /// The first one of the film.
    from: u32,
    pictures: Option<SyncSender<Vec<u8>>>,
    encoder: Option<JoinHandle<io::Result<()>>>,
    list: Option<BufWriter<File>>,
}

impl Film {
    /// Seconds since the film began.
    fn seconds(&self) -> f32 {
        self.frame.saturating_sub(self.from) as f32 / RATE
    }

    fn write(&mut self, line: std::fmt::Arguments) {
        if let Some(list) = &mut self.list
            && let Err(error) = writeln!(list, "{line}")
        {
            warn!("the list of the film ends here: {error}");
            self.list = None;
        }
    }
}

/// Closes the film properly when the game ends.
impl Drop for Film {
    fn drop(&mut self) {
        self.pictures = None;
        let Some(encoder) = self.encoder.take() else {
            return;
        };
        match encoder.join() {
            Ok(Ok(())) => info!("the film is {:.1} s long", self.seconds()),
            Ok(Err(error)) => error!("the film is broken: {error}"),
            Err(_) => error!("the film is broken: its writer panicked"),
        }
    }
}

pub fn plugin(app: &mut App) {
    let args = app.world().resource::<Args>().clone();
    let Some(path) = &args.film else { return };
    if !args.offscreen || !args.fixed_step {
        error!("--film needs --offscreen and --fixed-step");
        return;
    }
    let path = Path::new(path);
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let size = args.output_size();
    let mut encoder = encoder(path, size);
    let (pictures, reel) = sync_channel(WAITING);
    let list = File::create(path.with_extension("txt"));
    if let Err(error) = &list {
        warn!("no list for the film: {error}");
    }
    app.insert_resource(Film {
        size,
        frame: 0,
        from: args.film_from.max(1),
        pictures: Some(pictures),
        encoder: Some(std::thread::spawn(move || feed(&mut encoder, &reel))),
        list: list.ok().map(BufWriter::new),
    })
    .add_systems(Last, (roll, note).chain());
}

/// `ffmpeg`, waiting for pictures. They are sRGB; players expect the numbers of HD television.
fn encoder(path: &Path, size: UVec2) -> Command {
    let mut ffmpeg = Command::new("ffmpeg");
    ffmpeg
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgba", "-framerate", "60"])
        .args(["-video_size", &format!("{}x{}", size.x, size.y)])
        .args(["-i", "-", "-vf"])
        .arg("scale=out_color_matrix=bt709:out_range=tv,format=yuv420p")
        .args(["-color_primaries", "bt709", "-color_trc", "bt709"])
        .args(["-colorspace", "bt709", "-color_range", "tv"]);
    match std::env::var("GAME_FILM_CODEC") {
        Ok(codec) => ffmpeg.args(codec.split_whitespace()),
        Err(_) => ffmpeg.args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "14"]),
    };
    ffmpeg.arg(path).stdin(Stdio::piped());
    ffmpeg
}

/// Runs on its own thread until the last picture is written.
fn feed(encoder: &mut Command, pictures: &Receiver<Vec<u8>>) -> io::Result<()> {
    let mut encoder = encoder.spawn()?;
    if let Some(mut pipe) = encoder.stdin.take() {
        for picture in pictures {
            pipe.write_all(&picture)?;
        }
    }
    let status = encoder.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("ffmpeg says {status}")))
    }
}

/// Counts pictures and starts the camera at the first one that belongs to the film.
fn roll(
    mut commands: Commands,
    state: Res<State<AppState>>,
    time: Res<Time<Real>>,
    target: Option<Res<OffscreenTarget>>,
    mut film: ResMut<Film>,
) {
    if *state.get() == AppState::Loading {
        return;
    }
    film.frame += 1;
    if film.frame != film.from {
        return;
    }
    let Some(target) = target else { return };
    commands
        .spawn((Name::new("Film"), Readback::texture(target.0.clone())))
        .observe(keep);
    // The recording of the sound has run since the program started.
    let begin = time.elapsed_secs_f64() - time.delta_secs_f64();
    film.write(format_args!("sound {begin:.5}"));
}

/// A picture has arrived from the graphics card, in the order in which they were drawn.
fn keep(mut picture: On<ReadbackComplete>, mut film: ResMut<Film>) {
    let picture = std::mem::take(&mut picture.data);
    let picture = without_padding(picture, film.size.x as usize * 4);
    if let Some(reel) = &film.pictures
        && reel.send(picture).is_err()
    {
        error!("nobody takes the pictures of the film any more");
        film.pictures = None;
    }
}

fn without_padding(picture: Vec<u8>, row: usize) -> Vec<u8> {
    let stride = row.next_multiple_of(ROW);
    if stride == row {
        return picture;
    }
    picture
        .chunks(stride)
        .flat_map(|line| &line[..row.min(line.len())])
        .copied()
        .collect()
}

/// Writes down what is worth cutting to: `second TAB what TAB distance to the lens TAB own or -`.
fn note(
    mut cues: MessageReader<FxCue>,
    car: Query<(&Vehicle, &Transform, &LinearVelocity), With<LocalVehicle>>,
    eye: Query<&Transform, (With<GameCamera>, Without<LocalVehicle>)>,
    mut film: ResMut<Film>,
) {
    if film.frame < film.from {
        cues.clear();
        return;
    }
    let second = film.seconds();
    let car = car.single().ok();
    let eye = eye.single().map_or(Vec3::ZERO, |eye| eye.translation);
    if film.frame.is_multiple_of(GLANCE)
        && let Some((_, place, velocity)) = car
    {
        let Vec3 { x, y, z } = place.translation;
        let speed = velocity.length();
        film.write(format_args!(
            "{second:.2}\tcar {speed:.0} at {x:.0} {y:.0} {z:.0}\t{:.0}\town",
            place.translation.distance(eye)
        ));
    }
    for cue in cues.read() {
        let Some((point, who)) = worth_a_line(cue) else {
            continue;
        };
        let away = point.distance(eye);
        let own = car.is_some_and(|(car, ..)| who.contains(&Some(car.slot)));
        if away < NEAR || own {
            let own = if own { "own" } else { "-" };
            film.write(format_args!("{second:.2}\t{cue:?}\t{away:.0}\t{own}"));
        }
    }
}

/// Where it happened and to whom.
fn worth_a_line(cue: &FxCue) -> Option<(Vec3, [Option<SlotId>; 2])> {
    Some(match *cue {
        FxCue::Explosion { point, .. } => (point, [None, None]),
        FxCue::EmpPulse { slot, point, .. }
        | FxCue::Landed { slot, point, .. }
        | FxCue::Boosted { slot, point }
        | FxCue::Trick { slot, point, .. }
        | FxCue::PartLost { slot, point, .. } => (point, [Some(slot), None]),
        FxCue::Ram {
            a,
            b,
            point,
            strength,
            ..
        } if strength > RAM && b.is_some() => (point, [Some(a), b]),
        FxCue::Crushed { victim, by, point } => (point, [Some(victim), by]),
        FxCue::Wrecked {
            slot, by, point, ..
        } => (point, [Some(slot), by]),
        FxCue::PropBroken { point, .. } => (point, [None, None]),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn padding_goes_and_pictures_stay() {
        // Three pixels per row, two rows.
        let row: Vec<u8> = (1..=12).collect();
        let mut padded = row.clone();
        padded.resize(ROW, 0);
        let picture = [padded.clone(), padded].concat();
        assert_eq!(without_padding(picture, 12), [row.clone(), row].concat());
        let whole = vec![7; 2 * ROW];
        assert_eq!(without_padding(whole.clone(), ROW), whole);
    }

    #[test]
    fn a_wreck_is_worth_a_line_and_a_shot_is_not() {
        let wreck = FxCue::Wrecked {
            slot: SlotId(3),
            by: Some(SlotId(0)),
            source: DamageSource::Ram,
            point: Vec3::X,
        };
        let (point, who) = worth_a_line(&wreck).expect("a wreck");
        assert_eq!(point, Vec3::X);
        assert!(who.contains(&Some(SlotId(0))) && who.contains(&Some(SlotId(3))));
        let tracer = FxCue::Tracer {
            weapon: DamageSource::Ram,
            from: Vec3::ZERO,
            to: Vec3::X,
        };
        assert!(worth_a_line(&tracer).is_none());
    }
}
