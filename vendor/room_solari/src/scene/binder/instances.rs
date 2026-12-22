use super::{
    BlasManager, RaytracingMesh3d, RaytracingSceneBindings,
    allocator::{IndexAllocator, RetainedBindingArray},
    assets::AssetState,
};
use crate::scene::extract::RaytracingVisible;
use bevy_asset::AssetId;
use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    query::{Changed, Or, With},
    system::Query,
};
use bevy_math::{Affine3, Affine3A, Affine3Ext, Vec3A, Vec4};
use bevy_mesh::Mesh;
use bevy_pbr::{MeshMaterial3d, StandardMaterial};
use bevy_platform::collections::HashMap;
use bevy_render::{
    impl_atomic_pod,
    mesh::allocator::MeshAllocator,
    render_resource::{AtomicPod, AtomicSparseBufferVec, Buffer, BufferId, BufferUsages},
};
use bevy_transform::components::GlobalTransform;
use bevy_utils::once;
use bytemuck::{Pod, Zeroable};
use core::{hash::Hash, num::NonZeroU32};
use tracing::{info_span, warn};

pub const MAX_MESH_SLAB_COUNT: NonZeroU32 = NonZeroU32::new(500).unwrap();

#[derive(Clone, Copy, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct GpuInstanceGeometryIds {
    vertex_buffer_id: u32,
    vertex_buffer_offset: u32,
    index_buffer_id: u32,
    index_buffer_offset: u32,
    triangle_count: u32,
}

/// A world-from-local affine transform, stored transposed as three rows.
#[derive(Clone, Copy, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct GpuTransform([Vec4; 3]);

impl GpuTransform {
    /// The three rows as the flat row-major 3x4 a [`TlasInstance`] wants.
    ///
    /// [`TlasInstance`]: bevy_render::render_resource::TlasInstance
    fn rows(self) -> [f32; 12] {
        bytemuck::cast(self)
    }

    fn affine(self) -> Affine3A {
        let [x, y, z] = self.0;
        Affine3A::from_cols(
            Vec3A::new(x.x, y.x, z.x),
            Vec3A::new(x.y, y.y, z.y),
            Vec3A::new(x.z, y.z, z.z),
            Vec3A::new(x.w, y.w, z.w),
        )
    }
}

/// The device address of a slot's acceleration structure. Zero marks an inactive slot.
#[derive(Clone, Copy, Default, PartialEq, Pod, Zeroable)]
#[repr(transparent)]
pub struct GpuBlasRef(u64);

impl GpuBlasRef {
    const NONE: Self = Self(0);
}

impl_atomic_pod!(GpuInstanceGeometryIds, GpuInstanceGeometryIdsBlob);
impl_atomic_pod!(GpuTransform, GpuTransformBlob);
impl_atomic_pod!(GpuBlasRef, GpuBlasRefBlob);

fn storage_buffer<T: AtomicPod>(label: &str) -> AtomicSparseBufferVec<T> {
    AtomicSparseBufferVec::new(BufferUsages::STORAGE, label.into())
}

/// Everything tracked per raytracing instance.
#[derive(Clone, Copy)]
struct Instance {
    slot: u32,
    mesh: AssetId<Mesh>,
    material: AssetId<StandardMaterial>,
    buffers: Option<(BufferId, BufferId)>,
}

/// Stable slots, reverse dependency indices and GPU data owned by raytracing instances.
pub struct InstanceState {
    pub vertex_buffers: RetainedBindingArray<BufferId, Buffer>,
    pub index_buffers: RetainedBindingArray<BufferId, Buffer>,
    pub transforms: AtomicSparseBufferVec<GpuTransform>,
    pub geometry_ids: AtomicSparseBufferVec<GpuInstanceGeometryIds>,
    pub material_ids: AtomicSparseBufferVec<u32>,
    /// Ray mask and light bits, see `lights.rs`.
    pub flags: AtomicSparseBufferVec<u32>,
    pub blas_refs: AtomicSparseBufferVec<GpuBlasRef>,
    pub slots: IndexAllocator,
    records: EntityHashMap<Instance>,
    pub live_count: u32,
    pub pending_refresh: EntityHashSet,
    mesh_instances: HashMap<AssetId<Mesh>, EntityHashSet>,
    pub material_instances: HashMap<AssetId<StandardMaterial>, EntityHashSet>,
    /// Drawable, visible instances with a glowing material.
    glowing: EntityHashSet,
}

/// An instance that gives light.
pub struct GlowingInstance {
    pub slot: u32,
    pub mesh: AssetId<Mesh>,
    pub material: AssetId<StandardMaterial>,
    pub transform: Affine3A,
}

impl InstanceState {
    pub fn new() -> Self {
        Self {
            vertex_buffers: RetainedBindingArray::new(),
            index_buffers: RetainedBindingArray::new(),
            transforms: storage_buffer("solari_transforms"),
            geometry_ids: storage_buffer("solari_geometry_ids"),
            material_ids: storage_buffer("solari_material_ids"),
            flags: storage_buffer("solari_instance_flags"),
            blas_refs: storage_buffer("solari_blas_refs"),
            slots: IndexAllocator::new(),
            records: EntityHashMap::default(),
            live_count: 0,
            pending_refresh: EntityHashSet::default(),
            mesh_instances: HashMap::default(),
            material_instances: HashMap::default(),
            glowing: EntityHashSet::default(),
        }
    }

    /// Every instance that gives light.
    pub fn glowing(&self) -> impl Iterator<Item = GlowingInstance> + '_ {
        self.glowing.iter().filter_map(|entity| {
            let instance = self.records.get(entity)?;
            Some(GlowingInstance {
                slot: instance.slot,
                mesh: instance.mesh,
                material: instance.material,
                transform: self.transforms.get(instance.slot).affine(),
            })
        })
    }

    /// Replaces the ray mask and light bits of a slot.
    pub fn set_flags(&self, slot: u32, flags: u32) {
        self.flags.set_if_changed(slot, flags);
    }

    /// Every drawable instance's slot, ray mask, mesh and world-from-local transform.
    ///
    /// Only the `wgpu-core` TLAS build path needs this, to fill in the instance descriptors that
    /// the raw path sets up on the GPU. Slots with a null acceleration structure reference are not
    /// currently drawable, and are left out.
    pub fn drawable(&self) -> impl Iterator<Item = (u32, u8, AssetId<Mesh>, [f32; 12])> + '_ {
        self.records.values().filter_map(|instance| {
            let slot = instance.slot;
            (self.blas_refs.get(slot) != GpuBlasRef::NONE).then(|| {
                (
                    slot,
                    self.flags.get(slot) as u8,
                    instance.mesh,
                    self.transforms.get(slot).rows(),
                )
            })
        })
    }

    /// Queues every instance using `material_id` to be re-resolved.
    pub fn invalidate_material(&mut self, material_id: AssetId<StandardMaterial>) {
        if let Some(instances) = self.material_instances.get(&material_id) {
            self.pending_refresh.extend(instances.iter().copied());
        }
    }
}

pub type InstanceQueryData<'w> = (
    &'w RaytracingMesh3d,
    &'w MeshMaterial3d<StandardMaterial>,
    &'w GlobalTransform,
    &'w RaytracingVisible,
);

pub type ChangedInstanceFilter = (
    With<RaytracingMesh3d>,
    Or<(
        Changed<RaytracingMesh3d>,
        Changed<MeshMaterial3d<StandardMaterial>>,
        Changed<RaytracingVisible>,
    )>,
);

/// The scene state an instance resolves its GPU data against.
pub struct InstanceInputs<'a> {
    pub assets: &'a AssetState,
    pub blas_manager: &'a BlasManager,
    pub mesh_allocator: &'a MeshAllocator,
}

fn unlink<K: Eq + Hash>(map: &mut HashMap<K, EntityHashSet>, key: &K, entity: Entity) {
    let now_empty = map.get_mut(key).is_some_and(|instances| {
        instances.remove(&entity);
        instances.is_empty()
    });
    if now_empty {
        map.remove(key);
    }
}

fn relink<K: Copy + Eq + Hash>(
    map: &mut HashMap<K, EntityHashSet>,
    entity: Entity,
    previous: Option<K>,
    key: K,
) {
    if previous == Some(key) {
        return;
    }
    if let Some(previous) = previous {
        unlink(map, &previous, entity);
    }
    map.entry(key).or_default().insert(entity);
}

impl InstanceState {
    pub fn remove_instances(&mut self, removed: impl IntoIterator<Item = Entity>) {
        let _span = info_span!("remove_instances").entered();
        for entity in removed {
            self.remove_instance(entity);
        }
    }

    pub fn refresh_instances(
        &mut self,
        inputs: &InstanceInputs,
        instances: &Query<InstanceQueryData>,
        changed_instances: &Query<Entity, ChangedInstanceFilter>,
    ) {
        let _span = info_span!("refresh_instances").entered();

        let mut refresh = core::mem::take(&mut self.pending_refresh);
        refresh.extend(changed_instances.iter());

        let moved_meshes = inputs.mesh_allocator.meshes_displaced_by_slab_growth();
        for mesh_id in inputs
            .blas_manager
            .changed_meshes()
            .iter()
            .copied()
            .chain(moved_meshes)
        {
            if let Some(mesh_instances) = self.mesh_instances.get(&mesh_id) {
                refresh.extend(mesh_instances.iter().copied());
            }
        }

        for entity in refresh {
            match instances.get(entity) {
                Ok(data) => self.refresh_instance(inputs, entity, data),
                Err(_) => self.remove_instance(entity),
            }
        }
    }

    fn reserve_slot(&mut self, slot: u32) {
        let len = slot + 1;
        self.transforms.grow(len);
        self.flags.grow(len);
        self.blas_refs.grow(len);
    }

    fn refresh_instance(
        &mut self,
        inputs: &InstanceInputs,
        entity: Entity,
        (mesh, material, transform, visible): InstanceQueryData,
    ) {
        let mesh_id = mesh.id();
        let material_id = material.id();
        let previous = self.records.get(&entity).copied();

        relink(
            &mut self.mesh_instances,
            entity,
            previous.map(|instance| instance.mesh),
            mesh_id,
        );
        relink(
            &mut self.material_instances,
            entity,
            previous.map(|instance| instance.material),
            material_id,
        );

        let slot = match previous {
            Some(previous) => previous.slot,
            None => self.slots.allocate(),
        };
        self.reserve_slot(slot);

        // Seed only once. Later refreshes must not overwrite transforms written by extraction.
        if previous.is_none() {
            self.write_transform(slot, transform);
        }

        let mut instance = Instance {
            slot,
            mesh: mesh_id,
            material: material_id,
            buffers: previous.and_then(|instance| instance.buffers),
        };
        let resolved = self.resolve_instance(inputs, entity, visible.0, &mut instance);

        self.records.insert(entity, instance);
        if !resolved {
            self.pending_refresh.insert(entity);
        }
    }

    fn resolve_instance(
        &mut self,
        inputs: &InstanceInputs,
        entity: Entity,
        visible: bool,
        instance: &mut Instance,
    ) -> bool {
        let slot = instance.slot;
        let (Some(vertex_slice), Some(index_slice), Some(material_slot), Some(blas_address)) = (
            inputs.mesh_allocator.mesh_vertex_slice(&instance.mesh),
            inputs.mesh_allocator.mesh_index_slice(&instance.mesh),
            inputs.assets.material_slots.get(&instance.material),
            inputs.blas_manager.device_address(&instance.mesh),
        ) else {
            self.deactivate_instance(entity, instance);
            return false;
        };

        let vertex_buffer_key = vertex_slice.buffer.id();
        let index_buffer_key = index_slice.buffer.id();
        let capacity = MAX_MESH_SLAB_COUNT.get();
        if !self.vertex_buffers.has_room(&vertex_buffer_key, capacity)
            || !self.index_buffers.has_room(&index_buffer_key, capacity)
        {
            once!(warn!(
                "Solari scene needs more than {} mesh slabs. Instances past that limit will \
                 not be rendered.",
                MAX_MESH_SLAB_COUNT.get()
            ));
            self.deactivate_instance(entity, instance);
            return false;
        }

        let previous_buffers = instance.buffers.take();
        let vertex_buffer_id = self
            .vertex_buffers
            .acquire(vertex_buffer_key, capacity, || vertex_slice.buffer.clone())
            .expect("vertex slab binding array had room but handed out no slot");
        let index_buffer_id = self
            .index_buffers
            .acquire(index_buffer_key, capacity, || index_slice.buffer.clone())
            .expect("index slab binding array had room but handed out no slot");
        instance.buffers = Some((vertex_buffer_key, index_buffer_key));
        self.release_buffers(previous_buffers);

        let triangle_count = (index_slice.range.len() / 3) as u32;
        self.geometry_ids.grow_and_set(
            slot,
            GpuInstanceGeometryIds {
                vertex_buffer_id,
                vertex_buffer_offset: vertex_slice.range.start,
                index_buffer_id,
                index_buffer_offset: index_slice.range.start,
                triangle_count,
            },
        );
        self.material_ids.grow_and_set(slot, material_slot);
        self.set_blas_ref(slot, GpuBlasRef(blas_address));

        let mask = if visible {
            inputs.assets.ray_mask(&instance.material)
        } else {
            0
        };
        if mask != 0 && inputs.assets.emission(&instance.material).is_some() {
            // The light table finds out which bits it gets on top, every frame.
            self.glowing.insert(entity);
        } else {
            self.glowing.remove(&entity);
            self.flags.set_if_changed(slot, mask);
        }
        true
    }

    fn write_transform(&self, slot: u32, transform: &GlobalTransform) {
        self.transforms.set_if_changed(
            slot,
            GpuTransform(Affine3::from(transform.affine()).to_transpose()),
        );
    }

    /// Points a slot at an acceleration structure, or at nothing, keeping `live_count` in step.
    fn set_blas_ref(&mut self, slot: u32, reference: GpuBlasRef) {
        self.blas_refs.grow(slot + 1);
        let previous = self.blas_refs.get(slot);
        if previous == reference {
            return;
        }
        self.blas_refs.set(slot, reference);

        if previous == GpuBlasRef::NONE {
            self.live_count += 1;
        } else if reference == GpuBlasRef::NONE {
            self.live_count -= 1;
        }
    }

    fn deactivate_instance(&mut self, entity: Entity, instance: &mut Instance) {
        self.set_blas_ref(instance.slot, GpuBlasRef::NONE);
        self.glowing.remove(&entity);
        self.release_buffers(instance.buffers.take());
    }

    fn release_buffers(&mut self, buffers: Option<(BufferId, BufferId)>) {
        if let Some((vertex_key, index_key)) = buffers {
            self.vertex_buffers.release(&vertex_key);
            self.index_buffers.release(&index_key);
        }
    }

    fn remove_instance(&mut self, entity: Entity) {
        let Some(mut instance) = self.records.remove(&entity) else {
            return;
        };

        self.deactivate_instance(entity, &mut instance);
        self.slots.release(instance.slot);
        self.pending_refresh.remove(&entity);
        unlink(&mut self.mesh_instances, &instance.mesh, entity);
        unlink(&mut self.material_instances, &instance.material, entity);
    }
}

impl RaytracingSceneBindings {
    /// Parallel hot path: one entity lookup, then an allocation-free sparse write.
    pub fn move_instance(&self, entity: Entity, transform: &GlobalTransform) {
        if let Some(instance) = self.instances.records.get(&entity) {
            self.instances.write_transform(instance.slot, transform);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::GpuTransform;
    use bevy_math::{Affine3, Affine3Ext, Quat, Vec3};

    #[test]
    fn transforms_survive_the_trip_to_rows_and_back() {
        let affine = Affine3::from_scale_rotation_translation(
            Vec3::new(1.0, -2.0, 3.0),
            Quat::from_rotation_y(0.7),
            Vec3::new(4.0, 5.0, 6.0),
        );
        let back = GpuTransform(affine.to_transpose()).affine();
        let point = Vec3::new(0.3, -0.2, 0.9);
        assert!(
            back.transform_point3(point)
                .distance(affine.transform_point3(point))
                < 1e-5
        );
    }
}
