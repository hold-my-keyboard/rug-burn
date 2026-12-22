//! A small wrapper around compute pipelines: one shader entry point with the layout of the bind
//! group that belongs to it alone. The lens and the volumetric light are chains of such kernels.

use bevy::asset::Handle;
use bevy::math::{UVec2, UVec3};
use bevy::render::render_resource::{
    BindGroup, BindGroupEntry, BindGroupLayoutDescriptor, BindGroupLayoutEntry,
    CachedComputePipelineId, ComputePass, ComputePipeline, ComputePipelineDescriptor,
    PipelineCache,
};
use bevy::render::renderer::RenderDevice;
use bevy::shader::{Shader, ShaderDefVal};
use bevy::utils::default;

/// A compute shader entry point.
pub(crate) struct Kernel {
    label: &'static str,
    pipeline: CachedComputePipelineId,
    layout: BindGroupLayoutDescriptor,
    /// Index of the kernel's own bind group: it comes after the shared ones.
    group: u32,
    /// Edge length of a workgroup in pixels.
    workgroup: u32,
}

/// What a [`Kernel`] is made of.
pub(crate) struct KernelSource<'a> {
    pub label: &'static str,
    pub shader: Handle<Shader>,
    pub entry: &'static str,
    /// Layouts of the bind groups that several kernels share, groups 0 and up.
    pub shared: &'a [BindGroupLayoutDescriptor],
    /// The kernel's own bindings, in the group after the shared ones.
    pub own: &'a [BindGroupLayoutEntry],
    pub defs: Vec<ShaderDefVal>,
    pub workgroup: u32,
}

impl Kernel {
    pub fn new(cache: &PipelineCache, source: KernelSource) -> Self {
        let layout = BindGroupLayoutDescriptor::new(source.label, source.own);
        let mut layouts = source.shared.to_vec();
        layouts.push(layout.clone());
        let pipeline = cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(source.label.into()),
            layout: layouts,
            shader: source.shader,
            shader_defs: source.defs,
            entry_point: Some(source.entry.into()),
            zero_initialize_workgroup_memory: true,
            ..default()
        });
        Self {
            label: source.label,
            pipeline,
            layout,
            group: source.shared.len() as u32,
            workgroup: source.workgroup,
        }
    }

    /// The compiled pipeline, `None` while it is still being built (or if it failed).
    pub fn compiled<'a>(&self, cache: &'a PipelineCache) -> Option<&'a ComputePipeline> {
        cache.get_compute_pipeline(self.pipeline)
    }

    /// Bind group for the kernel's own bindings.
    pub fn bind(
        &self,
        device: &RenderDevice,
        cache: &PipelineCache,
        entries: &[BindGroupEntry],
    ) -> BindGroup {
        device.create_bind_group(
            self.label,
            &cache.get_bind_group_layout(&self.layout),
            entries,
        )
    }

    /// Runs the kernel once for every pixel of `size`. Does nothing until it is compiled.
    pub fn run(&self, pass: &mut ComputePass, cache: &PipelineCache, own: &BindGroup, size: UVec2) {
        self.run_at(pass, cache, own, &[], size);
    }

    /// The same for a bind group with dynamic offsets.
    pub fn run_at(
        &self,
        pass: &mut ComputePass,
        cache: &PipelineCache,
        own: &BindGroup,
        offsets: &[u32],
        size: UVec2,
    ) {
        self.dispatch(pass, cache, own, offsets, size.extend(1));
    }

    /// Runs the kernel once for every texel of a cube.
    pub fn run_cube(
        &self,
        pass: &mut ComputePass,
        cache: &PipelineCache,
        own: &BindGroup,
        edge: u32,
    ) {
        let size = UVec2::splat(edge).extend(edge.div_ceil(self.workgroup));
        self.dispatch(pass, cache, own, &[], size);
    }

    /// `size` is pixels to the right and down, but workgroups in depth.
    fn dispatch(
        &self,
        pass: &mut ComputePass,
        cache: &PipelineCache,
        own: &BindGroup,
        offsets: &[u32],
        size: UVec3,
    ) {
        let Some(pipeline) = self.compiled(cache) else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(self.group, own, offsets);
        let groups = size
            .truncate()
            .max(UVec2::ONE)
            .map(|n| n.div_ceil(self.workgroup));
        pass.dispatch_workgroups(groups.x, groups.y, size.z);
    }
}
