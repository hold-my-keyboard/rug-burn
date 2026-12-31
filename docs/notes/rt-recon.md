# rt-recon: denoiser and upscaler

Files: `crates/render_rt/src/{denoise,upscale}` and the test bench `examples/recon_lab`.

## Order in a frame (`Core3d`)

`solari_lighting` (full) or `RoomLightingSystems` (raster, hybrid) -> opaque pass -> `DenoiseSystems` ->
`MarkSystems` -> `AirSystems` (volumetrics) -> `copy_opaque` -> transparent pass, smoke -> `UpscaleSystems` -> sparks -> lens.
What comes after `copy_opaque` counts as "painted on top" for the upscaler and keeps little history.

## Denoiser (full mode only, hybrid has its own filter in `raster::half`)

Input: `SolariOutputs` on the view, light without surface colour. Alpha is the ray's length, 0 = unknown,
below 0 = no ray for this pixel.

| Pass | What it does |
| :-- | :-- |
| `guides` | depth, normal, roughness, "soft", "glass" and speed of each pixel in 8 bytes, and its slope |
| `temporal` | finds the pixel in last frame: on the surface, carried along by a moving car nearby (`movers.rs`), or at the mirror image of what is reflected. Averages up to 60 frames (`average.wesl`) |
| `tiles`, `change` | compare the rays of whole tiles with the history, to follow a flash or a lamp going out |
| `repair` | shifts history where the light changed, fills new pixels from their neighbours |
| `atrous` | four rounds, four neighbours each, 1, 3, 7 and 15 pixels away (`STEPS`), in a cross that every pixel turns its own way |
| `composite` | puts the surface colours back with rt-core's `lobe_albedos`, and lights the player's own car where the room does not (`readable.rs`) |

Decisions worth knowing:
* The guide holds the roughness of the light in the specular texture (`LobeAlbedos::specular_roughness`).
  Under a clear coat that is the coat, not the paint. Bumps the size of a pixel add to it.
* The rug ("soft", `CLASS_CLOTH`) ends at another depth in every frame on purpose: no normal test there, and
  a loose depth test. The weave one sees on it is relief of the pile, not noise.
* History counts for less when a surface grows on the picture (`growth`), or shadows stay as coarse as they
  were in the distance.
* A new pixel is limited by the 24 rays around it and takes its noise estimate from them. So is every other
  ray, only less strictly. The pixel's own ray must not be among them, or nothing ever stands out.
* **What moves is looked up with the step of its car** (`Ride` in `temporal.wesl`): the mover whose rigid step
  fits the motion vector best says how deep the point lay last frame and how its normal was turned. Depth and
  plane are then tested where the surface was. The test before that assumed the depth of a thing that stands
  still and allowed two units: enough at 60 frames per second, where 94 km/h are 0.7 units, but below 20 a car
  that the camera follows would lose its whole history.
* A surface that moves by more than `SPINNING` against its car is a wheel's: its light is looked up at the same
  place of the car first, on the turned surface second.
* **A mirror image** is worked out for last frame's mirror: place, normal and curvature of the panel, and the
  thing in it, which stood still. A pane tries the room and the cabin behind it as well, a clear mirror also
  the case that the thing in it drives. The candidates are compared with the rays (`fitting`). A clear
  image that slides over its mirror keeps 10 frames, and 2 if it was not found.
* **Shadows of moving cars**: within 1.3 radii of a car the light that came along with it is taken unless it is
  clearly worse (`SHADE_TRUST`). The ground's own memory is brighter, and the dark line under a tyre is
  over in one or two frames, sooner than any statistics can tell.
* A pixel at an outline, on a spoke or a wire has nobody in its own plane. `repair` and, for its first six
  frames, `atrous` let it ask whoever is about as far away and moves alike, at a small weight.
* **A face narrower than a pixel** (the edge of a board, a line of a moulding) is hit in some frames only. Its
  history went from pixel to pixel, and one early coloured ray stayed for ever: dashes of pure red and blue on white
  mouldings, with the opposite tint beside them where `change` had corrected the whole tile. Now half of its frames
  are forgotten each time (`THIN_WORTH`), so its neighbours always help out, and `tiles` leaves out pixels with
  less than `LEAST_HISTORY` frames.
* `KeepReadable` marks the player's own car. Its fill and rim are brightnesses on the screen: `composite` reads
  the exposure of the lens and divides by it, so they do not grow when the lens opens in the dark. They fade
  out where the car gets light. Only full ray tracing has them.
* A pixel whose G-buffer is all zero was drawn by a forward-only material: rays, denoiser and composite leave it
  alone.

## Upscaler (all modes but `Reference`)

`Upscaler` sits on the `GameCamera`; `controller.rs` sets its `scale` from `RenderTelemetry::gpu_ms`, and
leaves it alone if the card reports no time. While the window waits for the screen it never aims at more
frames than the screen shows (`watch_screen`). Set `Upscaler.reset = true` on a camera cut (the camera does).
Passes: `prepare` (what can be trusted), `accumulate`, `sharpen`. The first runs at the internal resolution, the second at
that of the finished picture, the third at the screen's: where those two differ (`RenderSettings::resolution`), it stretches
the picture with a cubic filter instead of sharpening it.

Textures are read half a mip level sharper than the finished picture asks for (`jitter::mip_bias`). It was a whole level: that
looks crisp while nothing moves, and crawls on rug and plastic as soon as the camera does.

What keeps the edges of moving things clean, all of it in `prepare.wesl` and `accumulate.wesl`:

* **The motion texture is right as Bevy writes it**: place now minus place before, both of the *drawn* pose,
  without the jitter, also over a change of the level of detail. Two exceptions: a thing in its first frame
  counts as standing still, and tank belts, which move by swapping meshes, have the motion of the hull.
* **An outline moves as one.** Every pixel within one internal pixel of a thing in front goes the way of that
  thing, whether its sample hit the thing or the ground. Of two things equally far away the one that moves by
  itself wins, or the foot of a tyre would flip between tyre and floor with every jitter.
* **Is it the same thing?** `prepare` keeps distance and own movement (motion minus what the camera does to
  everything) of every pixel for one frame. Last frame's pixel is looked up *with that frame's jitter*: without
  it the place is up to a pixel off, and by calculation about every eighth pixel of an outline lost its history
  at random. Standing things must have been exactly where
  the camera's movement says (`still_before`), or a fast car drags a ghost of its bumper over the floor. Moving
  things only have to move alike and be about as far away, so that a car that comes straight at the camera
  keeps its history.
* **Ground beside a car that drove on starts afresh**: its history holds the colours of the outline.
* **New pixels** (`young`) get a picture whose stairs are smoothed along the edge (`picture_without_stairs`, the
  idea of FXAA) and a wide kernel, less of it with every sample, none after three. `sharpen` fades in between one
  and eight samples.
* **Locks** hold features thinner than a pixel, found by brightness, colour or depth. What moves by itself is
  not locked: in the model below that made the outline of a moving car worse. In a still picture a locked pixel
  averages four times as many frames. Locks let go when the brightness around them changes (a lamp, a blast).

These rules were chosen with a small numpy model of both passes (a car of 180 pixels, about 12 pixels a frame,
scale 0.67, 5 % noise), against 16 samples per pixel. PSNR in dB, old / new:

| Case | Outline of the car | Inside of the car |
| :-- | :-- | :-- |
| Nothing moves | 32.1 / 34.2 | 31.3 / 31.7 |
| Camera pans | 30.0 / 30.6 | 28.3 / 28.4 |
| Driving past | 26.3 / 28.2 | 27.4 / 27.2 |
| Followed by the camera | 26.5 / 28.1 | 27.0 / 26.7 |
| Coming closer | 25.6 / 26.5 | 23.6 / 26.0 |

So the outline gains everywhere, the **inside only on a car that changes its distance**; driving past and followed
it is a trace worse. An "oil paint" look inside a car that is followed is not cured by this, it has to come from
cleaner light. About 25 variants were compared on these same five scenes, so the numbers flatter the one that was
kept. A new outline without any history: 25.5 with the wide kernel alone, 27.7 smoothed. Lines thinner than a
pixel whose light is noise, in a still picture: flicker 0.015 / 0.007.

Open: a sub-pixel aerial on a fast car is a dashed line, for the frames in which no sample hits it know nothing
of it. The cost at 3840x2160 is not measured; `accumulate` reads less per pixel than before, `prepare` more.

## Testing

`recon_lab --view NAME --from FRAME --count N`; `--freeze N` lets the picture settle and gives the reference
for frame N; `--shaders DIR` tries other shaders without a build; `--bench` prints the best frame of every
pass.

One frame of each view against its settled picture (dB / SSIM), from an early version: floor 26.2 / 0.873, chase 23.5 / 0.789, pass
23.5 / 0.840, turn 23.6 / 0.809, chrome 24.4 / 0.886. Raw rays on the floor: 13.8 / 0.322.
