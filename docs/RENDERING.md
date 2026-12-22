# Rendering

Bevy 0.20.1 on Vulkan. Light comes from our copy of Bevy Solari (`vendor/room_solari`); denoising,
upscaling, lens, volumetrics, materials and quality tiers are ours (`crates/render_rt`).

## Modes and tiers

`RtMode` says how light is computed, `QualityTier` picks a full set of `RenderSettings`.

| Tier | Aimed at | Output | Goal | Mode |
| :-- | :-- | :-- | :-- | :-- |
| Raster | no ray tracing | any | runs everywhere | `Off`: baked room light, shadow maps, occlusion and reflections from the screen |
| Baseline | RTX 2080 Ti | 1920x1080 | 60+ fps | `Hybrid`: baked room light, ray-traced shadows, reflections and near light at half resolution |
| Recommended | RTX 3090 / 3090 Ti | 2560x1440 to 3840x2160 | 60 to 120 fps | `Full`: Solari for all light |
| Extreme | RTX 4090 | 7680x2160 | 30+ fps native, 45 to 60 upscaled | `Full` with dynamic resolution |

`RtMode::Reference` is Solari's path tracer. Use it to find out what a scene should look like, then
compare the real-time modes against it.

If the graphics card lacks ray queries, everything falls back to `Raster` and says so once in the log.

`RenderSettings::for_screen(tier, size)` is the preset of a tier for a screen; `QualityTier::detect` guesses the
tier on the first start. Settings can change at any time: every mode sets up what it needs and removes it again.
`dynamic_fps` moves the internal resolution between `min_render_scale` and `render_scale` to hold a frame rate: 60
pictures a second, 90 in `Recommended` up to 2560x1440. On larger screens it may go down to half of the lines. In small
windows the modes with rays stop at 720 real lines (`RenderSettings::least_scale`), and `Full` sends two shadow rays from
every pixel instead of one (`light_samples_on`): a car is only some dozen pixels wide there, and with fewer rays the
denoiser paints coloured blocks. Who wants it faster still lowers `render_scale` itself.

GPU time to aim for, in milliseconds, in the full bedroom with 12 vehicles:

| Pass | 3090 Ti, 4K output, 0.5 scale | 4090, 7680x2160 output, 0.5 scale |
| :-- | --: | --: |
| G-buffer and depth | 1.8 | 1.6 |
| Acceleration structures | 0.4 | 0.3 |
| Lighting | 6.9 | 6.0 |
| Denoise and composite | 2.3 | 2.2 |
| Volumetrics, transparent things, particles | 0.7 | 0.6 |
| Upscale | 0.9 | 1.1 |
| Lens, bloom, grading, UI | 1.2 | 1.4 |
| **Sum** | **14.2** | **13.2** |

About one millisecond more goes by between the passes. Baseline cannot be measured on a 2080 Ti here. Treat 7 ms on the
3090 Ti at 1080p as its limit.

## Raster and hybrid mode

Both light the same G-buffer with one pass of ours, `raster/room_lighting.wesl`, instead of Bevy's.

* **Baked room light**: as soon as the room is complete, a background thread works out the light that bounces around
  in it: ambient light every 8 units and up to 8 reflection pictures. This takes some seconds, once: the result is kept
  in `GAME_CACHE_DIR` under a hash of the room. `raster::bake::BakeState` tells how far it is. `Full` and `Reference` do not
  read it, so nothing is baked while they run.
  * Only things with the component `FixedRoom` count: the room itself and its lamps. `ArenaEntity` brings it along, on a
    mesh or a lamp. Whatever differs from match to match must not have it, or the light is baked in every match.
  * The resource `RoomUnfinished` holds the bake back while furniture is still on its way.
  * While the resource `KeepQuiet` is there (during a match), the bake uses two threads instead of half of them.
* **Raster** adds shadow maps for the sun and the `shadowed_lights` most important lamps, light and shade between
  things on the screen, contact shadows, and reflections from the last picture. The renderer sets
  `shadow_maps_enabled` of every light by itself; do not touch it. The sun has its maps only while its beam from the
  window can be in the picture, and at most two of the lamps are point lights, which need six pictures each.
* **Hybrid** shoots four rays from every fourth pixel (`rt_resolution`): sun, one lamp, near light, reflection.

Sun and sky come in through `SkyPortal`s only, as in the other modes.

Glass (class 4) is a dark pane in the raster mode. In the hybrid mode one more ray goes on through the pane, so one looks
into the cars as in `Full`; rough glass (milky plastic) scatters it.

A pass that changes the G-buffer (decals) has to run before `RoomLightingSystems::Trace` in these two modes.

## One frame in `Full` mode

"Internal" is the resolution everything before the upscaler runs at: `render_scale` x output, set through
Bevy's `MainPassResolutionOverride`. Passes draw into the top left corner of full-size textures.

1. **G-buffer** (internal, jittered): Bevy's deferred prepass with depth, normals, motion vectors. Our
   materials write it from `render_rt::materials`.
2. **Acceleration structures**: one BLAS per mesh, one TLAS per frame.
3. **Lighting** (`room_solari`): direct light, bounces, reflections, world cache. Writes two separate
   textures instead of a finished picture (below).
4. **Denoise and composite** (`render_rt::denoise`): writes light x surface colour + glow into the view
   target, multiplied by `view.exposure`.
5. **Transparent pass** (Bevy): particles, glass, tracers.
6. **Volumetrics** (`render_rt::volumetrics`): sunbeams, dust, headlight shafts.
7. **Upscale** (`render_rt::upscale`): internal to output, also the anti-aliasing. After this pass
   everything runs at output resolution.
8. **Lens** (`render_rt::lens`): tilt-shift depth of field, motion blur, bloom, exposure, grading,
   tonemapping, screen effects.
9. **UI**.

### Between lighting and denoiser

`SolariLighting::split_output = true` makes the lighting pass write to the textures in the render-world
component `room_solari::realtime::SolariOutputs` on the view, and leave the view target alone:

| Texture | Format | Contents |
| :-- | :-- | :-- |
| `diffuse` | Rgba16Float | rgb: diffuse light without the surface colour (demodulated), pre-exposed. a: distance the light travelled |
| `specular` | Rgba16Float | rgb: specular light divided by the split-sum reflectance, pre-exposed. a: distance to the reflected thing |

Emission is not in there; the composite adds it from the G-buffer. "Pre-exposed" means multiplied by
`view.exposure`, so values stay near 1 and fit into half floats. With `split_output = false` the lighting
pass composites by itself, without a denoiser.

The colours the light is divided by, and has to be multiplied with again, come from one function that both
sides import: `lobe_albedos` in `room_solari::realtime::surface`. Coated surfaces (paint, varnish) put only the
smooth coat reflection into `specular` and everything below the coat into `diffuse`; `lobe_albedos` knows, the
denoiser needs no special case beyond using `specular_roughness` for its blur radius.

Distances are in world units; 60000 means the sky. 0 means the distance is unknown this frame. The colour is
valid either way and has to be averaged in, zeros included, or the picture gets too bright.

### G-buffer

Bevy's layout (`gbuffer_utils.wesl`): base colour and roughness, emissive, reflectance and metallic, normal.
Two bytes in the third channel are free and carry our **material class** (4 bits), **clearcoat strength**
(4 bits) and **thickness** (8 bits: the share of the light from behind that comes out in front, for thin
plastic, cloth and lamp shades; paint and glass keep something else there, see the table). The packing is
defined once, in `vendor/room_solari/src/realtime/surface.wesl`, which has no bindings, so any shader can
import it.

| Class | Meaning in the lighting pass |
| --: | :-- |
| 0 | Standard |
| 1 | Clearcoat over a metallic or solid base (paint). The thickness byte is the roughness of the coat |
| 2 | Glow-through: part of the light from behind comes out in front (thin plastic, lamp shade) |
| 3 | Cloth: sheen at grazing angles |
| 4 | Glass: reflects, and shows what is behind it. The thickness byte is the share that goes straight through (clear 0.95, tinted 0.6), tinted by the base colour; the rest scatters like a matt surface (dust, milky plastic). Roughness blurs both |

## Two materials per surface

The camera sees the material from `render_rt::materials` (parallax, flakes, scratches, decals). Rays see a
plain `StandardMaterial` with the same average colour, roughness and textures, through
`RaytracingMaterial3d`. `visual(mesh, &surface)` sets both. Keep them matched: a red car must have a red
reflection.

`RaytracingMesh3d` needs a mesh from `MeshData::mesh`: triangle list, 32-bit indices, exactly position,
normal, UV and tangent.

## Levels of detail

`visual_lods(meshes, radius, &surface)`. `render_rt::lod` picks the level from the size on screen and swaps
the raster mesh and the ray-tracing mesh **together**. Never use Bevy's `VisibilityRange`: rays would hit a
different mesh than the camera sees and the surface would shadow itself.

## Light in a world of centimetres

Bevy computes light as if a unit were a metre. Our unit is a centimetre, so things are 100 times larger
than Bevy thinks:

* Brightness of surfaces (nits), sunlight and sky (lux) do not depend on scale. Use real values.
* `PointLight` and `SpotLight` are in lumens and fade with distance squared: multiply real lumens by
  **10,000**.
* `range` and `radius` are in units: a bulb has radius 3, a toy headlight 0.12.

The sun through the window is about 14,000 lux on the floor at an exposure of EV100 9.6. Lit corners of the
room are around 100 to 600 lux. Under the bed it is nearly dark: 0.5 to 3 lux, plus headlights.

### What lights the room in the ray-traced modes

* **Lamps**: `PointLight` and `SpotLight`, a few hundred at once. `radius` makes shadows soft and highlights
  wide.
* **The visible bulb or lens** is a separate mesh with an emissive material around the light. The lighting finds
  it by position: the light has to be inside the mesh's bounding box, give or take 30 % and its own `radius`.
  Such a mesh is seen by rays but gives no light and blocks none. For a realistic look `nits = candela / (pi x radius^2)` with
  `candela = lumens / (4 pi)`, but a dimmer lens is fine.
* **Glowing surfaces without a lamp** light the room by themselves when they are large and bright enough
  (screens, light strips, lamp shades): nits x area above 400 units, for example 20 nits over 5 x 5. Fainter
  ones are only seen in reflections.
* **The window** is a `room_solari::prelude::SkyPortal`: a rectangle with the colours of the sky in nits, local -Z
  into the room. Put it at the **outer** face of the wall, so frame and reveal cast shadows. The sun only
  comes in through portals, whatever is behind them is seen but gives no light, and rays that slip through a
  gap elsewhere find darkness. A scene without portals gets sun and environment map from everywhere.
* **Glass** is class 4 for the camera and `specular_transmission` (the same share) on the twin. Light and
  shadow rays pass as if it was not there, sharp reflections show it as a dark pane. The view through it passes
  every pane on its way, so model panes as thin closed slabs.
* **Hidden entities and materials that blend** (`AlphaMode::Blend`, `Add`, ...; particles) do not exist for
  rays.


## Hidden things

`GameCamera` turns on Bevy's occlusion culling: what is hidden behind furniture costs no triangles. It needs no
care, except that a mesh that moves its vertices in a shader has to have bounds that contain the movement.

## Measuring

```
tools/game bench out.json --scene match --tier recommended --size 3840x2160
```

prints frame and per-pass GPU times (`GAME_GPU=4090` picks the card) and what else `RenderTelemetry` knows:
`gpu_ms` from the first to the last command of a frame, `cpu_ms` of the busier thread without waiting, draw
calls, instances and triangles that were left after culling, and memory by kind. The frame times go over the whole run;
`gpu_ms`, `cpu_ms` and the passes are those of its last moments. Benchmarks on one card wait for each other, but Blender
does not wait for them. Judge pictures at full size, and in motion: take shots at consecutive frames and compare them.

The memory number counts the blocks reserved for our textures, buffers and acceleration structures. `nvidia-smi`
says 50 to 54 MB more, the same at every resolution (1,138 against 1,088 at 1080p, 1,650 against 1,600 at 1440p in the
renderer's lab): that is the driver's own part.

Measured on December 22nd in a match in the furnished bedroom with 12 cars, 720 frames each, on an RTX 3090 Ti and 12
threads of a Ryzen 9 9950X3D:

| Tier | Output | Drawn at the end | Pictures a second | Half of all frames below | 99 % below | GPU | Memory |
| :-- | --: | --: | --: | --: | --: | --: | --: |
| Raster | 1920x1080 | 1920x1080 | 136 | 7.6 ms | 9.1 ms | 6.0 ms | 3.9 GB |
| Baseline | 1920x1080 | 1920x1080 | 162 | 6.2 ms | 6.8 ms | 5.5 ms | 3.7 GB |
| Recommended | 1920x1080 | 1500x844 | 112 | 8.8 ms | 10.5 ms | 9.1 ms | 4.1 GB |
| Recommended | 2560x1440 | 1716x964 | 88 | 11.4 ms | 12.8 ms | 11.1 ms | 4.4 GB |
| Recommended | 3840x2160 | 1920x1080 | 66 | 14.7 ms | 31.4 ms | 12.2 ms | 5.4 GB |
| Extreme | 7680x2160 | 3840x1080 | 37 | 26.4 ms | 42.4 ms | 25.6 ms | 6.9 GB |

Measured on the same day with the same command (`--scene match --frames 720`) on an RTX 4090 (Ryzen 9 9950X3D, driver 620.85.02):

| Tier | Output | Drawn at the end | Pictures a second | Half of all frames below | 99 % below | GPU | Memory |
| :-- | --: | --: | --: | --: | --: | --: | --: |
| Raster | 1920x1080 | 1920x1080 | 180 | 5.4 ms | 7.4 ms | 5.6 ms | 3.8 GB |
| Baseline | 1920x1080 | 1920x1080 | 244 | 4.1 ms | 4.6 ms | 4.1 ms | 3.5 GB |
| Recommended | 1920x1080 | 1920x1080 | 137 | 7.3 ms | 7.8 ms | 7.2 ms | 4.3 GB |
| Recommended | 2560x1440 | 2360x1328 | 96 | 10.4 ms | 10.9 ms | 10.4 ms | 4.8 GB |
| Recommended | 3840x2160 | 2760x1552 | 74 | 13.6 ms | 16.6 ms | 12.3 ms | 5.5 GB |
| Extreme | 7680x2160 | 3840x1080 | 67 | 14.6 ms | 18.9 ms | 13.2 ms | 7.0 GB |

In `Full` a picture takes the 3090 Ti 4 to 9 ms, more for a larger screen, plus 4 ms for every million pixels really drawn
(lighting 2.3, denoiser 1, G-buffer 0.6). At matched internal resolution (`Extreme`, 3840x1080 drawn for 7680x2160 output),
the RTX 4090 runs about 1.8x faster in FPS (1.94x lower GPU time) and keeps 99 % of frames under 18.9 ms. In `Recommended`,
dynamic resolution automatically spends the 4090's headroom on higher internal resolution (native 1080p, 2360x1328 at 1440p,
and 2760x1552 at 4K).

* **4K went from 58 to 66 pictures a second** when its lowest scale went from 0.55 to 0.5, which is 1080 real lines.
* **One picture in a hundred takes far longer than the others** in 4K (31 ms) and at 7680x2160 (42 ms). Nobody has looked
  into it yet.
* Raster is slower than hybrid on a card with ray tracing: 6.0 against 5.5 ms of the card's time.

## DLSS

Not wired up. The feature `dlss` stops the build with a message, because Bevy's half of it (`bevy::anti_alias::dlss`)
alone ends in a panic at the start. Our half needs NVIDIA's SDK to be compiled at all: Bevy's `force_disable_dlss`
leaves the whole module out, so it is no way around that. There is a draft that no compiler has seen yet:
[drafts/dlss.rs](drafts/dlss.rs) and [drafts/dlss.wesl](drafts/dlss.wesl), once meant for `crates/render_rt/src`. What it
has to do:

1. Insert `DlssProjectId` before `DefaultPlugins`: the Vulkan extensions are asked for while the device is made.
2. Give the camera `Dlss<DlssRayReconstructionFeature>` in `Full`, and `Dlss<DlssSuperResolutionFeature>` in the other
   modes or where the card has no Ray Reconstruction. `drive_upscalers` has to skip such cameras. With Ray Reconstruction
   `drive_denoisers` has to as well; Solari then puts its noisy light into the picture itself.
3. Bevy takes the size of the `ExtractedView` for the size of the finished picture while it prepares DLSS, but
   `camera::match_internal_size` has already put the internal size there. The full size has to come back for
   `RenderSystems::PrepareViews`.
4. Fill `ViewDlssRayReconstructionTextures` from the G-buffer: `lobe_albedos`, normal and roughness, depth, motion.
5. Set `RenderCapabilities::dlss` from `DlssSuperResolutionSupported`.
