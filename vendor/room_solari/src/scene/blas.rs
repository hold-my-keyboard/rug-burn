use super::binder::MeshShape;
use alloc::collections::VecDeque;
use bevy_asset::AssetId;
use bevy_ecs::{
    resource::Resource,
    system::{Res, ResMut},
};
use bevy_math::Vec3;
use bevy_mesh::{Indices, Mesh};
use bevy_platform::collections::HashMap;
use bevy_render::{
    diagnostic::{DiagnosticsRecorder, RecordDiagnostics},
    mesh::{
        RenderMesh,
        allocator::{MeshAllocator, MeshBufferSlice},
    },
    render_asset::ExtractedAssets,
    render_resource::*,
    renderer::{RenderDevice, RenderQueue},
};

/// After compacting this many vertices worth of meshes per frame, no further BLAS will be compacted.
/// Lower this number to distribute the work across more frames.
const MAX_COMPACTION_VERTICES_PER_FRAME: u32 = 400_000;

/// Meshes are built until this many triangles are reached, the rest waits for the next frame. About
/// two milliseconds of a fast graphics card.
const TRIANGLES_PER_FRAME: u32 = 250_000;
/// A long queue, after loading a level, is worked off within this many frames whatever it costs.
const FRAMES_TO_CATCH_UP: u32 = 30;

/// Finding out how large a mesh is looks at no more triangles than this.
const SHAPE_TRIANGLES: usize = 20_000;

/// Under the `wgpu_hal` build path, we need to manage BLAS lifetimes ourselves.
/// Since solari keeps both current and previous frame TLAS's around, only after
/// two TLAS builds since we marked it for deletion is it safe to delete a BLAS.
const TLAS_BUILDS_BEFORE_DELETION_ALLOWED: usize = 2;

#[derive(Resource, Default)]
pub struct BlasManager {
    blas: HashMap<AssetId<Mesh>, Blas>,
    /// Size of every mesh rays can hit, also of those that are still waiting to be built.
    shapes: HashMap<AssetId<Mesh>, MeshShape>,
    waiting: VecDeque<AssetId<Mesh>>,
    compaction_queue: VecDeque<(AssetId<Mesh>, u32, bool)>,
    changed: Vec<AssetId<Mesh>>,
    /// BLAS that are pending deletion, one batch per TLAS build. The back batch collects
    /// retirements since the last build, and every batch ahead of it has one more build to wait
    /// out.
    pending_deletions: VecDeque<Vec<Blas>>,
}

impl BlasManager {
    pub fn get(&self, mesh: &AssetId<Mesh>) -> Option<&Blas> {
        self.blas.get(mesh)
    }

    /// Size and surface of a mesh.
    pub fn shape(&self, mesh: &AssetId<Mesh>) -> Option<MeshShape> {
        self.shapes.get(mesh).copied()
    }

    pub fn device_address(&self, mesh: &AssetId<Mesh>) -> Option<u64> {
        self.blas.get(mesh)?.handle()
    }

    pub fn changed_meshes(&self) -> &[AssetId<Mesh>] {
        &self.changed
    }

    pub fn note_tlas_build(&mut self) {
        if !self.pending_deletions.is_empty() {
            self.pending_deletions.push_back(Vec::new());
        }
    }

    fn insert(&mut self, mesh: AssetId<Mesh>, blas: Blas) {
        if let Some(old) = self.blas.insert(mesh, blas) {
            self.retire(old);
        }

        self.changed.push(mesh);
    }

    fn remove(&mut self, mesh: AssetId<Mesh>) {
        self.changed.push(mesh);
        self.shapes.remove(&mesh);

        if let Some(removed) = self.blas.remove(&mesh) {
            self.retire(removed);
        }
    }

    /// Takes the meshes to build this frame out of the queue.
    fn next_builds(&mut self) -> Vec<AssetId<Mesh>> {
        let shapes = &self.shapes;
        let triangles = |mesh: &AssetId<Mesh>| shapes.get(mesh).map_or(0, |s| s.triangle_count);
        let waiting: u32 = self.waiting.iter().map(triangles).sum();
        let budget = TRIANGLES_PER_FRAME.max(waiting / FRAMES_TO_CATCH_UP);
        let mut taken = Vec::new();
        let mut sum = 0;
        while sum < budget {
            let Some(mesh) = self.waiting.pop_front() else {
                break;
            };
            // Meshes that were removed or replaced in the meantime have no shape or a BLAS already.
            if self.shapes.contains_key(&mesh) && !self.blas.contains_key(&mesh) {
                sum += triangles(&mesh);
                taken.push(mesh);
            }
        }
        taken
    }

    fn retire(&mut self, blas: Blas) {
        match self.pending_deletions.back_mut() {
            Some(batch) => batch.push(blas),
            None => self.pending_deletions.push_back(vec![blas]),
        }
    }
}

pub fn prepare_raytracing_blas(
    mut blas_manager: ResMut<BlasManager>,
    extracted_meshes: Res<ExtractedAssets<RenderMesh>>,
    mesh_allocator: Res<MeshAllocator>,
    render_device: Res<RenderDevice>,
    render_queue: Res<RenderQueue>,
    mut diagnostics: Option<ResMut<DiagnosticsRecorder>>,
) {
    blas_manager.changed.clear();

    // Delete BLAS for deleted or modified meshes
    for asset_id in extracted_meshes
        .removed
        .iter()
        .chain(extracted_meshes.modified.iter())
    {
        blas_manager.remove(*asset_id);
    }

    for (asset_id, mesh) in &extracted_meshes.extracted {
        if is_mesh_raytracing_compatible(mesh)
            && let Some(shape) = mesh_shape(mesh)
        {
            blas_manager.shapes.insert(*asset_id, shape);
            blas_manager.waiting.push_back(*asset_id);
        }
    }

    let builds = blas_manager.next_builds();
    if builds.is_empty() {
        return;
    }

    // Create new BLAS for added or changed meshes
    let mut blas_resources = Vec::with_capacity(builds.len());
    for asset_id in builds {
        let (Some(vertex_slice), Some(index_slice)) = (
            mesh_allocator.mesh_vertex_slice(&asset_id),
            mesh_allocator.mesh_index_slice(&asset_id),
        ) else {
            continue;
        };
        let (blas, blas_size) =
            allocate_blas(&vertex_slice, &index_slice, &asset_id, &render_device);

        blas_manager.insert(asset_id, blas);
        blas_manager
            .compaction_queue
            .push_back((asset_id, blas_size.vertex_count, false));
        blas_resources.push((asset_id, vertex_slice, index_slice, blas_size));
    }

    // Build geometry into each BLAS
    let build_entries = blas_resources
        .iter()
        .map(|(asset_id, vertex_slice, index_slice, blas_size)| {
            let geometry = BlasTriangleGeometry {
                size: blas_size,
                vertex_buffer: vertex_slice.buffer,
                first_vertex: vertex_slice.range.start,
                vertex_stride: 48,
                index_buffer: Some(index_slice.buffer),
                first_index: Some(index_slice.range.start),
                transform_buffer: None,
                transform_buffer_offset: None,
            };
            BlasBuildEntry {
                blas: &blas_manager.blas[asset_id],
                geometry: BlasGeometries::TriangleGeometries(vec![geometry]),
            }
        })
        .collect::<Vec<_>>();

    let mut command_encoder = render_device.create_command_encoder(&CommandEncoderDescriptor {
        label: Some("blas_build_command_encoder"),
    });
    let time_span = diagnostics
        .as_mut()
        .map(|diagnostics| diagnostics.time_span(&mut command_encoder, "blas_build"));
    command_encoder.build_acceleration_structures(&build_entries, &[]);
    if let Some(time_span) = time_span {
        time_span.end(&mut command_encoder);
    }
    render_queue.submit([command_encoder.finish()]);
}

pub fn compact_raytracing_blas(
    mut blas_manager: ResMut<BlasManager>,
    render_queue: Res<RenderQueue>,
) {
    let queue_size = blas_manager.compaction_queue.len();
    let mut meshes_processed = 0;
    let mut vertices_compacted = 0;

    while !blas_manager.compaction_queue.is_empty()
        && vertices_compacted < MAX_COMPACTION_VERTICES_PER_FRAME
        && meshes_processed < queue_size
    {
        meshes_processed += 1;

        let (mesh, vertex_count, compaction_started) =
            blas_manager.compaction_queue.pop_front().unwrap();

        let Some(blas) = blas_manager.get(&mesh) else {
            continue;
        };

        if !compaction_started {
            blas.prepare_compaction_async(|_| {});
        }

        if blas.ready_for_compaction() {
            let compacted_blas = render_queue.compact_blas(blas);
            blas_manager.insert(mesh, compacted_blas);

            vertices_compacted += vertex_count;
            continue;
        }

        // BLAS not ready for compaction, put back in queue
        blas_manager
            .compaction_queue
            .push_back((mesh, vertex_count, true));
    }
}

pub fn delete_raytracing_blas(
    mut blas_manager: ResMut<BlasManager>,
    render_queue: Res<RenderQueue>,
) {
    if blas_manager.pending_deletions.len() <= TLAS_BUILDS_BEFORE_DELETION_ALLOWED {
        return;
    }

    if let Some(deletable) = blas_manager
        .pending_deletions
        .pop_front()
        .filter(|b| !b.is_empty())
    {
        render_queue.on_submitted_work_done(move || drop(deletable));
    }
}

fn allocate_blas(
    vertex_slice: &MeshBufferSlice,
    index_slice: &MeshBufferSlice,
    asset_id: &AssetId<Mesh>,
    render_device: &RenderDevice,
) -> (Blas, BlasTriangleGeometrySizeDescriptor) {
    let blas_size = BlasTriangleGeometrySizeDescriptor {
        vertex_format: Mesh::ATTRIBUTE_POSITION.format,
        vertex_count: vertex_slice.range.len() as u32,
        index_format: Some(IndexFormat::Uint32),
        index_count: Some(index_slice.range.len() as u32),
        flags: AccelerationStructureGeometryFlags::OPAQUE,
    };

    // TODO: If we ever introduce BLAS refits, we need to be aware of the TLAS double-buffer
    // to avoid invalidating the previous frame TLAS
    let blas = render_device.wgpu_device().create_blas(
        &CreateBlasDescriptor {
            label: Some(&asset_id.to_string()),
            flags: AccelerationStructureFlags::PREFER_FAST_TRACE
                | AccelerationStructureFlags::ALLOW_COMPACTION,
            update_mode: AccelerationStructureUpdateMode::Build,
        },
        BlasGeometrySizeDescriptors::Triangles {
            descriptors: vec![blas_size.clone()],
        },
    );

    (blas, blas_size)
}

/// Bounding box, surface area and triangle count. `None` for a mesh without triangles.
fn mesh_shape(mesh: &Mesh) -> Option<MeshShape> {
    let positions = mesh.attribute(Mesh::ATTRIBUTE_POSITION)?.as_float3()?;
    let Some(Indices::U32(indices)) = mesh.indices() else {
        return None;
    };
    let triangle_count = indices.len() / 3;
    if triangle_count == 0 {
        return None;
    }

    let (mut min, mut max) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for position in positions {
        min = min.min(Vec3::from(*position));
        max = max.max(Vec3::from(*position));
    }

    let step = triangle_count.div_ceil(SHAPE_TRIANGLES);
    let corner = |index: u32| positions.get(index as usize).map(|p| Vec3::from(*p));
    let (triangles, _) = indices.as_chunks::<3>();
    let area: f32 = triangles
        .iter()
        .step_by(step)
        .filter_map(|&[a, b, c]| {
            let a = corner(a)?;
            Some((corner(b)? - a).cross(corner(c)? - a).length() / 2.0)
        })
        .sum();

    Some(MeshShape {
        center: (min + max) / 2.0,
        half_size: (max - min) / 2.0,
        area: area * step as f32,
        triangle_count: triangle_count as u32,
    })
}

fn is_mesh_raytracing_compatible(mesh: &Mesh) -> bool {
    let triangle_list = mesh.primitive_topology() == PrimitiveTopology::TriangleList;
    let vertex_attributes = mesh
        .attributes()
        .map(|(attribute, _)| (attribute.id, attribute.format))
        .eq([
            (Mesh::ATTRIBUTE_POSITION.id, Mesh::ATTRIBUTE_POSITION.format),
            (Mesh::ATTRIBUTE_NORMAL.id, Mesh::ATTRIBUTE_NORMAL.format),
            (Mesh::ATTRIBUTE_UV_0.id, Mesh::ATTRIBUTE_UV_0.format),
            (Mesh::ATTRIBUTE_TANGENT.id, Mesh::ATTRIBUTE_TANGENT.format),
        ]);
    let indexed_32 = matches!(mesh.indices(), Some(Indices::U32(..)));
    mesh.enable_raytracing && triangle_list && vertex_attributes && indexed_32
}

#[cfg(test)]
mod tests {
    use super::mesh_shape;
    use bevy_asset::RenderAssetUsages;
    use bevy_math::Vec3;
    use bevy_mesh::{Indices, Mesh, PrimitiveTopology};

    #[test]
    fn a_rectangle_has_its_size_and_area() {
        let corners = vec![
            [1.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [3.0, 4.0, 0.0],
            [1.0, 4.0, 0.0],
        ];
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, corners)
            .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]));
        let shape = mesh_shape(&mesh).unwrap();
        assert_eq!(shape.center, Vec3::new(2.0, 2.0, 0.0));
        assert_eq!(shape.half_size, Vec3::new(1.0, 2.0, 0.0));
        assert_eq!(shape.triangle_count, 2);
        assert_eq!(shape.area, 8.0);
    }

    #[test]
    fn a_mesh_without_triangles_has_no_shape() {
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all());
        assert!(mesh_shape(&mesh).is_none());
    }
}
