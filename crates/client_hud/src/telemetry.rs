//! Performance overlay (F3): what the renderer, the simulation and the network are doing.

use super::ink::{Align, Face, Paint, Pen};
use super::stage::{Anchor, Canvas};
use avian3d::prelude::{PhysicsSchedule, PhysicsStepSystems};
use bevy::prelude::*;
use client_base::input::{Action, Controls};
use client_base::prefs::HudPrefs;
use client_ui::color::*;
use leafwing_input_manager::prelude::*;
use net_sync::NetStatus;
use render_rt::prelude::*;
use std::collections::VecDeque;
use std::time::Instant;

const WIDTH: f32 = 372.0;
const PAD: f32 = 16.0;
const LINE: f32 = 23.0;
/// Height of the panel without its rows, and of the radar in the corner below it.
const HEAD: f32 = PAD * 2.0 + 118.0;
const RADAR: f32 = 250.0;
const TEXT: f32 = 18.0;
/// Bars of the frame graph, one per frame, and the milliseconds its height stands for.
const BARS: usize = 170;
const GRAPH_MS: f32 = 33.3;
const GRAPH_HEIGHT: f32 = 60.0;
/// The numbers are read, not watched: they change this often.
const REFRESH: f32 = 0.25;
/// Passes shown, slowest first.
const PASSES: usize = 9;
/// How fast averages follow.
const SMOOTH: f32 = 0.06;

/// Running averages of everything that nobody else measures.
#[derive(Resource, Default)]
pub struct Meter {
    frames: VecDeque<f32>,
    tick: Stopwatch,
    /// The physics engine's share of the tick.
    physics: Stopwatch,
    /// Milliseconds the instruments took on the processor in the last frames. Other programs
    /// interrupt now and then, so the overlay shows the one in the middle.
    hud: VecDeque<f32>,
    /// The text on screen, refreshed now and then.
    rows: Vec<Row>,
    age: f32,
}

/// Average duration of something that happens again and again.
#[derive(Default)]
struct Stopwatch {
    started: Option<Instant>,
    ms: f32,
}

impl Stopwatch {
    fn start(&mut self) {
        self.started = Some(Instant::now());
    }

    fn stop(&mut self) {
        if let Some(started) = self.started.take() {
            blend(&mut self.ms, started.elapsed().as_secs_f32() * 1000.0);
        }
    }
}

/// Label, value, and for a pass the length of its bar.
struct Row(String, String, Option<f32>);

fn blend(average: &mut f32, value: f32) {
    if *average <= 0.0 {
        *average = value;
    }
    *average += (value - *average) * SMOOTH;
}

fn remember(list: &mut VecDeque<f32>, value: f32) {
    list.push_back(value);
    if list.len() > BARS {
        list.pop_front();
    }
}

fn median(list: &VecDeque<f32>) -> f32 {
    let mut sorted: Vec<f32> = list.iter().copied().collect();
    sorted.sort_by(f32::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or(0.0)
}

pub fn toggle(controls: Query<&ActionState<Action>, With<Controls>>, mut prefs: ResMut<HudPrefs>) {
    if controls
        .iter()
        .any(|actions| actions.just_pressed(&Action::Telemetry))
    {
        prefs.telemetry = !prefs.telemetry;
    }
}

pub fn draw(
    mut canvas: Canvas,
    mut meter: ResMut<Meter>,
    time: Res<Time<Real>>,
    prefs: Res<HudPrefs>,
    telemetry: Res<RenderTelemetry>,
    net: Option<Res<NetStatus>>,
) {
    let meter = &mut *meter;
    let ms = time.delta_secs() * 1000.0;
    remember(&mut meter.hud, canvas.ink.since_wipe());
    remember(&mut meter.frames, ms);
    meter.age += time.delta_secs();
    if !prefs.telemetry {
        meter.rows.clear();
        return;
    }
    if meter.rows.is_empty() || meter.age > REFRESH {
        meter.age = 0.0;
        meter.rows = rows(meter, &telemetry, net.as_deref());
    }
    let top = canvas.stage.below_bar(WIDTH);
    // With large instruments the quickest passes, which are the last rows, make room for the radar.
    let room = canvas.stage.area.height() / canvas.stage.scale.max(0.1) - top - RADAR - HEAD;
    let count = meter.rows.len().min((room.max(0.0) / LINE) as usize);
    let mut corner = canvas.hung(Anchor::TopLeft);
    let mut pen = corner.at(Vec2::Y * top);
    let height = HEAD + count as f32 * LINE;
    let area = Rect::new(0.0, 0.0, WIDTH, height);
    pen.plate(area, 12.0, 0.0, NIGHT.with_alpha(0.9));

    let at = Vec2::new(PAD, PAD + 16.0);
    let fps = format!("{:.0}", telemetry.fps);
    let width = pen.text(
        &fps,
        at,
        44.0,
        Face::Display,
        Align::Left,
        Paint::flat(WHITE),
    );
    let soft = Paint::flat(PAPER_DIM);
    pen.text(
        "fps",
        at + Vec2::new(width + 6.0, 7.0),
        20.0,
        Face::Bold,
        Align::Left,
        soft,
    );
    let right = Vec2::new(WIDTH - PAD, PAD + 7.0);
    let frame = format!("{:.1} ms", telemetry.frame_ms);
    pen.text(
        &frame,
        right,
        24.0,
        Face::Display,
        Align::Right,
        Paint::flat(WHITE),
    );
    let low = format!("1 % low {:.0} fps", telemetry.low_fps);
    pen.text(
        &low,
        right + Vec2::Y * 22.0,
        TEXT,
        Face::Bold,
        Align::Right,
        soft,
    );

    let graph = Rect::new(PAD, PAD + 44.0, WIDTH - PAD, PAD + 44.0 + GRAPH_HEIGHT);
    graph_of(&mut pen, graph, &meter.frames);
    let mut y = graph.max.y + 22.0;
    for Row(label, value, share) in meter.rows.iter().take(count) {
        if let Some(share) = share {
            let bar = Rect::new(PAD, y - 9.0, PAD + (WIDTH - 2.0 * PAD) * share, y + 9.0);
            pen.slab(bar, 3.0, Paint::flat(BLUE.with_alpha(0.45)));
        }
        let left = Vec2::new(PAD + 6.0, y);
        pen.text(label, left, TEXT, Face::Bold, Align::Left, soft);
        let right = Vec2::new(WIDTH - PAD - 6.0, y);
        pen.text(
            value,
            right,
            TEXT,
            Face::Bold,
            Align::Right,
            Paint::flat(WHITE),
        );
        y += LINE;
    }
}

/// One bar per frame, with lines at 120 and 60 frames per second.
fn graph_of(pen: &mut Pen, area: Rect, frames: &VecDeque<f32>) {
    pen.slab(area, 4.0, Paint::flat(INK));
    let step = area.width() / BARS as f32;
    let first = BARS - frames.len().min(BARS);
    for (index, ms) in frames.iter().enumerate() {
        let color = match *ms {
            ms if ms < 9.0 => MINT,
            ms if ms < 17.5 => YELLOW,
            _ => RED_LIT,
        };
        let x = area.min.x + (first + index) as f32 * step;
        let top = area.max.y - (ms / GRAPH_MS).min(1.0) * area.height();
        let bar = Rect::new(x, top, x + step, area.max.y);
        pen.slab(bar, 0.0, Paint::flat(color));
    }
    for ms in [1000.0 / 120.0, 1000.0 / 60.0] {
        let y = area.max.y - ms / GRAPH_MS * area.height();
        let line = Rect::new(area.min.x, y - 0.75, area.max.x, y + 0.75);
        pen.slab(line, 0.0, Paint::flat(PAPER.with_alpha(0.4)));
    }
}

fn rows(meter: &Meter, render: &RenderTelemetry, net: Option<&NetStatus>) -> Vec<Row> {
    let row = |label: &str, value: String| Row(label.into(), value, None);
    let size = |size: UVec2| format!("{} x {}", size.x, size.y);
    let mut rows = vec![
        row(
            "Graphics card",
            render.adapter.replace("NVIDIA GeForce ", ""),
        ),
        row("Lighting", render.rt.label().into()),
        row(
            "Resolution",
            if render.internal_resolution == render.output_resolution {
                size(render.output_resolution)
            } else {
                let from = size(render.internal_resolution);
                format!("{from} > {}", size(render.output_resolution))
            },
        ),
        row(
            "Triangles, draw calls",
            format!(
                "{:.2} M, {}",
                render.triangles as f64 / 1.0e6,
                render.draw_calls
            ),
        ),
        row(
            "Meshes after culling",
            format!("{} of {}", render.instances, render.tested_instances),
        ),
        row(
            "Graphics memory",
            format!("{:.2} GB", render.vram_mb / 1024.0),
        ),
        row("Processor", format!("{:.2} ms", render.cpu_ms)),
        row(
            "Simulation",
            format!("{:.2} ms, physics {:.2}", meter.tick.ms, meter.physics.ms),
        ),
        row("Instruments", format!("{:.3} ms", median(&meter.hud))),
        row(
            "Network",
            match net {
                Some(NetStatus::InMatch { ping_ms, rollbacks }) => {
                    format!("{ping_ms:.0} ms, {rollbacks:.1} rollbacks/s")
                }
                Some(NetStatus::Connecting { .. }) => "connecting".into(),
                Some(NetStatus::Lobby { .. }) => "lobby".into(),
                _ => "offline".into(),
            },
        ),
        row("Graphics", format!("{:.2} ms", render.gpu_ms)),
    ];
    let longest = render.passes.first().map_or(1.0, |pass| pass.1.max(0.01));
    rows.extend(render.passes.iter().take(PASSES).map(|(name, ms)| {
        let share = (ms / longest).clamp(0.0, 1.0);
        Row(short(name), format!("{ms:.2}"), Some(share))
    }));
    rows
}

/// `main_opaque_pass_3d` -> `main opaque pass 3d`, cut to the column.
fn short(name: &str) -> String {
    name.replace(['_', '/'], " ").chars().take(28).collect()
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Meter>()
        .add_systems(FixedFirst, |mut meter: ResMut<Meter>| meter.tick.start())
        .add_systems(FixedLast, |mut meter: ResMut<Meter>| meter.tick.stop())
        .add_systems(
            PhysicsSchedule,
            (
                (|mut meter: ResMut<Meter>| meter.physics.start())
                    .in_set(PhysicsStepSystems::First),
                (|mut meter: ResMut<Meter>| meter.physics.stop()).in_set(PhysicsStepSystems::Last),
            ),
        )
        .add_systems(Update, toggle);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_overlay_lists_the_slowest_passes_with_their_share() {
        let render = RenderTelemetry {
            passes: (0..20)
                .map(|n| (format!("pass_{n}"), 4.0 / (n + 1) as f32))
                .collect(),
            triangles: 2_500_000,
            vram_mb: 3072.0,
            internal_resolution: UVec2::new(1280, 720),
            output_resolution: UVec2::new(1920, 1080),
            ..default()
        };
        let net = NetStatus::InMatch {
            ping_ms: 24.0,
            rollbacks: 3.5,
        };
        let rows = rows(&Meter::default(), &render, Some(&net));
        let bars: Vec<f32> = rows.iter().filter_map(|row| row.2).collect();
        assert_eq!(bars.len(), PASSES);
        assert_eq!(bars[0], 1.0);
        assert!((bars[1] - 0.5).abs() < 1e-6);
        let find = |label: &str| rows.iter().find(|r| r.0 == label).map(|r| r.1.as_str());
        assert_eq!(find("Resolution"), Some("1280 x 720 > 1920 x 1080"));
        assert_eq!(find("Network"), Some("24 ms, 3.5 rollbacks/s"));
        assert_eq!(find("Graphics memory"), Some("3.00 GB"));
        assert_eq!(find("pass 1"), Some("2.00"));
    }

    #[test]
    fn one_interrupted_frame_does_not_change_the_cost_shown() {
        let mut list = VecDeque::new();
        for frame in 0..BARS * 2 {
            remember(&mut list, if frame.is_multiple_of(50) { 9.0 } else { 0.1 });
        }
        assert_eq!((list.len(), median(&list)), (BARS, 0.1));
        assert_eq!(median(&VecDeque::new()), 0.0);
    }

    #[test]
    fn averages_start_at_the_first_value() {
        let mut average = 0.0;
        blend(&mut average, 2.0);
        assert_eq!(average, 2.0);
        blend(&mut average, 4.0);
        assert!(average > 2.0 && average < 2.5);
    }
}
