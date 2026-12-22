# Room Solari

This is `bevy_solari` 0.20.1 from the Bevy project (MIT OR Apache-2.0, licence files alongside),
renamed so the game can extend it without rebuilding Bevy. Changes made here are listed below, newest
last, so they can be compared with or offered to upstream.

## Changes

* `RaytracingMaterial3d`: the material rays see, when the raster material is not a `StandardMaterial`.
  `RaytracingMesh3d` no longer requires `MeshMaterial3d<StandardMaterial>`.
* `SolariLighting::split_output`: the lighting pass writes diffuse and specular light without the surface
  colour, with distances, to the textures in `SolariOutputs` instead of compositing (`realtime/outputs.*`).
  `split_preview` draws them without a denoiser (`realtime/preview.*`).
* `realtime/surface.wesl`: meaning of a G-buffer pixel including our material class, clear coat and thickness,
  and `lobe_albedos`, the colours the light is divided by. No bindings, for import by any shader.
* The world cache and all buffers survive a change of the internal resolution.
* Lights are one list (`scene/binder/lights.rs`): `PointLight`, `SpotLight`, glowing meshes and windows
  (`SkyPortal`, new). A lamp takes the glowing mesh around it for its lens, which is visible but casts no
  shadow; a glowing mesh behind a window is its backdrop; faint glow is seen by rays but nobody aims at it.
* `scene/brdf.wesl` and `scene/lights.wesl` replace `sampling.wesl`: clear coat, cloth and glow-through, light in
  two parts, area lights that widen highlights. The real-time pass and the path tracer share them.
* ReSTIR, light tiles and DLSS ray reconstruction are gone. `realtime/light_grid.wesl` picks the lights that
  matter for each cell of space instead, `realtime/lighting.wesl` does the rest in one pass with blue noise.
* World cache: the cell size is part of a cell's identity (upstream mixes up places at 1x and 2x the distance,
  which shows sun patches twice), cells sample the light all over their area instead of at one point, normals are
  rounded to 26 directions, new cells count as unknown instead of black, short rays look for themselves.
* The coat has a roughness of its own, `clearcoat_perceptual_roughness` or the third extra byte of the G-buffer.
* Materials honour `uv_transform`, `clearcoat` and `diffuse_transmission` (as thickness); texture detail follows
  the width of the ray cone.
* Hidden entities and materials with a blending `AlphaMode` are invisible to rays.
* Glass (`specular_transmission`): one ray for the reflection and one straight through the pane, both in the
  specular output. Only sharp reflections show panes, all other rays pass (`trace_masked_ray`). The glass in front
  of a lamp still counts as its lens.
* BLAS builds are spread over frames (`scene/blas.rs`). One TLAS instead of two.
* `Pathtracer` starts over when the camera moves, judged by value, not by change detection.
* Pictures of up to 1.1 million pixels on the screen take at least two light samples and two rays for bounced light
  per pixel (`rays_per_pixel` in `realtime/prepare.rs`, `bounce_samples` in the shader).
* A lamp without a cone throws at most 12,000 lux at the place of the camera (`not_blinding` in
  `scene/binder/lights.rs`): a blast in front of the lens lights the scene, but does not wipe it out.
* The place a clear mirror shows is lit by two shadow rays instead of one.
* The alpha of a base colour texture is the share of the tint: `resolve_material` tints only that much of it.
* A pixel whose G-buffer is all zero belongs to a forward-only material and is left alone.
* World cache: a new cell takes 8 rays at once and counts them as 4 samples (`FIRST_RAYS`, `FIRST_SAMPLES`), and cells
  live for 24 frames without being asked instead of 10.
