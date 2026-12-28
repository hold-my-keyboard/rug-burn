# Materials

Files: `render_rt/src/surfaces.rs`, `render_rt/src/materials`, `asset_gen/src/look.rs`.

## How it works

* `Surfaces::get(surface)` gives a `SurfaceHandle` with two materials: `toy`, our own bindless `ToyMaterial`
  for the camera, and `twin`, a plain `StandardMaterial` for ray hits. `visual()` puts both on the entity.
* `ToyMaterial` is one block of numbers plus six textures. `recipe/kinds.rs` holds one row per `SurfaceKind`,
  `recipe.rs` says what the numbers mean, `recipe/paint.rs` turns paint jobs into them. Colour, roughness, metal,
  class and emission come from `asset_gen::look`, which the twin uses too. A test compares the fields of the
  block with the struct in `bindings.wesl`.
* Each `Family` (solid, paint, glow, pile, marble, liquid, pane, sky) is its own pipeline of `toy.wesl`. All
  write the G-buffer described in `docs/RENDERING.md`; window panes are drawn in the transparent pass.
* State of single instances lives in the 32 bits of Bevy's `MeshTag` (`state.rs`): `PaintDamage` (front, rear,
  left, right, top, soot) and `Glow` (switch and dimmer; temperature for `HotMetal`, which is cold without it).
  No extra materials, no broken batches. Rays see lamps in six steps, each a shared twin.
* Textures come from `asset_gen::textures::texture_set`, one set per kind and variant, made on background
  threads. Until they arrive a surface shows its plain colour. `SurfaceLibrary::request_all` asks for all of
  them, `pending` says when a loading screen may go.

## Decisions

* **The tint is multiplied with the colour of the kind.** White gives woods, rug, tracks and metals their own
  colour; tinting an orange track orange makes it red.
* No pigment throws back more than five sixths of the light (`WHITE` in `look.rs`).
* **Paint has two roughnesses.** The base coat with colour and flakes, and the lacquer. The lacquer's goes into
  the thickness byte of the G-buffer for coated surfaces, and into `clearcoat_perceptual_roughness` of the twin.
  Scratches, fingerprints and dust act on the lacquer.
* Flakes go into the base colour. That keeps them through the denoiser, which divides by the base colour. Each
  flake has its own tilt in body space, so they light up and go out as the car turns, but only around the
  reflection of the sun (`sun.rs` tells the paint where it stands): anywhere else bright dots look like dust.
* Sticker sizes count from the length of the car on its flanks and from its width everywhere else. All places in
  `Decal::side_spot` are measured with that, so `sticker.wesl` has to keep it.
* **Glass is class 4**: car windows, lamp lenses, storage bins. `BaseLook::thickness` is the share of light that
  goes straight through, tinted by the colour; the rest is haze, an ordinary diffuse surface. Dust, scratches,
  fingerprints and soot take from the share. The twin says it with `specular_transmission`. The lighting passes
  send one ray for the mirror image and one straight on; raster mode shows a dark pane. Damage breaks car
  windows into shards that mirror different things. Coloured lenses are less clear, because many of them sit on
  the body without a bowl behind them. Light and shadow rays pass glass, so storage bins cast no shadow.
* Varnish and enamel fill most of the relief below them (`LEFT_OF_RELIEF`), so the floor mirrors cleanly.
* Wood gets streaks along the grain that are longer than its texture. They are a power of the colour, because
  dark years of a tree are redder as well.
* Direction of lines: the grain of wood and brush strokes run along V, brushed metal along U.
* The rug mesh is the ground that things stand on. The vertex shader lifts it to the tips, the pixel shader walks
  down and writes depth and motion. Rays and physics keep using the ground. The walk takes 8 to 18 even steps and
  then finds the yarn between the last two of them along straight lines, which is as exact as 30 steps. A shader that
  writes depth is not told by the graphics card which pixels are hidden; `@early_depth_test(less_equal)` in `toy.wesl`
  says that it only goes deeper, so the rug under toys and tracks costs nothing. wgpu has
  that on Vulkan and not on Metal, so a Mac works out the hidden rug too.
* **Smooth noise comes in two ways.** It was half the price of the G-buffer at 7680x2160: 5 of 10 ms on an RTX 3090 Ti,
  because in a full room a pixel is drawn several times. What changes slowly (where dust lies, years of a tree, worn
  carpet) is looked up in a cube that is worked out once at start (`noise.rs`, `noise_at`). Grains and fibres are worked
  out in the shader (`noise3`): their cells are as small as a pixel, every pixel would read another corner of the cube, and
  that took 3 ms longer than to work them out.
* Shaders know the box of a mesh (`Spot::inside`). `MeshData::mesh` hands it over in `Mesh::final_aabb`; a mesh
  made in another way has an empty box, and seams, lamps and puddles then look wrong.
* Marbles and soda are opaque: refraction and absorption are worked out in the shader and handed over as colour,
  so every lighting mode shows the same. Cola and oil are both `SodaLiquid`; a dark tint is black and opaque.
* Detail that is smaller than a pixel turns into roughness instead of noise. Where a texture shows the
  structure already, the shader only adds what is finer than its texels.
* **Regular patterns fade earlier than noise** (`threads_seen` in `spot.wesl`): a thread that is less than 4
  rendered pixels wide starts to melt into its neighbours, with 2 it is gone. Later it would beat against the
  pixel grid and make waves (moire). Rendered pixels count, not the sharpened ones of `Spot::pixel`. Cloth
  textures are read with a wider footprint from there on; the spacing of their threads stands in the recipe
  (`threads`) and has to be the one of the recipe in `asset_gen`.
* A cloth has one weave. As soon as its texture is there, the shader stops drawing its own and adds only fuzz:
  two weaves on top of each other make waves even from close by.
* **The pile of the rug melts with the distance** (`TUFTS_CLEAR` to `TUFTS_GONE` in `pile.wesl`, about 25 to 60
  units from the lens): no walk through the pile, colour and relief blurred over a tuft, the same mean
  brightness. The roots are a darker, warmer wool and not black.
* **The mirror is clean**: no texture set, roughness 0.02, a little dust and some marks of fingers near its frame
  (`UNWIPED` in `wear.wesl`). Dust that covers less than 1.5 percent of a surface leaves its gloss alone, otherwise
  every upright window and mirror turns into frosted glass.
* Scrapes on paint are rare bundles of ragged streaks (`scrapes` in `paint.wesl`), never even rows of lines.

## Looking at things

* In the game: `--scene viewer --model materials`, `materials:8` (page), `materials:Chrome` (kind).
* `cargo run -p render_rt --profile play --example material_wall -- --studio all --shots "40:captures/s.png"
  --average 48 --frames 90 --shaders crates/render_rt/src/materials` draws the scene of our reference picture:
  real cars under soft boxes, same lens, same light. `--studio brickhouse --camera "eye:target:fov"` goes close.
  `--page N` and `--close KIND` show the wall. `--floor ShagRug` puts any other kind under the cars. `--shaders`
  reads the shader files from disk, so tuning needs no compiler. `--average` is the mean of many frames, which
  removes the noise of the rays.

## Adding a surface kind

A line in `asset_gen/src/surface.rs`, one in `look.rs`, one in `recipe/kinds.rs`. The compiler asks for all three.
