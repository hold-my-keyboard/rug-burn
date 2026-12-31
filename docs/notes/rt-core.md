# rt-core: ray-traced lighting (`vendor/room_solari`)

Every change to the vendored crate is listed in `vendor/room_solari/CHANGES.md`. What lights the room and
how to set it up is in `docs/RENDERING.md`.

## How a pixel gets its light (`realtime/lighting.wesl`)

1. **Sun**: one shadow ray, only where the way to the sun leads through a `SkyPortal`.
2. **Everything else that shines**: `light_samples` shadow rays, each towards one light. The candidates are the
   12 or so that matter in this part of the room (`light_grid.wesl`, rebuilt every frame), compared for the
   exact spot and material.
3. **Bounces**: smooth surfaces and coats send one mirror ray in every pixel, the rest shares one ray. Rays end
   in the world cache, which holds the light on every surface they hit, averaged over time.

Pictures of up to 1.1 million pixels take two rays of 2 and of the shared kind (`rays_per_pixel` in
`realtime/prepare.rs`). The size on the screen decides, not the internal one, which follows the frame time.

Lamps are found by aiming at them, not by chance. Only reflections sharper than the lamp is large see the lens
itself; `mirror_share` in `scene/brdf.wesl` splits the two without counting anything twice. The path tracer
uses the same functions, so both modes agree by construction; it looks at every light instead of candidates
and follows paths to the end instead of asking the cache.

## Test room

`crates/render_rt/examples/solari_room` renders without a window and writes a picture and the linear light:

```text
R="cargo run --profile play -p render_rt --example solari_room --"
$R --scene room --mode reference --frames 5 --average 3000 --out captures/ref.png
$R --scene room --average 208 --against captures/ref.png --timing
```

The second line prints how noisy one frame and the average of 16 are, how far the light is off, and the GPU
time. `--scene room|cavern|lamps`, `--mode full|split|reference`, `--help` for the rest.

## Decisions

* The colours the light is divided by come from one function, `lobe_albedos` in `realtime/surface.wesl`. It uses
  an analytic fit instead of Bevy's lookup table, so a composite needs no binding of ours.
* Distances end at 60000 (sky) because half floats end at 65504.
* ReSTIR is gone. It took 1.1 to 4.2 ms at 1280x720 on the 3090 Ti where choosing lights well takes 0.35 to 0.55,
  for about the same noise.
* Mirrors seen by blurry rays count as brushed metal (`blur_caustics`), in the reference too.
* **Glass** (class 4) costs one ray more than a mirror. The view through it passes every pane, so nobody sees
  a window through a window, and what is seen in a mirror is a dark pane. That kept it to one ray.
* `trace_ray` keeps its signature for the hybrid mode; `trace_masked_ray` chooses what a ray sees.
* **No lamp blinds the camera.** One without a cone is dimmed until it throws no more than 12,000 lux, about the
  sun, at the place of the camera (`not_blinding` in `scene/binder/lights.rs`).
* What a clear mirror (roughness below 0.06) shows is lit by two shadow rays instead of one: its picture may not be
  blurred, so every dot would stay.
* The alpha of a base colour texture says how much of the tint a spot takes, as in the G-buffer.
* A new cell of the world cache takes 8 rays at once, and cells live for 24 frames without being asked. Cells in
  grooves were hit now and then, died after 10 frames and started again from one ray, whose colour then lay on
  everything that read the cell.

## How far off is the real-time light?

Test room at 1280x720 on the 3090 Ti, 208 averaged frames against a reference of 3000. "Blocks" is the typical
error of 16x16 pixels, "noise" the relative error of one frame and of 16 averaged ones, before any denoising.

| Scene | Lighting pass | Brightness r / g / b | Blocks | Noise |
| :-- | --: | :-- | --: | --: |
| Room, afternoon sun | 0.45 ms | 0.985 / 0.989 / 0.990 | 1.3 % | 1.01 / 0.24 |
| 120 lamps | 0.65 ms | 1.001 / 1.011 / 1.010 | 1.9 % | 1.06 / 0.25 |
| Chrome and paint balls, close | 0.53 ms | 0.997 / 1.002 / 0.997 | 1.7 % | 1.11 / 0.26 |
| Under a slab, headlights only | 0.42 ms | 0.83 / 0.91 / 0.92 | 6.4 % | 4.26 / 1.01 |

World cache and light grid add 0.05 to 0.2 ms, the TLAS 0.06. The last line was measured with a lamp lens
30 times too bright, so it should be better now. The real bedroom was compared by eye only, from two cameras: sun,
soft shadows and the dark under the bed agree. The reference shows the twins, so patterns and roughness of
floor and rug differ there; that is the materials, not the light.

## Settings per tier

`light_samples` 1 and `bounces` 2 on every tier (`RenderSettings` of `render_rt`; the renderer hands them to Solari, where the
second is called `max_bounces`). 2 and 3 would be the next step for the highest tier; their cost at
7680x2160 is not known. `bounces` only counts mirrors in mirrors. A second light sample makes shadows of many
lamps calmer, it does nothing for sunlight. In small pictures the larger of the setting and `rays_per_pixel`
counts.
