//! Asks the graphics card what a frame cost: when it began and finished it, and what was left to
//! draw after culling. The answers arrive a few frames later and stop nobody.

use super::{FromRenderer, blend};
use bevy::pbr::{MeshInputUniform, MeshUniform};
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::batching::gpu_preprocessing::{
    BatchedInstanceBuffers, IndirectParametersBuffers, IndirectParametersBuffersSettings,
    PreprocessWorkItemBuffers,
};
use bevy::render::render_resource::*;
use bevy::render::renderer::{
    PendingCommandBuffers, RenderDevice, RenderGraph, RenderGraphSystems, RenderQueue,
};
use bevy::render::view::prepare_windows;
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

/// Frames whose numbers may be on their way at the same time.
const SLOTS: usize = 4;
/// The draw commands are read back once in so many frames.
const DRAWS_EVERY: u32 = 8;
/// Bytes of the two time stamps at the start of the staging buffer.
const STAMPS: u64 = 16;
/// Bytes of a draw command, for meshes with and without an index buffer.
const INDEXED: usize = 20;
const PLAIN: usize = 16;

/// Meshes drawn in a frame, over all views.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Draws {
    pub commands: u32,
    pub instances: u32,
    pub tested: u32,
    pub triangles: u64,
}

fn word(bytes: &[u8], index: usize) -> u32 {
    bytes
        .get(index * 4..index * 4 + 4)
        .and_then(|b| b.try_into().ok())
        .map_or(0, u32::from_le_bytes)
}

/// Adds up a table of draw commands of `stride` bytes each. Cards that skip empty commands fill
/// the table in runs, and `runs` holds the length and the start of each; without it all count.
fn count(commands: &[u8], stride: usize, runs: Option<&[u8]>, sum: &mut Draws) {
    let len = commands.len() / stride;
    let mut add = |entry: usize| {
        let command = &commands[entry * stride..];
        let (corners, instances) = (word(command, 0), word(command, 1));
        if instances > 0 {
            sum.commands += 1;
            sum.instances += instances;
            sum.triangles += u64::from(corners / 3) * u64::from(instances);
        }
    };
    match runs {
        Some(runs) => {
            for run in 0..runs.len() / 8 {
                let start = word(runs, run * 2 + 1) as usize;
                let end = start.saturating_add(word(runs, run * 2) as usize);
                (start..end.min(len)).for_each(&mut add);
            }
        }
        None => (0..len).for_each(add),
    }
}

/// Where the draw commands of one kind of mesh in one render phase lie in the staging buffer.
struct Table {
    commands: Range<u64>,
    runs: Range<u64>,
    stride: usize,
}

const FREE: u8 = 0;
const WAITING: u8 = 1;
const READY: u8 = 2;
const LOST: u8 = 3;

/// The numbers of one frame on their way back from the card.
struct Slot {
    stamps: wgpu::QuerySet,
    resolved: Buffer,
    staging: Buffer,
    used: u64,
    tables: Vec<Table>,
    tested: u32,
    state: Arc<AtomicU8>,
}

impl Slot {
    fn new(device: &RenderDevice) -> Self {
        Self {
            stamps: device
                .wgpu_device()
                .create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("telemetry_stamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: 2,
                }),
            resolved: device.create_buffer(&BufferDescriptor {
                label: Some("telemetry_stamps"),
                size: STAMPS,
                usage: BufferUsages::QUERY_RESOLVE | BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            staging: staging(device, STAMPS),
            used: STAMPS,
            tables: Vec::new(),
            tested: 0,
            state: Arc::new(AtomicU8::new(FREE)),
        }
    }

    /// Milliseconds of the frame, and its draws if they were asked for.
    fn read(&self, period_ns: f32, runs: bool) -> Option<(f32, Option<Draws>)> {
        let bytes = self.staging.slice(..self.used).get_mapped_range().ok()?;
        let half = |i| u64::from(word(&bytes, i));
        let stamp = |i: usize| (half(i * 2 + 1) << 32) | half(i * 2);
        let ms = stamp(1).saturating_sub(stamp(0)) as f64 * f64::from(period_ns) / 1.0e6;
        let part = |range: &Range<u64>| &bytes[range.start as usize..range.end as usize];
        let draws = (!self.tables.is_empty()).then(|| {
            let mut sum = Draws {
                tested: self.tested,
                ..default()
            };
            for table in &self.tables {
                let runs = runs.then(|| part(&table.runs));
                count(part(&table.commands), table.stride, runs, &mut sum);
            }
            sum
        });
        Some((ms as f32, draws))
    }
}

fn staging(device: &RenderDevice, size: u64) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some("telemetry_staging"),
        size: size.next_power_of_two(),
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    })
}

/// Exists on cards that can time their own work.
#[derive(Resource)]
struct Reader {
    slots: Vec<Slot>,
    current: Option<usize>,
    frame: u32,
    period_ns: f32,
    /// Whether the card fills the draw commands in runs.
    runs: bool,
}

fn start(mut commands: Commands, device: Res<RenderDevice>, queue: Res<RenderQueue>) {
    let clock = WgpuFeatures::TIMESTAMP_QUERY | WgpuFeatures::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    if !device.features().contains(clock) {
        return;
    }
    commands.insert_resource(Reader {
        slots: (0..SLOTS).map(|_| Slot::new(&device)).collect(),
        current: None,
        frame: 0,
        period_ns: queue.get_timestamp_period(),
        runs: device
            .features()
            .contains(WgpuFeatures::MULTI_DRAW_INDIRECT_COUNT),
    });
}

/// Collects what has arrived and marks the start of this frame.
fn begin(
    reader: Option<ResMut<Reader>>,
    numbers: Res<FromRenderer>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
) {
    let Some(mut reader) = reader else { return };
    for slot in &reader.slots {
        let state = slot.state.load(Ordering::Acquire);
        if state == READY {
            if let Some((ms, draws)) = slot.read(reader.period_ns, reader.runs) {
                numbers.change(|n| {
                    blend(&mut n.gpu_ms, ms);
                    n.draws = draws.unwrap_or(n.draws);
                });
            }
            slot.staging.unmap();
        }
        if state != WAITING {
            slot.state.store(FREE, Ordering::Release);
        }
    }
    reader.frame = reader.frame.wrapping_add(1);
    reader.current = reader
        .slots
        .iter()
        .position(|slot| slot.state.load(Ordering::Acquire) == FREE);
    let Some(slot) = reader.current else { return };
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
    encoder.write_timestamp(&reader.slots[slot].stamps, 0);
    pending.push_encoder(encoder, "telemetry_begin");
}

/// Marks the end of the frame and copies the numbers to where the CPU can read them.
fn end(
    reader: Option<ResMut<Reader>>,
    device: Res<RenderDevice>,
    mut pending: ResMut<PendingCommandBuffers>,
    indirect: Option<Res<IndirectParametersBuffers>>,
    batched: Option<Res<BatchedInstanceBuffers<MeshUniform, MeshInputUniform>>>,
) {
    let Some(mut reader) = reader else { return };
    let Some(current) = reader.current else {
        return;
    };
    let with_draws = reader.frame.is_multiple_of(DRAWS_EVERY);
    let slot = &mut reader.slots[current];
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor::default());
    encoder.write_timestamp(&slot.stamps, 1);
    encoder.resolve_query_set(&slot.stamps, 0..2, &slot.resolved, 0);

    slot.tables.clear();
    slot.used = STAMPS;
    let mut copies: Vec<(&Buffer, Range<u64>)> = Vec::new();
    if with_draws && let Some(indirect) = &indirect {
        for phase in indirect.values() {
            let (indexed, plain) = (&phase.indexed, &phase.non_indexed);
            for (commands, runs, len, stride, runs_len) in [
                (
                    indexed.data_buffer(),
                    indexed.batch_sets_buffer(),
                    indexed.batch_count(),
                    INDEXED,
                    phase.batch_set_count(true),
                ),
                (
                    plain.data_buffer(),
                    plain.batch_sets_buffer(),
                    plain.batch_count(),
                    PLAIN,
                    phase.batch_set_count(false),
                ),
            ] {
                let (Some(commands), Some(runs)) = (commands, runs) else {
                    continue;
                };
                let table = Table {
                    commands: slot.used..slot.used + (len * stride) as u64,
                    runs: 0..0,
                    stride,
                };
                let end = table.commands.end + (runs_len * 8) as u64;
                let table = Table {
                    runs: table.commands.end..end,
                    ..table
                };
                copies.push((commands, table.commands.clone()));
                copies.push((runs, table.runs.clone()));
                // Mapping wants multiples of eight.
                slot.used = end.next_multiple_of(8);
                slot.tables.push(table);
            }
        }
        slot.tested = batched.map_or(0, |batched| tested(&batched));
    }
    if slot.staging.size() < slot.used {
        slot.staging = staging(&device, slot.used);
    }
    encoder.copy_buffer_to_buffer(&slot.resolved, 0, &slot.staging, 0, STAMPS);
    for (from, to) in copies {
        if to.start < to.end {
            encoder.copy_buffer_to_buffer(from, 0, &slot.staging, to.start, to.end - to.start);
        }
    }
    pending.push_encoder(encoder, "telemetry_end");
}

/// Meshes the card was asked to look at, in all views.
fn tested(batched: &BatchedInstanceBuffers<MeshUniform, MeshInputUniform>) -> u32 {
    batched
        .phase_instance_buffers
        .values()
        .flat_map(|phase| phase.work_item_buffers.values())
        .map(|items| match items {
            PreprocessWorkItemBuffers::Direct(items) => items.len(),
            PreprocessWorkItemBuffers::Indirect {
                indexed,
                non_indexed,
                ..
            } => indexed.len() + non_indexed.len(),
        })
        .sum::<usize>() as u32
}

/// Asks for the numbers of the frame that was just handed to the card.
fn ask(reader: Option<ResMut<Reader>>) {
    let Some(mut reader) = reader else { return };
    let Some(current) = reader.current.take() else {
        return;
    };
    let slot = &reader.slots[current];
    let state = slot.state.clone();
    state.store(WAITING, Ordering::Release);
    slot.staging
        .slice(..slot.used)
        .map_async(MapMode::Read, move |result| {
            let new = if result.is_ok() { READY } else { LOST };
            state.store(new, Ordering::Release);
        });
}

/// Stopwatch of the render thread. Waiting for the display does not count as work.
#[derive(Resource, Default)]
struct RenderThread {
    begin: Option<Instant>,
    waiting: Option<Instant>,
    waited: Duration,
}

pub(super) fn plugin(app: &mut App, numbers: FromRenderer) {
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
        return;
    };
    render_app
        .insert_resource(numbers)
        // Without this the draw commands cannot be copied.
        .insert_resource(IndirectParametersBuffersSettings {
            allow_copies_from_indirect_parameter_buffers: true,
        })
        .init_resource::<RenderThread>()
        .add_systems(RenderStartup, start)
        .add_systems(
            Render,
            (
                (|mut thread: ResMut<RenderThread>| {
                    thread.begin = Some(Instant::now());
                    thread.waited = Duration::ZERO;
                })
                .before(RenderSystems::ExtractCommands),
                (|mut thread: ResMut<RenderThread>| thread.waiting = Some(Instant::now()))
                    .in_set(RenderSystems::PrepareViews)
                    .before(prepare_windows),
                (|mut thread: ResMut<RenderThread>| {
                    thread.waited = thread
                        .waiting
                        .take()
                        .map_or(Duration::ZERO, |t| t.elapsed());
                })
                .in_set(RenderSystems::PrepareViews)
                .after(prepare_windows),
                (|mut thread: ResMut<RenderThread>, numbers: Res<FromRenderer>| {
                    if let Some(begin) = thread.begin.take() {
                        let work = begin.elapsed().saturating_sub(thread.waited);
                        numbers.change(|n| blend(&mut n.cpu_ms, work.as_secs_f32() * 1000.0));
                    }
                })
                .after(RenderSystems::Render)
                .before(RenderSystems::Cleanup),
            ),
        )
        .add_systems(
            RenderGraph,
            (
                begin.in_set(RenderGraphSystems::Begin),
                end.after(RenderGraphSystems::Render)
                    .before(RenderGraphSystems::Submit),
                ask.in_set(RenderGraphSystems::Finish),
            ),
        );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// Three draw commands for indexed meshes: the second was culled away.
    fn commands() -> Vec<u8> {
        bytes(&[
            300, 4, 0, 0, 0, //
            900, 0, 0, 0, 4, //
            30, 10, 0, 0, 5,
        ])
    }

    #[test]
    fn draws_without_instances_do_not_count() {
        let mut sum = Draws::default();
        count(&commands(), INDEXED, None, &mut sum);
        assert_eq!((sum.commands, sum.instances), (2, 14));
        assert_eq!(sum.triangles, 100 * 4 + 10 * 10);
    }

    #[test]
    fn only_the_filled_runs_count() {
        let mut sum = Draws::default();
        // One entry from the start; the rest of the table is left over from an older frame.
        count(&commands(), INDEXED, Some(&bytes(&[1, 0])), &mut sum);
        assert_eq!((sum.commands, sum.instances, sum.triangles), (1, 4, 400));
        // A run that claims to be longer than the table is cut off.
        let mut sum = Draws::default();
        count(&commands(), INDEXED, Some(&bytes(&[99, 2])), &mut sum);
        assert_eq!((sum.commands, sum.instances), (1, 10));
        let mut sum = Draws::default();
        count(&commands(), INDEXED, Some(&bytes(&[u32::MAX, 7])), &mut sum);
        assert_eq!(sum, Draws::default());
    }

    #[test]
    fn meshes_without_an_index_buffer_have_shorter_commands() {
        let mut sum = Draws::default();
        let table = bytes(&[6, 2, 0, 0, 12, 1, 0, 2]);
        count(&table, PLAIN, None, &mut sum);
        assert_eq!((sum.commands, sum.instances, sum.triangles), (2, 3, 8));
    }
}
