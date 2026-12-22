//! How much graphics memory the renderer holds, and what for.
//!
//! `wgpu` takes blocks of memory from the driver and hands out parts of them. Its report is exact.
//! What the driver keeps for itself (shader code, command buffers, the images of the window) is
//! not in it.

use super::RenderTelemetry;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::renderer::RenderDevice;
use bevy::tasks::{AsyncComputeTaskPool, Task, block_on, poll_once};
use std::time::Duration;

/// The report lists every single allocation, so it is only drawn up now and then.
const EVERY: Duration = Duration::from_secs(2);
const MB: f32 = 1.0 / (1024.0 * 1024.0);

/// Graphics memory in megabytes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MemoryUse {
    /// Pictures: surfaces, render targets, lookup tables.
    pub textures: f32,
    /// Meshes, uniforms, lists for the shaders.
    pub buffers: f32,
    /// What rays are traced against.
    pub acceleration: f32,
    /// Taken from the driver, but empty at the moment.
    pub spare: f32,
}

impl MemoryUse {
    /// Everything taken from the driver.
    pub fn total(&self) -> f32 {
        self.textures + self.buffers + self.acceleration + self.spare
    }

    fn from_report(parts: impl Iterator<Item = (Kind, u64)>, reserved: u64) -> Self {
        let mut memory = Self::default();
        for (kind, bytes) in parts {
            let mb = bytes as f32 * MB;
            match kind {
                Kind::Texture => memory.textures += mb,
                Kind::Buffer => memory.buffers += mb,
                Kind::Acceleration => memory.acceleration += mb,
            }
        }
        memory.spare = (reserved as f32 * MB - memory.total()).max(0.0);
        memory
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Texture,
    Buffer,
    Acceleration,
}

/// What an allocation is, from the name its owner gave it.
fn kind(name: &str) -> Kind {
    let name = name.to_ascii_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| name.contains(word));
    // Bevy names what it builds for a mesh after the mesh and says that it was made compact.
    if has(&["blas", "tlas", "acceleration", "(compacted)"]) {
        Kind::Acceleration
    } else if has(&["buffer", "slab", "staging", "uniform", "cache", "grid"]) {
        Kind::Buffer
    } else {
        Kind::Texture
    }
}

/// The report that is being drawn up.
#[derive(Resource, Default)]
struct Report {
    task: Option<Task<Option<MemoryUse>>>,
    last: Option<Instant>,
}

fn weigh(
    device: Option<Res<RenderDevice>>,
    mut report: ResMut<Report>,
    mut telemetry: ResMut<RenderTelemetry>,
) {
    if let Some(task) = &mut report.task {
        let Some(memory) = block_on(poll_once(task)) else {
            return;
        };
        report.task = None;
        if let Some(memory) = memory {
            telemetry.memory = memory;
            telemetry.vram_mb = memory.total();
        }
    }
    let Some(device) = device else { return };
    if report.last.is_some_and(|last| last.elapsed() < EVERY) {
        return;
    }
    report.last = Some(Instant::now());
    let device = device.wgpu_device().clone();
    report.task = Some(AsyncComputeTaskPool::get().spawn(async move {
        let report = device.generate_allocator_report()?;
        let parts = report.allocations.iter().map(|a| (kind(&a.name), a.size));
        Some(MemoryUse::from_report(parts, report.total_reserved_bytes))
    }));
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Report>().add_systems(Last, weigh);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_add_up_to_what_was_reserved() {
        let mb = |n: u64| n * 1024 * 1024;
        let parts = [
            (kind("Unlabeled texture"), mb(100)),
            (kind("view_depth_texture"), mb(20)),
            (kind("slab 3 (vertex buffer)"), mb(40)),
            (kind("scene blas"), mb(10)),
            (
                kind("AssetId<bevy_mesh::mesh::Mesh>{ index: 7} (compacted)"),
                mb(20),
            ),
        ];
        let memory = MemoryUse::from_report(parts.into_iter(), mb(256));
        assert_eq!(memory.textures, 120.0);
        assert_eq!(memory.buffers, 40.0);
        assert_eq!(memory.acceleration, 30.0);
        assert_eq!(memory.spare, 66.0);
        assert_eq!(memory.total(), 256.0);
    }
}
