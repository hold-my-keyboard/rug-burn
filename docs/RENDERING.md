# Rendering

Bevy 0.20.1 on Vulkan. Light comes from our copy of Bevy Solari (`vendor/room_solari`); denoising,
upscaling, lens, volumetrics, materials and quality tiers are ours (`crates/render_rt`).

## Modes and tiers

`RtMode` says how light is computed, `QualityTier` picks a full set of `RenderSettings`.

| Tier | Aimed at | Textures, models, particles | Mode, if the card can do it in time |
| :-- | :-- | :-- | :-- |
| Raster | no ray tracing | least | `Off`: baked room light, shadow maps, occlusion and reflections from the screen |
| Baseline | RTX 2080 Ti | few | `Hybrid`: baked room light, ray-traced shadows, reflections and near light at half resolution |
| Recommended | RTX 3090 / 3090 Ti | many | `Full`: Solari for all light |
| Extreme | RTX 4090 | most | `Full` |

**Every tier draws every pixel of the screen.** What is given up for speed is light, then lines of the picture, and
upscaling only if the player switches it on. `RenderSettings::for_computer(tier, capabilities, screen)` is a tier as this
computer can show it: all rays if a picture then takes at most 18 ms, otherwise some of them. It goes by the speed of the
card (`cards::speed_of`) and what a million pixels cost in each mode (`RtMode::cost`). Only a card that would show fewer than
30 pictures a second even so starts with a lower `resolution`. One that has something built in for rays never goes down to
`Off`: shadow maps and what stands in for reflections take it longer than the rays of `Hybrid`. `QualityTier::detect`
guesses the tier from the card. The RTX 4090 at 7680x2160 so gets `Extreme` with `Hybrid`, at 2560x1440 with `Full`.

`RtMode::Reference` is Solari's path tracer. Use it to find out what a scene should look like, then
compare the real-time modes against it.

If the graphics card lacks ray queries, everything falls back to `Raster` and says so once in the log.

Settings can change at any time: every mode sets up what it needs and removes it again. Three of them are about pixels:

* `resolution`: lines of the finished picture, 0 for those of the screen. A smaller picture is stretched over the screen
  by the last pass of the upscaler; lens, menus and instruments keep the screen's resolution.
* `render_scale`: share of the picture's pixels per side that are really drawn. Below 1 the upscaler works out the rest.
* `dynamic_fps`: moves the render scale between `min_render_scale` and `render_scale` by itself to hold a frame rate. Off
  unless the player wants it. In small pictures the modes with rays stop at 720 real lines (`least_scale`), and `Full`
  sends two shadow rays from every pixel instead of one (`light_samples_on`): a car is only some dozen pixels wide there,
  and with fewer rays the denoiser paints coloured blocks.

**Which card draws**: the fastest one (`cards::GraphicsCards`), unless the player picks another in Settings, Screen, or `--gpu`
names one. Left to itself the driver gives out the card in the first slot. With more than one in the computer, a card that
other programs keep full or working comes last (`cards::busy`): a training run on the fast card would leave the game neither
time nor room.

Where the time goes, in milliseconds of an RTX 3090 Ti, on average over a match with 12 vehicles in the full bedroom. Every
pixel is drawn:

| Pass | `Hybrid`, 3840x2160 | `Hybrid`, 7680x2160 | `Full`, 2560x1440 |
| :-- | --: | --: | --: |
| G-buffer and depth | 4.4 | 8.3 | 2.2 |
| Acceleration structures | 0.3 | 0.3 | 0.3 |
| Rays and lighting | 5.4 | 9.4 | 9.1 |
| Taking the noise out | 1.5 | 3.2 | 4.2 |
| Volumetrics, transparent things, particles | 1.5 | 2.8 | 1.1 |
| Upscaler, here only for smooth edges | 1.8 | 3.4 | 0.8 |
| Lens, bloom, grading | 0.6 | 1.3 | 0.3 |
| **From the first to the last command** | **16.5** | **30.2** | **18.8** |

Baseline cannot be measured on a 2080 Ti here. Treat 7 ms on the 3090 Ti at 1080p as its limit; it takes 5.2.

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
* **Hybrid** shoots four rays from every fourth pixel (`rt_resolution`): sun, one lamp, near light, reflection. From 8
  million pixels on the blocks of four take turns with the last two, which cost the most. The floor that a car has just left
  gets a few more for some frames, because there is no older picture of it to average with.

Sun and sky come in through `SkyPortal`s only, as in the other modes.

Glass (class 4) is a dark pane in the raster mode. In the hybrid mode one more ray goes on through the pane, so one looks
into the cars as in `Full`; rough glass (milky plastic) scatters it.

A pass that changes the G-buffer (decals) has to run before `RoomLightingSystems::Trace` in these two modes.

## One frame in `Full` mode

"Internal" is the resolution everything before the upscaler runs at: `render_scale` x the finished picture, set through
Bevy's `MainPassResolutionOverride`. Passes draw into the top left corner of full-size textures.

1. **G-buffer** (internal, jittered): Bevy's deferred prepass with depth, normals, motion vectors. Our
   materials write it from `render_rt::materials`. In a full room every pixel is drawn several times, so anything
   added to a surface shader costs that often.
2. **Acceleration structures**: one BLAS per mesh, one TLAS per frame.
3. **Lighting** (`room_solari`): direct light, bounces, reflections, world cache. Writes two separate
   textures instead of a finished picture (below).
4. **Denoise and composite** (`render_rt::denoise`): writes light x surface colour + glow into the view
   target, multiplied by `view.exposure`.
5. **Marks** (`render_rt::marks`): skid marks, scorches, chips, soot and wet tracks on surfaces.
6. **Volumetrics** (`render_rt::volumetrics`): sunbeams, dust, headlight shafts.
7. **Transparent pass** (Bevy) and smoke (`render_rt::particles`): glass, tracers, puffs.
8. **Upscale** (`render_rt::upscale`): internal to output, also the anti-aliasing. After this pass
   everything runs at output resolution.
9. **Sparks** (`render_rt::particles`), so that the upscaler does not wash them out.
10. **Lens** (`render_rt::lens`): tilt-shift depth of field, motion blur, bloom, exposure, grading,
    tonemapping, screen effects.
11. **UI**.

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
  (screens, light strips, lamp shades): nits x area of 100 or more, for example 20 nits over 5 x 5. Fainter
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

Measured on December 23rd in a match in the furnished bedroom with 12 cars, 720 frames each (540 count), on an RTX 3090 Ti
and 12 threads of a Ryzen 9 9950X3D, driver 620.85.02. Every pixel is drawn. No two matches are the same; the first and the
last row are the middle one of three runs:

| Tier | Mode | Screen | Pictures a second | Half of all frames below | 99 % below | GPU | Memory |
| :-- | :-- | --: | --: | --: | --: | --: | --: |
| Raster | `Off` | 1920x1080 | 124 | 7.7 ms | 13.2 ms | 7.6 ms | 3.8 GB |
| Baseline | `Hybrid` | 1920x1080 | 186 | 5.5 ms | 5.7 ms | 5.2 ms | 3.3 GB |
| Recommended | `Full` | 1920x1080 | 80 | 12.2 ms | 18.8 ms | 12.3 ms | 3.8 GB |
| Recommended | `Full` | 2560x1440 | 53 | 18.7 ms | 21.1 ms | 18.8 ms | 4.3 GB |
| Recommended | `Hybrid` | 3840x2160 | 60 | 16.3 ms | 23.0 ms | 16.5 ms | 4.5 GB |
| Extreme | `Hybrid` | 7680x2160 | 32 | 30.3 ms | 60.0 ms | 31.0 ms | 5.8 GB |

`--tier` takes a tier as it is, `--rt hybrid` changes its mode; only a start without either fits the settings to the computer.

`RtMode::cost` reckons for the 3090 Ti with 1.7 ms plus 1.8 ms for every million pixels in `Hybrid`, and 3.1 ms plus 4.0 ms in
`Full`. With upscaling at 7680x2160 (`Hybrid`, a match with six cars): 20.8 ms at a render scale of 0.75 and 12.4 ms at 0.5,
where every pixel takes 31 to 32 ms.

**The RTX 4090 has not been measured since every pixel is drawn.** On December 22nd it needed 13.2 ms for what took the 3090 Ti
25.6 (`Full`, 3840x1080 drawn for 7680x2160): 1.94 times as fast, with 1.8 times the pictures a second. That makes about 16 ms
for every pixel of 7680x2160 in `Hybrid`.

* **From 37 to 31 ms at 7680x2160** in `Hybrid` without giving up anything one can see: lamps sorted by tiles (3 ms), the
  smooth part of the noise on surfaces looked up instead of worked out, fewer steps through the pile of the rug, no work on rug
  that is hidden, and no pictures of the full size that are written only to be read once.
* **Slow half seconds at 7680x2160** on the 3090 Ti, up to twice the time for a picture, are not the game's: they come with a
  camera that stands still, too. Only passes that mostly move memory get slower, the card draws less power while its clock stays
  where it is, and nobody else uses it. All this points to its memory throttling after a while under full load.
* Raster is slower than hybrid on a card with ray tracing: 7.6 against 5.2 ms of the card's time at 1920x1080, 39 against 31 at
  7680x2160.
* The report of `tools/game bench` has the passes three times: at the end of the run, on average over all of it
  (`whole_run`), and in the moment in which the card had the most to do (`hardest`). For anything that depends on how much the
  picture moves, only a run in real time and `whole_run` tell the truth.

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
