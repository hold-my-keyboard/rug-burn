# rt-tiers: modes, presets, levels of detail, telemetry

Files: `crates/render_rt/src/{raster,hybrid,lod,settings.rs,telemetry}`. Newest decisions first inside each section.

## Raster and hybrid mode

Both draw Bevy's deferred G-buffer and light it with **one own pass** (`raster/room_lighting.wesl`) instead of
Bevy's: Bevy knows nothing of our surface classes (lacquer, glow-through, cloth) and would light every corner
of the room the same. Solari and the path tracer do not go through this code at all.

* **Room light** (`raster/bake/`): bounced light, worked out once on the processor, and only if the mode that runs reads it
  (`RtMode::uses_room_lighting`). `gather::watch` waits until the resource `RoomUnfinished` is gone and everything has been
  in place for a moment, copies the coarsest level of every mesh plus sun, lamps and `SkyPortal`s, and a background thread
  traces rays into a grid of ambient cubes (every 8 units) and up to 8 reflection pictures. Result goes to
  `asset_gen::cache` under a hash of everything it depends on; the second start loads it. `BakeState` tells how far
  it is. Every grid point also knows how far it sees along the axes and whether it is inside something, so light
  does not leak through shelves and the bed. New furniture (> 3 % of the surface area) bakes again.
* **What counts for the bake** is what carries `FixedRoom` itself (`ArenaEntity` requires it), children do not inherit it.
  Loose toys, pickups and cars differ from match to match: with them in it, no match ever found its light in the cache
  (473,240 to 474,150 triangles in six starts). A scene without a single `FixedRoom`, like the lab, counts all that rests.
  The order in which things were built does not matter for the hash.
* **Rays of the bake**: the strongest lamp at a point always gets its shadow ray, all the others together one more, picked by
  how much light they bring (`lamps_by_chance`). The reflection pictures ask every lamp, because noise would show there.
* **Threads of the bake**: half of the machine, two while the resource `KeepQuiet` is there. The client keeps it there during
  a match. That limit is for whoever switches from `Full` to another mode in the middle of one.
* **Windows are `SkyPortal`s**, the same as in the ray-traced modes: sun and sky come in through them only,
  what stands behind them is a picture and gives no light. A scene without portals gets sun from everywhere.
* **Raster**: sun through Bevy's cascades with an own penumbra search, own soft lamp shadows
  (`lamp_shadow.wesl`), shadow maps only for the `shadowed_lights` most important lamps (`shadows.rs` owns
  `shadow_maps_enabled` of every light), near light and occlusion from the screen (`near_light.wesl`),
  reflections from last frame's picture, then from the baked pictures. What is brighter than white in that picture (sparks,
  the shield) is averaged with its surroundings first, or it comes back as white dashes on the paint.
* **What shadow maps cost**: each is a picture of the room, for both processors. A point light needs six, so only two of them
  get maps (`MOST_ALL_AROUND`). The sun has its maps only while the beam from a window can be in the picture
  (`sunlight_in_view`: the window's rectangle pushed along the sunlight, against the sides of the picture, 1.5 s of delay).
  Three cascades, not two: with two the second has 0.8 units per texel, and the stripes that the blinds throw are gone.
* **Hybrid** (`hybrid/trace.wesl`): from one of every four pixels one ray to the sun, one to one lamp (picked by
  how much light it brings), one short ray for light and shade near by, one reflection. No shadow maps.
* **Glass** is class 4. `shading.wesl` splits it into what dust scatters and what goes through (`Shaded.passes`). Hybrid
  sends one more ray through, scattered by the roughness of the pane as in `room_solari` (`look_through_pane`), and puts both
  pictures of the pane, already weighted, into the reflection signal. Raster shows a tenth of its colour instead
  (`DARK_PANE`, the value `room_solari` uses for panes in reflections).
* **`trace.wesl` has its own `first_hit`** instead of Solari's `trace_ray`, so a change of that one's parameters does
  not break the hybrid mode unnoticed (shaders are only compiled when the mode runs).
* **`shadows.rs` runs in `PostUpdate` before Bevy's light systems.** Later is too late: Bevy panics on a sun that has
  shadows but no cascades in that frame, which was a crash when somebody switched from rays to `Off` in the menu.
* **`raster/half.rs`** takes the noise out of both (time, two blur steps, back to full size). It is not the
  `denoise` stage of the Full mode, which takes one light texture that already has everything in it.

## Telemetry

* `gpu_ms`: from the first to the last command of a frame, by two timestamps of our own around everything Bevy
  records. The sum of the passes is a little less (barriers, copies).
* `passes`: Bevy's spans, only the outermost ones, only passes that ran in the last half second.
* `draw_calls`, `triangles`, `instances`: read back from the indirect draw commands every 8th frame, after culling
  on the graphics card; `tested_instances` is how many were candidates (all views together).
* `memory`: blocks the driver really reserved for us, by kind.
* `cpu_ms`: busy time of the slower of game and render thread, without waiting for the screen.

## Occlusion culling

`GameCamera` requires `OcclusionCulling` (Bevy's two passes work with the deferred prepass in 0.20.1). Bevy builds its depth
pyramid from the whole depth texture, but at a render scale below 1 we draw only its corner; `culling.rs` copies the
corner to full size first and lets Bevy's own pipelines do the rest.

**No gain is proven.** In the lab the frustum test leaves 20 to 37 of 212 to 380 instances, and occlusion culling took none
to two more away, no more than the scene itself differs from run to run. The pictures differ by noise only (36 to 62 dB).
The runs with and without it were on different cards, so their frame times say nothing. Its own two passes
(`mip_generation::early_downsample_depth`, `late_mesh_preprocessing`) cost 0.05 ms at 1080p on the 3090 Ti, in single runs
up to 0.7 ms. Below a render scale of 1 there is the copy in `culling.rs` on top, which nobody has timed.
To settle it, compare `instances` and `gpu_ms` of `tools/game bench` in the furnished room, on one card, with and without
`OcclusionCulling` on the camera. With it, the last frames of the measured matches drew 327 of 371 tested meshes in hybrid
and 255 of 275 in full ray tracing at 1080p, 537 of 916 at 1440p and 1707 of 3035 at 4K. Every run ended in another place of
the room, and frustum and occlusion are not told apart in these numbers, so this proves nothing yet either.

## Levels of detail

* `asset_gen::simplify::levels(&MeshData, count) -> Vec<MeshData>`: level 0 is the input, level `i`
  keeps `keep(i)` of the triangles (100 / 40 / 15 / 5 %) but never moves a surface further than
  `max_error(i)` (0 / 0.4 / 1.2 / 3 % of the longest side). meshoptimizer, no position update, so every
  kept vertex is an original vertex: the bounding box and the corners are exact at every level, nothing
  folds over. Normals and UVs take part in the error (seams and hard edges stay: vertices that share a
  position but not an index are never merged). Level 2 may drop tiny disconnected parts, level 3 may cross
  UV seams. Open borders stay where they are up to level 2, because a thing of several surfaces is several meshes that
  meet there. Results are cached on disk (`asset_gen::cache`) under a hash of the mesh.
* `asset_gen::simplify::complete_model(&mut ModelData, count)` fills the levels a Blender model lacks.
* `render_rt::lod`: `lod_meshes(&mut Assets<Mesh>, &MeshData, kind, count)` builds the handles for
  `visual_lods`; the `select` system picks the level for every `Lods` entity so that the surface error
  on screen stays under 1 px / `lod_bias`, with 20 % hysteresis, and swaps `Mesh3d` and
  `RaytracingMesh3d` in the same system run. `LodStats` counts entities per level.
* Solari builds a BLAS for every raytracing-compatible mesh asset as soon as it exists, so all levels
  are resident. Swapping costs nothing, but VRAM holds ~1.6x the LOD0 triangles.
